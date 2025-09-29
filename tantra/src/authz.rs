use crate::ratelimit::UnauthorizedRateLimiter;
use axum::{
    body::Body,
    http::{Request, StatusCode},
    middleware::Next,
    response::IntoResponse,
    response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{collections::HashMap, fs};
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

#[derive(Deserialize)]
struct ApiConfig {
    api_keys: HashMap<String, String>, // api_key -> api_secret
}

#[derive(Deserialize, Serialize)]
struct AuthPayload {
    eat: i64, // Epoch time (expires at)
}

#[derive(Error, Debug)]
pub enum AuthError {
    #[error("Missing or invalid headers")]
    MissingHeaders,
    #[error("Invalid signature")]
    InvalidSignature,
    #[error("Expired token")]
    ExpiredToken,
    #[error("API key not found")]
    ApiKeyNotFound,
    #[error("Internal error")]
    InternalError,
    #[error("Access denied")]
    TooLongAccess,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        (StatusCode::UNAUTHORIZED, self.to_string()).into_response()
    }
}

fn load_api_config(path: &str) -> Result<ApiConfig, AuthError> {
    let data = fs::read_to_string(path).map_err(|_| AuthError::InternalError)?;
    serde_json::from_str(&data).map_err(|_| AuthError::InternalError)
}

fn extract_client_ip(req: &Request<Body>) -> String {
    let headers = req.headers();

    // Check x-forwarded-for header
    if let Some(xff) = headers.get("x-forwarded-for") {
        if let Ok(xff_str) = xff.to_str() {
            if let Some(first_ip) = xff_str.split(',').next() {
                return first_ip.trim().to_string();
            }
        }
    }

    // Check x-real-ip header
    if let Some(real_ip) = headers.get("x-real-ip") {
        if let Ok(ip_str) = real_ip.to_str() {
            return ip_str.to_string();
        }
    }

    // Fallback to connection info if available
    if let Some(connect_info) = req.extensions().get::<std::net::SocketAddr>() {
        return connect_info.ip().to_string();
    }

    "unknown".to_string()
}

pub async fn auth_middleware(req: Request<Body>, next: Next) -> Result<Response, AuthError> {
    let headers = req.headers();
    let config = load_api_config("api_keys.json")?;

    let api_key = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::MissingHeaders)?;

    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::MissingHeaders)?;

    let secret = config
        .api_keys
        .get(api_key)
        .ok_or(AuthError::ApiKeyNotFound)?;

    let token = token.trim_start_matches("Bearer ").to_string();
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        // Authentication failed - check unauthorized rate limiting
        if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
            let client_ip = extract_client_ip(&req);
            if limiter.check_rate_limited(&client_ip) {
                let remaining_time = limiter.get_remaining_time(&client_ip);
                let retry_after = remaining_time
                    .map(|d| d.as_secs().to_string())
                    .unwrap_or_else(|| "300".to_string());

                return Ok((
                    StatusCode::TOO_MANY_REQUESTS,
                    [("Retry-After", retry_after.as_str())],
                    "Too many unauthorized requests. Please try again later.",
                )
                    .into_response());
            }
            // Increment the counter for failed attempt
            limiter.is_rate_limited(&client_ip);
        }
        return Err(AuthError::InvalidSignature);
    }
    let header_b64 = parts[0];
    let payload_b64 = parts[1];
    let signature_b64 = parts[2];

    let signing_input = format!("{}.{}", header_b64, payload_b64);
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| AuthError::InternalError)?;
    mac.update(signing_input.as_bytes());
    let expected_sig = mac.finalize().into_bytes();
    let expected_sig_b64 = URL_SAFE_NO_PAD.encode(expected_sig);

    if expected_sig_b64 != signature_b64 {
        // Authentication failed - check unauthorized rate limiting
        if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
            let client_ip = extract_client_ip(&req);
            if limiter.check_rate_limited(&client_ip) {
                let remaining_time = limiter.get_remaining_time(&client_ip);
                let retry_after = remaining_time
                    .map(|d| d.as_secs().to_string())
                    .unwrap_or_else(|| "300".to_string());

                return Ok((
                    StatusCode::TOO_MANY_REQUESTS,
                    [("Retry-After", retry_after.as_str())],
                    "Too many unauthorized requests. Please try again later.",
                )
                    .into_response());
            }
            // Increment the counter for failed attempt
            limiter.is_rate_limited(&client_ip);
        }
        return Err(AuthError::InvalidSignature);
    }

    let payload_json = URL_SAFE_NO_PAD.decode(payload_b64).map_err(|_| {
        // Authentication failed - check unauthorized rate limiting
        if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
            let client_ip = extract_client_ip(&req);
            limiter.is_rate_limited(&client_ip); // This will increment the counter
        }
        AuthError::InvalidSignature
    })?;
    let payload: AuthPayload = serde_json::from_slice(&payload_json).map_err(|_| {
        // Authentication failed - check unauthorized rate limiting
        if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
            let client_ip = extract_client_ip(&req);
            limiter.is_rate_limited(&client_ip); // This will increment the counter
        }
        AuthError::InvalidSignature
    })?;
    let now = Utc::now().timestamp();
    if payload.eat > now + 120 {
        return Err(AuthError::TooLongAccess);
    }
    if payload.eat < now {
        // Authentication failed - check unauthorized rate limiting
        if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
            let client_ip = extract_client_ip(&req);
            if limiter.check_rate_limited(&client_ip) {
                let remaining_time = limiter.get_remaining_time(&client_ip);
                let retry_after = remaining_time
                    .map(|d| d.as_secs().to_string())
                    .unwrap_or_else(|| "300".to_string());

                return Ok((
                    StatusCode::TOO_MANY_REQUESTS,
                    [("Retry-After", retry_after.as_str())],
                    "Too many unauthorized requests. Please try again later.",
                )
                    .into_response());
            }
            // Increment the counter for failed attempt
            limiter.is_rate_limited(&client_ip);
        }
        return Err(AuthError::ExpiredToken);
    }
    println!("Payload: {:?}", payload.eat);

    Ok(next.run(req).await)
}
