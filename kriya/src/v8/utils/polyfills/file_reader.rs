use rusty_v8 as v8;
use tracing::info;

pub fn setup_file_reader(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let file_reader = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut ret: v8::ReturnValue| {
            if args.length() < 2 {
                let error =
                    v8::String::new(scope, "FileReader requires buffer and filename parameters")
                        .unwrap();
                scope.throw_exception(error.into());
                return;
            }

            // Get the buffer (should be Uint8Array)
            let buffer_val = args.get(0);
            let filename = args.get(1).to_rust_string_lossy(scope);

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

            // Determine file type and extract text
            let text_content = match extract_text_from_buffer(&buffer_data, &filename) {
                Ok(text) => {
                    info!("Text extracted : {:?}", text);
                    text
                }
                Err(err) => {
                    let error_msg = format!("Failed to extract text: {}", err);
                    let error = v8::String::new(scope, &error_msg).unwrap();
                    scope.throw_exception(error.into());
                    return;
                }
            };

            let result = v8::String::new(scope, &text_content).unwrap();
            ret.set(result.into());
        },
    )
    .unwrap();

    let file_reader_key = v8::String::new(scope, "readFileContent").unwrap();
    global.set(scope, file_reader_key.into(), file_reader.into());
}

fn extract_text_from_buffer(
    buffer: &[u8],
    filename: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let _mime = mime_guess::from_path(filename);
    let extension = std::path::Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    match extension.as_str() {
        "pdf" => extract_pdf_text(buffer),
        "docx" => extract_docx_text(buffer),
        "doc" => extract_doc_text(buffer),
        "txt" | "md" | "json" | "xml" | "html" | "css" | "js" | "rs" | "py" | "java" | "cpp"
        | "c" | "h" => extract_plain_text(buffer),
        _ => {
            // Try to detect if it's plain text
            if is_likely_text(buffer) {
                extract_plain_text(buffer)
            } else {
                Err("Unsupported file format".into())
            }
        }
    }
}

fn extract_pdf_text(buffer: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    match pdf_extract::extract_text_from_mem(buffer) {
        Ok(text) => Ok(text),
        Err(e) => Err(format!("PDF extraction failed: {}", e).into()),
    }
}

fn extract_docx_text(buffer: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    use std::io::Cursor;
    use zip::ZipArchive;

    let cursor = Cursor::new(buffer);
    let mut archive = ZipArchive::new(cursor)?;

    // Try to find and read document.xml
    let mut document_xml = String::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if file.name() == "word/document.xml" {
            std::io::Read::read_to_string(&mut file, &mut document_xml)?;
            break;
        }
    }

    if document_xml.is_empty() {
        return Err("Could not find document.xml in DOCX file".into());
    }

    // Parse XML and extract text
    let mut reader = Reader::from_str(&document_xml);
    let mut text_content = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == b"w:t" {
                    in_text = true;
                }
            }
            Ok(Event::Text(e)) => {
                if in_text {
                    text_content.push_str(&e.unescape()?);
                }
            }
            Ok(Event::End(ref e)) => {
                if e.name().as_ref() == b"w:t" {
                    in_text = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parsing error: {}", e).into()),
            _ => {}
        }
    }

    Ok(text_content)
}

fn extract_doc_text(buffer: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    // For DOC files, we'll implement a basic text extraction
    // This is a simplified approach - for production use, consider using a more robust library

    // DOC files are complex binary format, this is a basic attempt to extract readable text
    let text = String::from_utf8_lossy(buffer);
    let mut result = String::new();

    // Simple heuristic: extract sequences of printable ASCII characters
    let mut current_word = String::new();
    for ch in text.chars() {
        if ch.is_ascii_graphic() || ch == ' ' {
            current_word.push(ch);
        } else {
            if current_word.len() > 2 && current_word.chars().any(|c| c.is_alphabetic()) {
                result.push_str(&current_word);
                result.push(' ');
            }
            current_word.clear();
        }
    }

    // Add the last word if it exists
    if current_word.len() > 2 {
        result.push_str(&current_word);
    }

    if result.trim().is_empty() {
        return Err("Could not extract readable text from DOC file".into());
    }

    Ok(result.trim().to_string())
}

fn extract_plain_text(buffer: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    // Try UTF-8 first
    if let Ok(text) = std::str::from_utf8(buffer) {
        return Ok(text.to_string());
    }

    // Try to detect encoding and convert
    let (cow, _encoding_used, had_errors) = encoding_rs::UTF_8.decode(buffer);
    if !had_errors {
        return Ok(cow.into_owned());
    }

    // Try common encodings
    let encodings = [
        encoding_rs::WINDOWS_1252,
        encoding_rs::ISO_8859_2,
        encoding_rs::UTF_16LE,
        encoding_rs::UTF_16BE,
    ];

    for encoding in &encodings {
        let (cow, _, had_errors) = encoding.decode(buffer);
        if !had_errors {
            return Ok(cow.into_owned());
        }
    }

    // Fallback: use UTF-8 with replacement characters
    Ok(String::from_utf8_lossy(buffer).into_owned())
}

fn is_likely_text(buffer: &[u8]) -> bool {
    if buffer.is_empty() {
        return false;
    }

    // Check if the buffer contains mostly printable characters
    let printable_count = buffer
        .iter()
        .take(1000) // Check first 1000 bytes
        .filter(|&&b| b.is_ascii_graphic() || b.is_ascii_whitespace())
        .count();

    let sample_size = std::cmp::min(buffer.len(), 1000);
    (printable_count as f64 / sample_size as f64) > 0.7
}
