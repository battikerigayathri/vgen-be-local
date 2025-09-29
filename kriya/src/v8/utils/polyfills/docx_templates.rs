use base64::{Engine as _, engine::general_purpose};
use rusty_v8 as v8;
use serde_json;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use tracing::{info, warn};
use zip::{ZipArchive, ZipWriter};

pub fn setup_docx_templates(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let create_report = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut ret: v8::ReturnValue| {
            if args.length() < 2 {
                let error =
                    v8::String::new(scope, "createReport requires buffer and payload parameters")
                        .unwrap();
                scope.throw_exception(error.into());
                return;
            }

            // Get the buffer (should be Uint8Array) - the DOCX template
            let buffer_val = args.get(0);
            let payload_val = args.get(1);

            // Convert V8 buffer to Rust Vec<u8>
            let buffer_data = if buffer_val.is_uint8_array() {
                let uint8_array = v8::Local::<v8::Uint8Array>::try_from(buffer_val).unwrap();
                let mut data = vec![0u8; uint8_array.byte_length()];
                uint8_array.copy_contents(&mut data);
                data
            } else if buffer_val.is_array_buffer() {
                let array_buffer = v8::Local::<v8::ArrayBuffer>::try_from(buffer_val).unwrap();
                let backing_store = array_buffer.get_backing_store();
                let data_ptr = backing_store.data();
                let data = if !data_ptr.is_null() {
                    unsafe {
                        std::slice::from_raw_parts(
                            data_ptr as *const u8,
                            backing_store.byte_length(),
                        )
                    }
                } else {
                    &[]
                };
                data.to_vec()
            } else {
                let error = v8::String::new(
                    scope,
                    "First argument must be a buffer (Uint8Array or ArrayBuffer)",
                )
                .unwrap();
                scope.throw_exception(error.into());
                return;
            };

            // Convert V8 payload to Rust HashMap
            let payload_json = match v8::json::stringify(scope, payload_val) {
                Some(json) => json,
                None => {
                    let error = v8::String::new(scope, "Failed to stringify payload").unwrap();
                    scope.throw_exception(error.into());
                    return;
                }
            };
            let payload_str = payload_json.to_rust_string_lossy(scope);
            let payload: HashMap<String, serde_json::Value> =
                match serde_json::from_str(&payload_str) {
                    Ok(p) => p,
                    Err(err) => {
                        let error_msg = format!("Failed to parse payload JSON: {}", err);
                        let error = v8::String::new(scope, &error_msg).unwrap();
                        scope.throw_exception(error.into());
                        return;
                    }
                };

            // Process the DOCX template with the payload
            info!("Processing DOCX template with {} variables", payload.len());

            let processed_buffer = match process_docx_template(&buffer_data, &payload) {
                Ok(buffer) => {
                    info!("DOCX template processed successfully");
                    buffer
                }
                Err(err) => {
                    let error_msg = format!("Failed to process DOCX template: {}", err);
                    warn!("DOCX processing error: {}", error_msg);
                    let error = v8::String::new(scope, &error_msg).unwrap();
                    scope.throw_exception(error.into());
                    return;
                }
            };

            // Convert the processed buffer to base64 string
            let base64_string = general_purpose::STANDARD.encode(&processed_buffer);
            let result_string = v8::String::new(scope, &base64_string).unwrap();
            ret.set(result_string.into());
        },
    )
    .unwrap();

    let create_report_key = v8::String::new(scope, "createReport").unwrap();
    global.set(scope, create_report_key.into(), create_report.into());
}

fn process_docx_template(
    buffer: &[u8],
    payload: &HashMap<String, serde_json::Value>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let cursor = Cursor::new(buffer);
    let mut archive = ZipArchive::new(cursor)?;

    // Create a new ZIP archive for the output
    let mut output_buffer = Vec::new();
    {
        let mut zip_writer = ZipWriter::new(Cursor::new(&mut output_buffer));

        // Process each file in the DOCX archive
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let file_name = file.name().to_string();

            let mut file_content = Vec::new();
            file.read_to_end(&mut file_content)?;

            // Process XML files that might contain template variables
            let processed_content = if file_name.ends_with(".xml")
                && (file_name.contains("document")
                    || file_name.contains("header")
                    || file_name.contains("footer"))
            {
                let content_str = String::from_utf8_lossy(&file_content);
                let processed = replace_template_variables(&content_str, payload)?;
                processed.into_bytes()
            } else {
                file_content
            };

            // Write the file to the new archive
            let options = zip::write::FileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip_writer.start_file(&file_name, options)?;
            zip_writer.write_all(&processed_content)?;
        }

        zip_writer.finish()?;
    }

    Ok(output_buffer)
}

