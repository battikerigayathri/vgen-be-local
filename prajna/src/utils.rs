use base64::{Engine as _, engine::general_purpose};
use chrono;
use docx_rs::*;

use serde_json;
use std::sync::Arc;
use tracing::{error, info};
use zip;

use crate::llm::Llm;

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct Attachment {
    #[serde(rename = "fileName")]
    pub file_name: String,
    #[serde(rename = "mimeType")]
    pub mime_type: MimeType,
    pub content: String,
    #[serde(rename = "outputType")]
    pub output_type: String,
    #[serde(rename = "structuredJson")]
    pub structured_json: String,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub enum MimeType {
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "docx")]
    Docx,
    #[serde(rename = "doc")]
    Doc,
    #[serde(rename = "ppt")]
    Ppt,
    #[serde(rename = "pptx")]
    Pptx,
}

impl MimeType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MimeType::Pdf => "pdf",
            MimeType::Docx => "docx",
            MimeType::Doc => "doc",
            MimeType::Ppt => "ppt",
            MimeType::Pptx => "pptx",
        }
    }
}

impl std::fmt::Display for MimeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

pub struct ContentExtractionResult {
    pub extracted_content: String,
    pub structured_data: Option<serde_json::Value>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct FileExtractionResponse {
    pub timestamp: String,
    pub extracted_data: Option<serde_json::Value>,
    pub status_code: u16,
    pub status_message: String,
    #[serde(rename = "fileName")]
    pub file_name: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct BatchExtractionResponse {
    pub timestamp: String,
    pub results: Vec<FileExtractionResponse>,
    pub total_files: usize,
    pub successful_extractions: usize,
    pub failed_extractions: usize,
    pub overall_status: String,
}

/// Extracts text content from a PDF file provided as base64-encoded bytes.
///
/// # Arguments
/// * `base64_content` - The PDF file content encoded as base64 string
///
/// # Returns
/// * `Ok(String)` - Extracted text content from the PDF
/// * `Err(Box<dyn std::error::Error + Send + Sync>)` - Error if decoding or extraction fails
pub async fn extract_pdf_content(
    base64_content: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // Decode base64 content
    let pdf_bytes = general_purpose::STANDARD.decode(base64_content)?;

    // Extract text using pdf-extract
    let text = pdf_extract::extract_text_from_mem(&pdf_bytes)?;
    Ok(text)
}

/// Extracts text content from a DOCX file provided as base64-encoded bytes.
///
/// # Arguments
/// * `base64_content` - The DOCX file content encoded as base64 string
///
/// # Returns
/// * `Ok(String)` - Extracted text content from the DOCX
/// * `Err(Box<dyn std::error::Error + Send + Sync>)` - Error if decoding or extraction fails
pub async fn extract_docx_content(
    base64_content: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // Decode base64 content
    let docx_bytes = general_purpose::STANDARD.decode(base64_content)?;

    // Read the DOCX file
    let docx = read_docx(&docx_bytes)?;

    // Extract text content
    let mut text_content = String::new();

    for child in docx.document.children {
        match child {
            DocumentChild::Paragraph(paragraph) => {
                for run in paragraph.children {
                    match run {
                        ParagraphChild::Run(run) => {
                            for child in run.children {
                                match child {
                                    RunChild::Text(text) => {
                                        text_content.push_str(&text.text);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                text_content.push('\n');
            }
            _ => {}
        }
    }

    Ok(text_content)
}

/// Extracts text content from a DOC file provided as base64-encoded bytes.
///
/// # Arguments
/// * `base64_content` - The DOC file content encoded as base64 string
///
/// # Returns
/// * `Ok(String)` - Extracted text content from the DOC
/// * `Err(Box<dyn std::error::Error + Send + Sync>)` - Error if decoding or extraction fails
pub async fn extract_doc_content(
    base64_content: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // Decode base64 content
    let doc_bytes = general_purpose::STANDARD.decode(base64_content)?;

    // Use the helper function to extract readable text
    let extracted_text = extract_readable_text_from_binary(&doc_bytes);

    Ok(extracted_text)
}

/// Extracts text content from a PPT file provided as base64-encoded bytes.
///
/// # Arguments
/// * `base64_content` - The PPT file content encoded as base64 string
///
/// # Returns
/// * `Ok(String)` - Extracted text content from the PPT
/// * `Err(Box<dyn std::error::Error + Send + Sync>)` - Error if decoding or extraction fails
pub async fn extract_ppt_content(
    base64_content: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // Decode base64 content
    let ppt_bytes = general_purpose::STANDARD.decode(base64_content)?;

    // Use the helper function to extract readable text
    let extracted_text = extract_readable_text_from_binary(&ppt_bytes);

    Ok(extracted_text)
}

/// Extracts text content from a PPTX file provided as base64-encoded bytes.
///
/// # Arguments
/// * `base64_content` - The PPTX file content encoded as base64 string
///
/// # Returns
/// * `Ok(String)` - Extracted text content from the PPTX
/// * `Err(Box<dyn std::error::Error + Send + Sync>)` - Error if decoding or extraction fails
pub async fn extract_pptx_content(
    base64_content: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // Decode base64 content
    let pptx_bytes = general_purpose::STANDARD.decode(base64_content)?;

    // For .pptx files, parse the ZIP structure to extract text
    use std::io::Cursor;

    let cursor = Cursor::new(pptx_bytes);
    let mut archive = zip::ZipArchive::new(cursor)?;

    let mut extracted_text = String::new();

    // Look for slide content in the ZIP archive
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;

        // Focus on slide XML files
        if file.name().starts_with("ppt/slides/slide") && file.name().ends_with(".xml") {
            let mut contents = String::new();
            std::io::Read::read_to_string(&mut file, &mut contents)?;

            // Basic XML parsing to extract text content
            // This is simplified - in production you'd want proper XML parsing
            let text_content = extract_text_from_xml(&contents);
            if !text_content.is_empty() {
                extracted_text.push_str(&text_content);
                extracted_text.push('\n');
            }
        }
    }

    Ok(extracted_text)
}

fn extract_text_from_xml(xml_content: &str) -> String {
    // Simple text extraction from XML - extract content between <a:t> tags
    let mut text = String::new();
    let mut in_text_tag = false;
    let mut current_text = String::new();

    let mut chars = xml_content.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            if in_text_tag {
                text.push_str(&current_text);
                text.push(' ');
                current_text.clear();
                in_text_tag = false;
            }

            // Read the tag
            let mut tag = String::new();
            while let Some(tag_char) = chars.next() {
                if tag_char == '>' {
                    break;
                }
                tag.push(tag_char);
            }

            // Check if it's a text tag
            if tag.starts_with("a:t") {
                in_text_tag = true;
            }
        } else if in_text_tag {
            current_text.push(ch);
        }
    }

    text
}

/// Extracts text content from attachments and optionally processes it with LLM for structured output.
///
/// # Arguments
/// * `attachments` - Vector of attachments where each attachment's `content` field must be base64-encoded
/// * `llm` - LLM instance for structured output processing
///
/// # Returns
/// * `ContentExtractionResult` - Contains extracted text and optionally structured data
///
/// # Note
/// All file content in the attachments must be provided as base64-encoded strings.
/// Supported file types: PDF, DOCX, DOC, PPT, PPTX
pub async fn extract_content_from_attachments(
    attachments: Vec<Attachment>,
    llm: Arc<dyn Llm + Send + Sync>,
) -> ContentExtractionResult {
    let mut extracted_content = String::new();
    let mut structured_data: Option<serde_json::Value> = None;

    // Only process attachments if they exist
    if !attachments.is_empty() {
        //Check for attachments in the payload (could be in any position)
        for attachment_value in attachments.clone().into_iter() {
            match attachment_value.mime_type {
                MimeType::Pdf => {
                    match extract_pdf_content(&attachment_value.content).await {
                        Ok(content_text) => {
                            if !extracted_content.is_empty() {
                                extracted_content.push_str("\n\n");
                            }
                            extracted_content.push_str(&format!(
                                "Content from {}: {}",
                                attachment_value.file_name, content_text
                            ));
                            //
                            info!(
                                "Extracted PDF content from {}: {}",
                                attachment_value.file_name, content_text
                            );
                        }
                        Err(err) => {
                            error!(
                                "Failed to extract PDF content from {}: {}",
                                attachment_value.file_name, err
                            );
                        }
                    }
                }
                MimeType::Docx => match extract_docx_content(&attachment_value.content).await {
                    Ok(content_text) => {
                        if !extracted_content.is_empty() {
                            extracted_content.push_str("\n\n");
                        }
                        extracted_content.push_str(&format!(
                            "Content from {}: {}",
                            attachment_value.file_name, content_text
                        ));
                    }
                    Err(err) => {
                        error!(
                            "Failed to extract DOCX content from {}: {}",
                            attachment_value.file_name, err
                        );
                    }
                },
                MimeType::Doc => match extract_doc_content(&attachment_value.content).await {
                    Ok(content_text) => {
                        if !extracted_content.is_empty() {
                            extracted_content.push_str("\n\n");
                        }
                        extracted_content.push_str(&format!(
                            "Content from {}: {}",
                            attachment_value.file_name, content_text
                        ));
                        info!(
                            "Extracted DOC content from {}: {}",
                            attachment_value.file_name, content_text
                        );
                    }
                    Err(err) => {
                        error!(
                            "Failed to extract DOC content from {}: {}",
                            attachment_value.file_name, err
                        );
                    }
                },
                MimeType::Ppt => match extract_ppt_content(&attachment_value.content).await {
                    Ok(content_text) => {
                        if !extracted_content.is_empty() {
                            extracted_content.push_str("\n\n");
                        }
                        extracted_content.push_str(&format!(
                            "Content from {}: {}",
                            attachment_value.file_name, content_text
                        ));
                        info!(
                            "Extracted PPT content from {}: {}",
                            attachment_value.file_name, content_text
                        );
                    }
                    Err(err) => {
                        error!(
                            "Failed to extract PPT content from {}: {}",
                            attachment_value.file_name, err
                        );
                    }
                },
                MimeType::Pptx => match extract_pptx_content(&attachment_value.content).await {
                    Ok(content_text) => {
                        if !extracted_content.is_empty() {
                            extracted_content.push_str("\n\n");
                        }
                        extracted_content.push_str(&format!(
                            "Content from {}: {}",
                            attachment_value.file_name, content_text
                        ));
                        info!(
                            "Extracted PPTX content from {}: {}",
                            attachment_value.file_name, content_text
                        );
                    }
                    Err(err) => {
                        error!(
                            "Failed to extract PPTX content from {}: {}",
                            attachment_value.file_name, err
                        );
                    }
                },
            }
        }

        // Process extracted content with structured output using schema from attachment payload
        if !extracted_content.is_empty() {
            // Find the first attachment with structured_json schema
            if let Some(attachment_with_schema) = attachments
                .iter()
                .find(|att| !att.structured_json.is_empty())
            {
                // Parse the structured_json string as JSON
                match serde_json::from_str::<serde_json::Value>(
                    &attachment_with_schema.structured_json,
                ) {
                    Ok(schema) => {
                        match llm.structured_output(
                            "xms-ai-agent".to_string(),
                            "Extract the requested information from the provided document content.",
                            "You are an expert document analyzer. Extract the requested information accurately from the document.",
                            &extracted_content,
                            schema
                        ).await {
                            Ok(extracted_structured_data) => {
                                info!("Extracted structured data: {:#?}", extracted_structured_data);
                                structured_data = Some(extracted_structured_data);
                            }
                            Err(err) => {
                                error!("Failed to extract structured data: {}", err);
                            }
                        }
                    }
                    Err(err) => {
                        error!("Failed to parse structured_json schema: {}", err);
                    }
                }
            } else {
                info!("No attachment with structured_json schema found");
            }
        }
    } else {
        info!("No attachments found in payload, skipping content extraction");
    }

    ContentExtractionResult {
        extracted_content,
        structured_data,
    }
}

pub async fn extract_content_from_files(
    content: &str,
    structured_json: &str,
    mime_type: &str,
    file_name: &str,
    llm: Arc<dyn Llm + Send + Sync>,
) -> FileExtractionResponse {
    let timestamp = chrono::Utc::now().to_rfc3339();

    // Check if structured_json is provided and valid
    if structured_json.is_empty() {
        return FileExtractionResponse {
            timestamp,
            extracted_data: None,
            status_code: 400,
            status_message: format!("No structured JSON schema provided for file: {}", file_name),
            file_name: file_name.to_string(),
            mime_type: mime_type.to_string(),
        };
    }

    // Parse the structured_json string as JSON
    let schema = match serde_json::from_str::<serde_json::Value>(structured_json) {
        Ok(schema) => schema,
        Err(err) => {
            error!(
                "Failed to parse structured_json schema for file {}: {}",
                file_name, err
            );
            return FileExtractionResponse {
                timestamp,
                extracted_data: None,
                status_code: 400,
                status_message: format!("Invalid JSON schema for file {}: {}", file_name, err),
                file_name: file_name.to_string(),
                mime_type: mime_type.to_string(),
            };
        }
    };

    // Extract structured data using LLM
    match llm.structured_output(
        "test-agent".to_string(),
        "Extract the requested information from the provided document content.",
        "You are an expert document analyzer. Extract the requested information accurately from the document.",
        content,
        schema
    ).await {
        Ok(extracted_data) => {
            info!("Successfully extracted structured data from {} ({}): {:#?}", file_name, mime_type, extracted_data);
            FileExtractionResponse {
                timestamp,
                extracted_data: Some(extracted_data),
                status_code: 200,
                status_message: format!("Content extracted successfully from {} ({})", file_name, mime_type),
                file_name: file_name.to_string(),
                mime_type: mime_type.to_string(),
            }
        }
        Err(err) => {
            error!("Failed to extract structured data from {} ({}): {}", file_name, mime_type, err);
            FileExtractionResponse {
                timestamp,
                extracted_data: None,
                status_code: 500,
                status_message: format!("Failed to extract structured data from {} ({}): {}", file_name, mime_type, err),
                file_name: file_name.to_string(),
                mime_type: mime_type.to_string(),
            }
        }
    }
}

/// Helper function to extract readable text from binary data
/// This function filters out binary formatting codes and extracts only readable text content
fn extract_readable_text_from_binary(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);

    // Split text into potential words and filter for readable content
    let mut words = Vec::new();
    let mut current_word = String::new();

    for c in text.chars() {
        if c.is_ascii_alphabetic() || c.is_ascii_digit() {
            current_word.push(c);
        } else if c == ' ' || c == '\'' || c == '-' || c == '.' || c == ',' || c == '!' || c == '?'
        {
            // Handle punctuation and spaces
            if !current_word.is_empty() {
                current_word.push(c);
            } else if c == ' ' && !words.is_empty() {
                words.push(" ".to_string());
            }
        } else {
            // End of word - check if it's a valid word
            if !current_word.is_empty() {
                // Only keep words that are at least 2 characters and contain letters
                if current_word.len() >= 2 && current_word.chars().any(|c| c.is_ascii_alphabetic())
                {
                    words.push(current_word.clone());
                }
                current_word.clear();
            }
        }
    }

    // Add any remaining word
    if !current_word.is_empty()
        && current_word.len() >= 2
        && current_word.chars().any(|c| c.is_ascii_alphabetic())
    {
        words.push(current_word);
    }

    // Join words and clean up spacing
    let result = words.join(" ");

    // Clean up multiple spaces and normalize whitespace
    let cleaned = result
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .trim()
        .to_string();

    cleaned
}
