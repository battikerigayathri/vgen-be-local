use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tower_governor::governor::GovernorConfigBuilder;

#[derive(Debug, Deserialize, Clone)]
pub struct RateLimitConfig {
    pub enabled: Option<bool>,
    pub per_second: Option<u64>,
    pub burst_size: Option<u32>,
    pub unauthorized: Option<UnauthorizedRateLimitConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct UnauthorizedRateLimitConfig {
    pub enabled: Option<bool>,
    pub requests: Option<u32>,
    pub window_minutes: Option<u64>,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: Some(true),
            per_second: Some(2),
            burst_size: Some(5),
            unauthorized: Some(UnauthorizedRateLimitConfig::default()),
        }
    }
}

impl Default for UnauthorizedRateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: Some(true),
            requests: Some(5),
            window_minutes: Some(5),
        }
    }
}

// Unauthorized user tracking
#[derive(Debug, Clone)]
struct UnauthorizedAttempt {
    count: u32,
    window_start: Instant,
}

#[derive(Debug, Clone)]
pub struct UnauthorizedRateLimiter {
    config: UnauthorizedRateLimitConfig,
    attempts: Arc<Mutex<HashMap<String, UnauthorizedAttempt>>>,
}

impl UnauthorizedRateLimiter {
    pub fn new(config: UnauthorizedRateLimitConfig) -> Self {
        let cleanup_attempts = Arc::new(Mutex::new(HashMap::new()));
        let window_duration_clone = Duration::from_secs(config.window_minutes.unwrap_or(5) * 60);

        let limiter = Self {
            config,
            attempts: Arc::clone(&cleanup_attempts),
        };

        // Start cleanup task
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60)); // Cleanup every minute
            loop {
                interval.tick().await;
                let now = Instant::now();
                if let Ok(mut attempts) = cleanup_attempts.lock() {
                    attempts.retain(|_, attempt| {
                        now.duration_since(attempt.window_start) < window_duration_clone
                    });
                }
            }
        });

        limiter
    }

    pub fn check_rate_limited(&self, client_ip: &str) -> bool {
        if !self.config.enabled.unwrap_or(true) {
            return false;
        }

        let max_requests = self.config.requests.unwrap_or(5);
        let window_duration = Duration::from_secs(self.config.window_minutes.unwrap_or(5) * 60);
        let now = Instant::now();

        if let Ok(attempts) = self.attempts.lock() {
            if let Some(attempt) = attempts.get(client_ip) {
                // Check if window has expired
                if now.duration_since(attempt.window_start) >= window_duration {
                    return false; // Window expired, so not rate limited
                }
                return attempt.count >= max_requests;
            }
        }
        false // No previous attempts, so not rate limited
    }

    pub fn is_rate_limited(&self, client_ip: &str) -> bool {
        if !self.config.enabled.unwrap_or(true) {
            return false;
        }

        let max_requests = self.config.requests.unwrap_or(5);
        let window_duration = Duration::from_secs(self.config.window_minutes.unwrap_or(5) * 60);
        let now = Instant::now();

        if let Ok(mut attempts) = self.attempts.lock() {
            let attempt = attempts
                .entry(client_ip.to_string())
                .or_insert(UnauthorizedAttempt {
                    count: 0,
                    window_start: now,
                });

            // Reset window if expired
            if now.duration_since(attempt.window_start) >= window_duration {
                attempt.count = 0;
                attempt.window_start = now;
            }

            attempt.count += 1;
            attempt.count > max_requests
        } else {
            false // If we can't acquire lock, allow the request
        }
    }

    pub fn get_remaining_time(&self, client_ip: &str) -> Option<Duration> {
        if !self.config.enabled.unwrap_or(true) {
            return None;
        }

        let window_duration = Duration::from_secs(self.config.window_minutes.unwrap_or(5) * 60);
        let now = Instant::now();

        if let Ok(attempts) = self.attempts.lock() {
            if let Some(attempt) = attempts.get(client_ip) {
                let elapsed = now.duration_since(attempt.window_start);
                if elapsed < window_duration {
                    return Some(window_duration - elapsed);
                }
            }
        }
        None
    }
}

pub fn create_rate_limit_config(
    config: &RateLimitConfig,
) -> Option<
    Arc<
        tower_governor::governor::GovernorConfig<
            tower_governor::key_extractor::PeerIpKeyExtractor,
            governor::middleware::NoOpMiddleware,
        >,
    >,
> {
    let enabled = config.enabled.unwrap_or(true);
    if !enabled {
        return None;
    }

    let per_second = config.per_second.unwrap_or(2);
    let burst_size = config.burst_size.unwrap_or(5);

    // Create governor configuration following the README example
    let governor_conf = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(per_second)
            .burst_size(burst_size)
            .finish()
            .unwrap(),
    );

    // Start background cleanup task
    let governor_limiter = governor_conf.limiter().clone();
    let interval = Duration::from_secs(60);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(interval);
            tracing::info!("rate limiting storage size: {}", governor_limiter.len());
            governor_limiter.retain_recent();
        }
    });

    Some(governor_conf)
}