pub fn replace_template_variables(
    content: &str,
    payload: &HashMap<String, serde_json::Value>,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut result = content.to_string();

    info!("Starting template variable replacement with {{}} delimiters");

    // Fix DOCX XML fragmentation first
    result = fix_fragmented_variables(&result);

    // Create replacements sorted by key length (longest first to avoid substring issues)
    let mut replacements: Vec<(String, String)> = Vec::new();

    for (key, value) in payload {
        let template_var = format!("{{{{{}}}}}", key);

        let replacement = match value {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            serde_json::Value::Bool(b) => b.to_string(),
            serde_json::Value::Null => String::new(),
            serde_json::Value::Array(arr) => arr
                .iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    _ => v.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
            serde_json::Value::Object(_) => serde_json::to_string(value)?,
        };

        replacements.push((template_var, replacement));
    }

    // Sort by pattern length (longest first)
    replacements.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    // Apply all replacements
    let mut total_replacements = 0;
    for (pattern, replacement) in replacements {
        let before_count = result.matches(&pattern).count();
        if before_count > 0 {
            result = result.replace(&pattern, &replacement);
            total_replacements += before_count;
            info!(
                "Replaced '{}' with '{}' ({} occurrences)",
                pattern, replacement, before_count
            );
        }
    }

    info!(
        "Template replacement completed: {} total replacements",
        total_replacements
    );
    Ok(result)
}