pub fn create_unauthorized_rate_limiter(
    config: &RateLimitConfig,
) -> Option<UnauthorizedRateLimiter> {
    if let Some(unauth_config) = &config.unauthorized {
        if unauth_config.enabled.unwrap_or(true) {
            return Some(UnauthorizedRateLimiter::new(unauth_config.clone()));
        }
    }
    None
}

// Middleware for unauthorized rate limiting
pub async fn unauthorized_rate_limit_middleware(
    req: Request,
    next: Next,
) -> Result<Response, Response> {
    // Get the unauthorized rate limiter from request extensions
    if let Some(limiter) = req.extensions().get::<UnauthorizedRateLimiter>() {
        let client_ip = extract_client_ip(&req);

        // Check if this IP is currently rate limited
        if limiter.check_rate_limited(&client_ip) {
            let remaining_time = limiter.get_remaining_time(&client_ip);
            let retry_after = remaining_time
                .map(|d| d.as_secs().to_string())
                .unwrap_or_else(|| "300".to_string()); // Default 5 minutes

            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                [("Retry-After", retry_after.as_str())],
                "Too many unauthorized requests. Please try again later.",
            )
                .into_response());
        }
    }

    Ok(next.run(req).await)
}

fn extract_client_ip(req: &Request) -> String {
    // Try to get IP from headers first (for reverse proxy scenarios)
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

    // Check forwarded header
    if let Some(forwarded) = headers.get("forwarded") {
        if let Ok(forwarded_str) = forwarded.to_str() {
            // Parse forwarded header for IP
            for part in forwarded_str.split(';') {
                if let Some(for_part) = part.trim().strip_prefix("for=") {
                    let ip = for_part
                        .trim_matches('"')
                        .trim_matches('[')
                        .trim_matches(']');
                    if let Some(ip_only) = ip.split(':').next() {
                        return ip_only.to_string();
                    }
                }
            }
        }
    }

    // Fallback to connection info if available
    if let Some(connect_info) = req.extensions().get::<SocketAddr>() {
        return connect_info.ip().to_string();
    }

    // Final fallback
    "unknown".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = RateLimitConfig::default();
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.per_second, Some(2));
        assert_eq!(config.burst_size, Some(5));
        assert!(config.unauthorized.is_some());
    }

    #[test]
    fn test_unauthorized_default_config() {
        let config = UnauthorizedRateLimitConfig::default();
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.requests, Some(5));
        assert_eq!(config.window_minutes, Some(5));
    }

    #[test]
    fn test_disabled_rate_limit() {
        let config = RateLimitConfig {
            enabled: Some(false),
            per_second: Some(10),
            burst_size: Some(20),
            unauthorized: None,
        };
        let governor_config = create_rate_limit_config(&config);
        assert!(governor_config.is_none());
    }

    #[test]
    fn test_enabled_rate_limit() {
        let config = RateLimitConfig {
            enabled: Some(true),
            per_second: Some(5),
            burst_size: Some(10),
            unauthorized: None,
        };
        let governor_config = create_rate_limit_config(&config);
        assert!(governor_config.is_some());
    }

    #[tokio::test]
    async fn test_unauthorized_rate_limiter() {
        let config = UnauthorizedRateLimitConfig {
            enabled: Some(true),
            requests: Some(2),
            window_minutes: Some(1),
        };
        let limiter = UnauthorizedRateLimiter::new(config);

        // First request should be allowed
        assert!(!limiter.check_rate_limited("192.168.1.1"));
        limiter.is_rate_limited("192.168.1.1"); // Increment counter

        // Second request should be allowed
        assert!(!limiter.check_rate_limited("192.168.1.1"));
        limiter.is_rate_limited("192.168.1.1"); // Increment counter

        // Third request should be rate limited
        assert!(limiter.check_rate_limited("192.168.1.1"));
    }

    #[tokio::test]
    async fn test_unauthorized_rate_limiter_different_ips() {
        let config = UnauthorizedRateLimitConfig {
            enabled: Some(true),
            requests: Some(1),
            window_minutes: Some(1),
        };
        let limiter = UnauthorizedRateLimiter::new(config);

        // Different IPs should have separate limits
        assert!(!limiter.check_rate_limited("192.168.1.1"));
        limiter.is_rate_limited("192.168.1.1"); // Increment counter for IP1

        assert!(!limiter.check_rate_limited("192.168.1.2"));

        // Second request from same IP should be limited
        assert!(limiter.check_rate_limited("192.168.1.1"));

        // But different IP should still be allowed
        assert!(!limiter.check_rate_limited("192.168.1.2"));
    }

    #[tokio::test]
    async fn test_disabled_unauthorized_rate_limiter() {
        let config = UnauthorizedRateLimitConfig {
            enabled: Some(false),
            requests: Some(1),
            window_minutes: Some(1),
        };
        let limiter = UnauthorizedRateLimiter::new(config);

        // Should never be rate limited when disabled
        assert!(!limiter.check_rate_limited("192.168.1.1"));
        assert!(!limiter.check_rate_limited("192.168.1.1"));
        assert!(!limiter.check_rate_limited("192.168.1.1"));
    }
}