fn fix_fragmented_variables(content: &str) -> String {
    use regex::Regex;
    let mut result = content.to_string();

    info!("Starting comprehensive fragmentation fix for DOCX variables");

    // Strategy: Find and reconstruct multi-part fragmented variables
    let mut changed = true;
    let mut iterations = 0;
    const MAX_ITERATIONS: usize = 15;

    while changed && iterations < MAX_ITERATIONS {
        changed = false;
        iterations += 1;
        info!("Fragmentation fix iteration {}", iterations);

        // Pass 1: Handle complex multi-part fragmentation patterns like:
        // {{</w:t></w:r><w:r><w:t>r</w:t></w:r><w:r><w:t>esmed</w:t></w:r><w:r><w:t>e</w:t></w:r><w:r><w:t>ntity</w:t></w:r><w:r><w:t>}}
        let multi_part_pattern = Regex::new(r"(?s)<w:t[^>]*>\{\{</w:t></w:r>(?:<w:proofErr[^>]*/>)*(?:<w:r[^>]*>(?:<w:rPr[^>]*/>)?<w:t[^>]*>([a-zA-Z0-9]*)</w:t></w:r>(?:</w:proofErr>)?(?:<w:proofErr[^>]*/>)?)+<w:r[^>]*>(?:<w:rPr[^>]*/>)?<w:t[^>]*>\}\}</w:t>").unwrap();

        if multi_part_pattern.is_match(&result) {
            result = multi_part_pattern
                .replace_all(&result, |caps: &regex::Captures| {
                    // Extract all text content between the {{ and }}
                    let fragment = caps.get(0).unwrap().as_str();
                    let text_extraction = Regex::new(r"<w:t[^>]*>([^<]*)</w:t>").unwrap();
                    let mut variable_parts = Vec::new();

                    for text_match in text_extraction.find_iter(fragment) {
                        let text_content = text_extraction.replace(text_match.as_str(), "$1");
                        if text_content != "{{" && text_content != "}}" && !text_content.is_empty()
                        {
                            variable_parts.push(text_content.to_string());
                        }
                    }

                    if !variable_parts.is_empty() {
                        let variable_name = variable_parts.join("");
                        info!("Reconstructed fragmented variable: {}", variable_name);
                        format!("<w:t>{{{{{}}}}}</w:t>", variable_name)
                    } else {
                        fragment.to_string()
                    }
                })
                .to_string();
            changed = true;
            continue;
        }

        // Pass 2: Handle simpler fragmentation patterns with proof errors
        let proof_error_pattern = Regex::new(r"(?s)<w:t[^>]*>\{\{</w:t></w:r><w:proofErr[^>]*/><w:r[^>]*><w:t[^>]*>([a-zA-Z][a-zA-Z0-9]*)</w:t></w:r><w:proofErr[^>]*/><w:r[^>]*><w:t[^>]*>\}\}</w:t>").unwrap();
        if proof_error_pattern.is_match(&result) {
            result = proof_error_pattern
                .replace_all(&result, "<w:t>{{$1}}</w:t>")
                .to_string();
            info!("Applied proof error pattern fix");
            changed = true;
            continue;
        }

        // Pass 3: Fix basic 3-part patterns: <w:t>{{</w:t>...<w:t>varname</w:t>...<w:t>}}</w:t>
        let basic_3part = Regex::new(r"(?s)<w:t[^>]*>\{\{</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>([a-zA-Z][a-zA-Z0-9]*)</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>\}\}</w:t>").unwrap();
        if basic_3part.is_match(&result) {
            result = basic_3part
                .replace_all(&result, "<w:t>{{$1}}</w:t>")
                .to_string();
            info!("Applied basic 3-part fix");
            changed = true;
            continue;
        }

        // Pass 4: Fix patterns with extra content: <w:t>}} {{</w:t>...<w:t>varname</w:t>...<w:t>}}</w:t>
        let adjacent_vars = Regex::new(r"(?s)<w:t[^>]*>\}\}\s+\{\{</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>([a-zA-Z][a-zA-Z0-9]*)</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>\}\}</w:t>").unwrap();
        if adjacent_vars.is_match(&result) {
            result = adjacent_vars
                .replace_all(&result, "<w:t>}} {{$1}}</w:t>")
                .to_string();
            info!("Applied adjacent variables fix");
            changed = true;
            continue;
        }

        // Pass 5: Fix space-prefixed patterns: <w:t> {{</w:t>...<w:t>varname</w:t>...<w:t>}}</w:t>
        let space_prefix = Regex::new(r"(?s)<w:t[^>]*>\s+\{\{</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>([a-zA-Z][a-zA-Z0-9]*)</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>\}\}</w:t>").unwrap();
        if space_prefix.is_match(&result) {
            result = space_prefix
                .replace_all(&result, "<w:t> {{$1}}</w:t>")
                .to_string();
            info!("Applied space-prefix fix");
            changed = true;
            continue;
        }

        // Pass 6: General 2-part fixes
        let two_part_start = Regex::new(
            r"(?s)<w:t[^>]*>\{\{([a-zA-Z][a-zA-Z0-9]*)</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>\}\}</w:t>",
        )
        .unwrap();
        if two_part_start.is_match(&result) {
            result = two_part_start
                .replace_all(&result, "<w:t>{{$1}}</w:t>")
                .to_string();
            info!("Applied 2-part start fix");
            changed = true;
            continue;
        }

        let two_part_end = Regex::new(
            r"(?s)<w:t[^>]*>\{\{</w:t>\s*</w:r>\s*<w:r[^>]*>\s*(?:<w:rPr[^>]*/>)?\s*<w:t[^>]*>([a-zA-Z][a-zA-Z0-9]*)\}\}</w:t>",
        )
        .unwrap();
        if two_part_end.is_match(&result) {
            result = two_part_end
                .replace_all(&result, "<w:t>{{$1}}</w:t>")
                .to_string();
            info!("Applied 2-part end fix");
            changed = true;
            continue;
        }

        // Pass 7: Handle extremely fragmented patterns by collecting text between {{ and }}
        let extreme_fragmentation =
            Regex::new(r"(?s)<w:t[^>]*>\{\{</w:t>.*?<w:t[^>]*>\}\}</w:t>").unwrap();

        if extreme_fragmentation.is_match(&result) {
            result = extreme_fragmentation
                .replace_all(&result, |caps: &regex::Captures| {
                    let fragment = caps.get(0).unwrap().as_str();

                    // Skip if it looks like it's already properly formed
                    if !fragment.contains("</w:r>") {
                        return fragment.to_string();
                    }

                    // Extract all text content between the tags
                    let inner_text_pattern = Regex::new(r"<w:t[^>]*>([^<]*)</w:t>").unwrap();
                    let mut all_text = String::new();
                    let mut inside_variable = false;

                    for text_match in inner_text_pattern.find_iter(fragment) {
                        let text_content = inner_text_pattern.replace(text_match.as_str(), "$1");
                        if text_content == "{{" {
                            inside_variable = true;
                        } else if text_content == "}}" {
                            inside_variable = false;
                        } else if inside_variable && !text_content.is_empty() {
                            all_text.push_str(&text_content);
                        }
                    }

                    // If we found variable text, reconstruct it
                    if !all_text.is_empty() && all_text.chars().all(|c| c.is_alphanumeric()) {
                        info!("Reconstructed extremely fragmented variable: {}", all_text);
                        format!("<w:t>{{{{{}}}}}</w:t>", all_text)
                    } else {
                        fragment.to_string()
                    }
                })
                .to_string();
            changed = true;
            continue;
        }
    }

    info!(
        "Fragmentation fix completed after {} iterations",
        iterations
    );
    result
}

// Helper function to validate if a string contains only valid variable name characters
fn is_valid_variable_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().unwrap().is_ascii_lowercase()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.len() <= 50 // Reasonable limit
}

// Helper function to extract variable names from fragmented content
fn extract_potential_variables(content: &str) -> Vec<String> {
    use regex::Regex;
    let var_pattern = Regex::new(r"\{\{([a-z][a-z0-9]*)\}\}").unwrap();
    var_pattern
        .captures_iter(content)
        .map(|cap| cap.get(1).unwrap().as_str().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn test_simple_variable_replacement() {
        let content = r#"<w:document><w:p><w:r><w:t>{{name}}</w:t></w:r></w:p></w:document>"#;
        let mut payload = HashMap::new();
        payload.insert("name".to_string(), json!("John Doe"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("John Doe"));
        assert!(!result.contains("{{name}}"));
    }

    #[test]
    fn test_improved_three_part_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{</w:t>
            </w:r><w:r>
                <w:t>company</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("company".to_string(), json!("ResMed Inc"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("ResMed Inc"));
        assert!(!result.contains("{{company}}"));
    }

    #[test]
    fn test_improved_two_part_start_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{company</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("company".to_string(), json!("ResMed Corp"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("ResMed Corp"));
        assert!(!result.contains("{{company}}"));
    }

    #[test]
    fn test_improved_two_part_end_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{</w:t>
            </w:r><w:r>
                <w:t>location}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("location".to_string(), json!("California"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("California"));
        assert!(!result.contains("{{location}}"));
    }

    #[test]
    fn test_space_prefixed_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t> {{</w:t>
            </w:r><w:r>
                <w:t>address</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("address".to_string(), json!("123 Main St"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains(" 123 Main St"));
        assert!(!result.contains("{{address}}"));
    }

    #[test]
    fn test_adjacent_variables_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>}} {{</w:t>
            </w:r><w:r>
                <w:t>name</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("name".to_string(), json!("John Smith"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("}} John Smith"));
        assert!(!result.contains("{{name}}"));
    }

    #[test]
    fn test_realistic_docx_fragmentation_scenario() {
        // This simulates the exact problem you're experiencing
        let content = r#"<w:document>
            <w:p><w:r><w:t>Parties:</w:t></w:r></w:p>
            <w:p><w:r>
                <w:t>{{</w:t>
            </w:r><w:r>
                <w:t>company</w:t>
            </w:r><w:r>
                <w:t>}} {{</w:t>
            </w:r><w:r>
                <w:t>address</w:t>
            </w:r><w:r>
                <w:t>}} and its affiliates; and</w:t>
            </w:r></w:p>
            <w:p><w:r>
                <w:t> {{</w:t>
            </w:r><w:r>
                <w:t>location</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        println!("🔍 Testing realistic fragmentation scenario");
        println!("📝 Input content: {}", content);

        let mut payload = HashMap::new();
        payload.insert("company".to_string(), json!("ResMed Corporation"));
        payload.insert("address".to_string(), json!("San Diego, CA"));
        payload.insert("location".to_string(), json!("California"));

        println!("📊 Payload: {:?}", payload);

        let result = replace_template_variables(content, &payload).unwrap();
        println!("📄 Result: {}", result);

        // Verify all variables are replaced
        assert!(result.contains("ResMed Corporation"));
        assert!(result.contains("San Diego, CA"));
        assert!(result.contains("California"));

        // Verify no unreplaced variables remain
        assert!(!result.contains("{{company}}"));
        assert!(!result.contains("{{address}}"));
        assert!(!result.contains("{{location}}"));

        // Verify structure is correct
        assert!(result.contains("ResMed Corporation San Diego, CA and its affiliates; and"));
        assert!(result.contains(" California"));
    }

    #[test]
    fn test_complex_multi_variable_fragmentation() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{</w:t>
            </w:r><w:r>
                <w:t>name</w:t>
            </w:r><w:r>
                <w:t>}} works at {{</w:t>
            </w:r><w:r>
                <w:t>company</w:t>
            </w:r><w:r>
                <w:t>}} in {{</w:t>
            </w:r><w:r>
                <w:t>city</w:t>
            </w:r><w:r>
                <w:t>}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("name".to_string(), json!("Alice"));
        payload.insert("company".to_string(), json!("ResMed"));
        payload.insert("city".to_string(), json!("Boston"));

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("Alice works at ResMed in Boston"));
        assert!(!result.contains("{{name}}"));
        assert!(!result.contains("{{company}}"));
        assert!(!result.contains("{{city}}"));
    }

    #[test]
    fn test_multiple_variable_replacement() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{name}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{address}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{age}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("name".to_string(), json!("Jane Smith"));
        payload.insert("address".to_string(), json!("123 Main St"));
        payload.insert("age".to_string(), json!(25));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("Jane Smith"));
        assert!(result.contains("123 Main St"));
        assert!(result.contains("25"));
        assert!(!result.contains("{{name}}"));
        assert!(!result.contains("{{address}}"));
        assert!(!result.contains("{{age}}"));
    }

    #[test]
    fn test_fragmented_variable_fixing() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{na</w:t>
            </w:r><w:r>
                <w:t>me}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let fixed = fix_fragmented_variables(content);
        assert!(fixed.contains("<w:t>{{name}}</w:t>"));
    }

    #[test]
    fn test_three_way_fragmented_variable_fixing() {
        let content = r#"<w:document>
            <w:p><w:r>
                <w:t>{{add</w:t>
            </w:r><w:r>
                <w:t>re</w:t>
            </w:r><w:r>
                <w:t>ss}}</w:t>
            </w:r></w:p>
        </w:document>"#;

        let fixed = fix_fragmented_variables(content);
        assert!(fixed.contains("<w:t>{{address}}</w:t>"));
    }

    #[test]
    fn test_variable_types() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{stringval}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{numberval}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{boolval}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{nullval}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{arrayval}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("stringval".to_string(), json!("Hello"));
        payload.insert("numberval".to_string(), json!(42));
        payload.insert("boolval".to_string(), json!(true));
        payload.insert("nullval".to_string(), json!(null));
        payload.insert("arrayval".to_string(), json!(["a", "b"]));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("Hello"));
        assert!(result.contains("42"));
        assert!(result.contains("true"));
        assert!(result.contains("a, b"));

        // Null values are replaced with empty strings, so the variable should be gone
        assert!(!result.contains("{{nullval}}"));
    }

    #[test]
    fn test_no_variables_to_replace() {
        let content =
            r#"<w:document><w:p><w:r><w:t>No variables here</w:t></w:r></w:p></w:document>"#;
        let payload = HashMap::new();

        let result = replace_template_variables(content, &payload).unwrap();
        assert_eq!(result, content);
    }

    #[test]
    fn test_variable_not_in_payload() {
        let content =
            r#"<w:document><w:p><w:r><w:t>{{missingvariable}}</w:t></w:r></w:p></w:document>"#;
        let payload = HashMap::new();

        let result = replace_template_variables(content, &payload).unwrap();
        // Variable should remain unchanged if not in payload
        assert!(result.contains("{{missingvariable}}"));
    }

    #[test]
    fn test_longest_variable_first() {
        // Test that longer variable names are replaced first to avoid substring issues
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{name}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{nametitle}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("name".to_string(), json!("John"));
        payload.insert("nametitle".to_string(), json!("Mr. John Doe"));

        let result = replace_template_variables(content, &payload).unwrap();
        assert!(result.contains("John"));
        assert!(result.contains("Mr. John Doe"));
        // Make sure nametitle wasn't partially replaced by name
        assert!(!result.contains("Mr. Johnhn Doe"));
    }
}
