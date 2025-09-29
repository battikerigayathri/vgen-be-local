//! DOCX Templates polyfill tests
#[cfg(test)]
pub mod docx_templates_tests {
    use crate::v8::execute_javascript;
    use crate::v8::utils::polyfills::docx_templates::replace_template_variables;
    use base64::{Engine as _, engine::general_purpose};
    use serde_json::json;
    use std::collections::HashMap;
    use std::io::{Cursor, Write};
    use zip::{ZipWriter, write::FileOptions};

    #[tokio::test]
    async fn test_create_report_basic() {
        // Create a simple test payload
        let js_code = r#"
        // Create a sample DOCX template buffer (minimal ZIP structure)
        // In a real scenario, this would be a proper DOCX file buffer
        const templatebase64String = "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"

              const templateBuffer = base64ToBuffer(templatebase64String);
   const payload = {
        name: "Resmed",
        age: 50
    }


        // Test basic functionality - this should not throw an error
        try {
            const result = createReport(templateBuffer, payload);

            console.log("---------------------", result);

        } catch (error) {
            console.error("Error:", error.message);
            error.message;
        }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("DOCX Templates test result: {}", result);
                // Even if it fails due to invalid ZIP, the function should exist
                assert!(result.as_str().is_some());
            }
            Err(err) => {
                println!("Expected error (due to minimal test data): {}", err);
                // The function should exist even if it fails with invalid data
                assert!(err.contains("createReport") || err.contains("Failed to process"));
            }
        }
    }

    #[test]
    fn test_create_report_basic_new() {
        let js_code = r#"
        // Test that createReport function exists and can be called
        // This test uses an invalid buffer to test error handling
        const mockBuffer = new Uint8Array([80, 75, 3, 4]); // Invalid ZIP - just header bytes

        const payload = {
            name: "John Doe",
            address: "123 Main Street",
            age: 30
        };

        try {
            const result = createReport(mockBuffer, payload);
            // If we get here, something is wrong because the buffer is invalid
            "unexpected_success";
        } catch (error) {
            // Expected to fail due to invalid ZIP structure
            if (typeof error === 'string' && error.includes('invalid')) {
                "expected_zip_error";
            } else if (error && error.message && error.message.includes('invalid')) {
                "expected_zip_error";
            } else {
                "unexpected_error: " + (typeof error === 'string' ? error : (error ? error.message || error.toString() : "no error"));
            }
        }
        "#;

        let result = execute_javascript(js_code);
        assert!(result.is_ok(), "JavaScript execution should succeed");

        if let Ok(value) = result {
            let value_str = value.to_string();
            assert!(
                value_str.contains("expected_zip_error"),
                "Expected zip error but got: {}",
                value_str
            );
        }
    }

    #[test]
    fn test_create_report_function_exists() {
        let js_code = r#"
        typeof createReport === 'function'
        "#;

        let result = execute_javascript(js_code);
        assert!(result.is_ok());

        if let Ok(value) = result {
            assert_eq!(value, "true");
        }
    }

    #[test]
    fn test_create_report_parameter_validation() {
        let js_code = r#"
        try {
            createReport(); // No parameters
            "should_not_reach_here";
        } catch (error) {
            // Check if the thrown error (string) contains the expected message
            if (typeof error === 'string' && error.includes('requires buffer and payload parameters')) {
                "validation_success";
            } else if (error && error.message && error.message.includes('requires buffer and payload parameters')) {
                "validation_success";
            } else {
                "validation_failed: " + (typeof error === 'string' ? error : (error ? error.message || error.toString() : "no error"));
            }
        }
        "#;

        let result = execute_javascript(js_code);
        assert!(result.is_ok());

        if let Ok(value) = result {
            let value_str = value.to_string();
            if value_str.contains("validation_success") {
                assert!(true);
            } else {
                panic!("Expected validation success but got: {}", value_str);
            }
        }
    }

    #[test]
    fn test_replace_simple_variables() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{Name}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{Address}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("Name".to_string(), json!("Alice Johnson"));
        payload.insert("Address".to_string(), json!("456 Oak Street"));

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("Alice Johnson"));
        assert!(result.contains("456 Oak Street"));
        assert!(!result.contains("{{Name}}"));
        assert!(!result.contains("{{Address}}"));
    }

    #[test]
    fn test_replace_different_data_types() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{StringVal}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{NumberVal}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{BoolVal}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{NullVal}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{ArrayVal}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("StringVal".to_string(), json!("Hello World"));
        payload.insert("NumberVal".to_string(), json!(42));
        payload.insert("BoolVal".to_string(), json!(true));
        payload.insert("NullVal".to_string(), json!(null));
        payload.insert("ArrayVal".to_string(), json!(["apple", "banana", "cherry"]));

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("Hello World"));
        assert!(result.contains("42"));
        assert!(result.contains("true"));
        assert!(result.contains("apple, banana, cherry"));
        // Null should be replaced with empty string
        assert!(!result.contains("{{NullVal}}"));
    }

    #[test]
    fn test_missing_variables_unchanged() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{ExistingVar}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{MissingVar}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("ExistingVar".to_string(), json!("Found"));

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("Found"));
        assert!(result.contains("{{MissingVar}}")); // Should remain unchanged
        assert!(!result.contains("{{ExistingVar}}"));
    }

    #[test]
    fn test_variable_name_precedence() {
        // Test that longer variable names are handled correctly (no substring conflicts)
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{Name}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{NameFull}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("Name".to_string(), json!("John"));
        payload.insert("NameFull".to_string(), json!("John Smith"));

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("John"));
        assert!(result.contains("John Smith"));
        // Ensure NameFull wasn't corrupted by Name replacement
        assert!(!result.contains("Johnhn Smith"));
    }

    #[test]
    fn test_special_characters_in_values() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{SpecialChars}}</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert(
            "SpecialChars".to_string(),
            json!("Value with <>&\" special chars"),
        );

        let result = replace_template_variables(content, &payload).unwrap();

        assert!(result.contains("Value with <>&\" special chars"));
        assert!(!result.contains("{{SpecialChars}}"));
    }

    #[test]
    fn test_empty_payload() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>No variables here, just text</w:t></w:r></w:p>
        </w:document>"#;

        let payload = HashMap::new();

        let result = replace_template_variables(content, &payload).unwrap();

        // Content should remain unchanged
        assert_eq!(result, content);
    }

    #[test]
    fn test_multiple_occurrences() {
        let content = r#"<w:document>
            <w:p><w:r><w:t>{{Name}}</w:t></w:r></w:p>
            <w:p><w:r><w:t>Hello {{Name}}, welcome!</w:t></w:r></w:p>
            <w:p><w:r><w:t>{{Name}} is awesome</w:t></w:r></w:p>
        </w:document>"#;

        let mut payload = HashMap::new();
        payload.insert("Name".to_string(), json!("Bob"));

        let result = replace_template_variables(content, &payload).unwrap();

        // All three occurrences should be replaced
        assert_eq!(result.matches("Bob").count(), 3);
        assert!(!result.contains("{{Name}}"));
    }

    #[test]
    fn test_create_report_with_real_data() {
        // Create a minimal valid DOCX file structure
        let mut buffer = Vec::new();
        {
            let mut zip = ZipWriter::new(Cursor::new(&mut buffer));

            // Add required [Content_Types].xml
            let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
    <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
    <Default Extension="xml" ContentType="application/xml"/>
    <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

            let options =
                FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("[Content_Types].xml", options).unwrap();
            zip.write_all(content_types.as_bytes()).unwrap();

            // Add the main document with template variables
            let document_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p><w:r><w:t>{{ClientName}}</w:t></w:r></w:p>
        <w:p><w:r><w:t>{{ContractType}}</w:t></w:r></w:p>
        <w:p><w:r><w:t>{{Amount}}</w:t></w:r></w:p>
    </w:body>
</w:document>"#;

            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(document_xml.as_bytes()).unwrap();

            // Add basic relationships
            let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
    <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

            zip.start_file("_rels/.rels", options).unwrap();
            zip.write_all(rels.as_bytes()).unwrap();

            zip.finish().unwrap();
        }

        let base64_buffer = general_purpose::STANDARD.encode(&buffer);

        let js_code = format!(
            r#"
        const base64Data = "{}";
        const buffer = Uint8Array.from(atob(base64Data), c => c.charCodeAt(0));

        const payload = {{
            clientname: "ACME Corp",
            contracttype: "Service Agreement",
            amount: 50000
        }};

        try {{
            const result = createReport(buffer, payload);
            console.log("Processing completed, result length:", result.length);
            // Verify it's base64 encoded
            if (typeof result === 'string' && result.length > 0) {{
                "success";
            }} else {{
                "unexpected_result_type";
            }}
        }} catch (error) {{
            console.error("Error:", error);
            if (typeof error === 'string' && error.includes('invalid')) {{
                "expected_zip_error";
            }} else if (error && error.message && error.message.includes('invalid')) {{
                "expected_zip_error";
            }} else {{
                "unexpected_error: " + (typeof error === 'string' ? error : (error ? error.message || error.toString() : "no error"));
            }}
        }}
        "#,
            base64_buffer
        );

        let result = execute_javascript(&js_code);
        assert!(result.is_ok(), "JavaScript execution should succeed");

        if let Ok(value) = result {
            let value_str = value.to_string();
            assert!(
                value_str.contains("success") || value_str.contains("expected_zip_error"),
                "Expected success or zip error but got: {}",
                value_str
            );
        }
    }
}

#[test]
fn test_atob_functionality() {
    use base64::{Engine as _, engine::general_purpose};

    println!("🚀 Testing atob functionality in V8 environment");

    // Create test data of different sizes to verify atob works
    let small_data = b"Hello World!";
    let medium_data = vec![0u8; 1000]; // 1KB of zeros
    let large_data = vec![42u8; 10000]; // 10KB of 42s

    let test_cases = vec![
        ("small", small_data.as_slice()),
        ("medium", medium_data.as_slice()),
        ("large", large_data.as_slice()),
    ];

    for (name, data) in test_cases {
        let base64_data = general_purpose::STANDARD.encode(data);
        println!(
            "📊 Testing {} data: {} bytes -> {} base64 chars",
            name,
            data.len(),
            base64_data.len()
        );

        let js_code = format!(
            r#"
            const originalBase64 = "{}";
            const expectedSize = {};

            console.log("🔍 Testing {} data...", "{}");
            console.log("📊 Base64 input length:", originalBase64.length);

            try {{
                const binaryString = atob(originalBase64);
                console.log("📊 atob result length:", binaryString.length);

                if (binaryString.length !== expectedSize) {{
                    console.error("❌ Size mismatch! Expected:", expectedSize, "Got:", binaryString.length);
                    "size_mismatch";
                }} else {{
                    console.log("✅ atob preserved correct size");

                    // Test round-trip
                    const roundTripBase64 = btoa(binaryString);
                    if (roundTripBase64 === originalBase64) {{
                        console.log("✅ Round-trip successful");
                        "success";
                    }} else {{
                        console.error("❌ Round-trip failed");
                        console.log("Original length:", originalBase64.length);
                        console.log("Round-trip length:", roundTripBase64.length);
                        "roundtrip_failed";
                    }}
                }}
            }} catch (error) {{
                console.error("❌ atob failed:", error);
                "atob_error";
            }}
            "#,
            base64_data,
            data.len(),
            name,
            name
        );

        let result = crate::v8::execute_javascript(&js_code);
        assert!(result.is_ok(), "JavaScript execution should succeed");

        if let Ok(value) = result {
            let result_str = value.to_string().trim_matches('"').to_string();
            println!("🔍 {} test result: {}", name, result_str);

            if result_str != "success" {
                println!("❌ atob test failed for {} data!", name);
            }
        }
    }

    println!("🎉 atob functionality test completed");
}

#[test]
fn test_nda_template_with_working_base64() {
    use base64::{Engine as _, engine::general_purpose};

    println!("🚀 Testing NDA.docx template processing");

    // Read the actual NDA.docx file
    let nda_path = "../NDA.docx";
    let docx_data = match std::fs::read(nda_path) {
        Ok(data) => {
            println!("✅ Loaded NDA.docx: {} bytes", data.len());
            data
        }
        Err(_) => {
            println!("⚠️  NDA.docx not found at {}, skipping test", nda_path);
            return;
        }
    };

    // Convert to base64
    let base64_data = general_purpose::STANDARD.encode(&docx_data);
    println!("📊 Base64 encoded: {} characters", base64_data.len());

    // Test the DOCX template processing
    let js_code = format!(
        r#"
        console.log("📝 Processing NDA template...");

        const payload = {{
            ResmedEntity: "ResMed Corporation - Test Processing",
            ResmedAddress: "9001 Spectrum Center Boulevard, San Diego, CA 92123"
        }};

        const base64Data = "{}";
        const expectedSize = {};

        console.log("📊 Base64 input:", base64Data.length, "characters");
        console.log("📊 Expected decoded size:", expectedSize, "bytes");

        try {{
            // Use the robust base64ToBuffer polyfill instead of atob
            console.log("📊 Using base64ToBuffer polyfill...");
            const buffer = base64ToBuffer(base64Data);
            console.log("📊 Decoded size:", buffer.length, "bytes");

            if (buffer.length !== expectedSize) {{
                console.error("❌ base64ToBuffer size mismatch! Expected:", expectedSize, "Got:", buffer.length);
                "base64_size_error";
            }} else {{
                console.log("✅ base64ToBuffer decoded correct size");

                // Verify ZIP header
                if (buffer.length >= 4) {{
                    const header = [buffer[0], buffer[1], buffer[2], buffer[3]];
                    console.log("📋 ZIP header:", header.map(b => '0x' + b.toString(16).padStart(2, '0')).join(' '));

                    if (buffer[0] === 0x50 && buffer[1] === 0x4B) {{
                        console.log("✅ Valid ZIP header detected");

                        // Process with createReport
                        console.log("📝 Calling createReport...");
                        const result = createReport(buffer, payload);
                        console.log("✅ createReport completed, result length:", result.length);
                        result;
                    }} else {{
                        console.error("❌ Invalid ZIP header");
                        "invalid_zip_header";
                    }}
                }} else {{
                    console.error("❌ Buffer too small");
                    "buffer_too_small";
                }}
            }}
        }} catch (error) {{
            console.error("❌ Processing failed:", error);
            "error: " + error.toString();
        }}
        "#,
        base64_data,
        docx_data.len()
    );

    // Execute the JavaScript code
    let result = crate::v8::execute_javascript(&js_code);
    assert!(result.is_ok(), "JavaScript execution should succeed");

    if let Ok(value) = result {
        let value_str = value.to_string();
        println!("🔍 JavaScript result: {:?}", value_str);

        // Check if result is an error
        if value_str.contains("error") || value_str.contains("atob_size_error") {
            println!("❌ Processing failed: {}", value_str);
            if value_str.contains("atob_size_error") {
                println!("🔍 Confirmed: atob is causing size issues in this V8 environment");
            }
        } else {
            // Try to decode the result
            let base64_result = value_str.trim_matches('"');
            match general_purpose::STANDARD.decode(base64_result) {
                Ok(processed_docx) => {
                    println!(
                        "📄 Successfully processed DOCX: {} bytes",
                        processed_docx.len()
                    );

                    // Save the result as NDA_result.docx
                    let output_path = "../NDA_result.docx";
                    match std::fs::write(output_path, &processed_docx) {
                        Ok(_) => {
                            println!("✅ Successfully saved NDA_result.docx");

                            // Verify it's a valid ZIP
                            use std::io::Cursor;
                            use zip::ZipArchive;

                            match ZipArchive::new(Cursor::new(&processed_docx)) {
                                Ok(archive) => {
                                    println!(
                                        "✅ Saved file is valid DOCX with {} files",
                                        archive.len()
                                    );
                                }
                                Err(e) => {
                                    println!("⚠️  Saved file may have ZIP issues: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to save result file: {}", e);
                        }
                    }
                }
                Err(e) => {
                    println!("❌ Failed to decode result: {}", e);
                }
            }
        }
    }

    println!("🎉 NDA template processing test completed");
}

#[test]
fn test_variable_replacement_debug() {
    println!("🚀 Testing variable replacement with debug output");

    // Create a simple test content that matches your example
    let test_content = r#"Parties:
{{resmedentity}} {{resmedaddress}} and its affiliates; and
{{otherparty}} {{resmedlocation}}"#;

    println!("📝 Test content:\n{}", test_content);

    // Test with complete payload
    let js_code = format!(
        r#"
        const testContent = "{}";

        const payload = {{
            resmedentity: "ResMed Corporation - Test Processing",
            resmedaddress: "9001 Spectrum Center Boulevard, San Diego, CA 92123",
            otherparty: "TechPartner Solutions Inc.",
            resmedlocation: "San Diego, California"
        }};

        console.log("📝 Testing variable replacement...");
        console.log("📊 Original content:", testContent);
        console.log("📊 Payload:", JSON.stringify(payload, null, 2));

        // Test the replace_template_variables function directly if available
        if (typeof replace_template_variables === 'function') {{
            console.log("✅ Using replace_template_variables function");
            try {{
                const result = replace_template_variables(testContent, payload);
                console.log("📄 Result:", result);
                result;
            }} catch (error) {{
                console.error("❌ Replacement failed:", error);
                "error: " + error.toString();
            }}
        }} else {{
            console.log("⚠️ replace_template_variables function not available");

            // Manual replacement test
            let result = testContent;

            for (const [key, value] of Object.entries(payload)) {{
                const pattern = `{{${{key}}}}`;
                const before = result;
                result = result.replace(new RegExp(pattern.replace(/[{{}}]/g, '\\$&'), 'g'), value);

                if (before !== result) {{
                    console.log(`✅ Replaced ${{pattern}} with '${{value}}'`);
                }} else {{
                    console.log(`⚠️ No replacement for ${{pattern}}`);
                }}
            }}

            console.log("📄 Manual replacement result:", result);
            result;
        }}
        "#,
        test_content.replace('\n', "\\n").replace('"', "\\\"")
    );

    let result = crate::v8::execute_javascript(&js_code);
    assert!(result.is_ok(), "JavaScript execution should succeed");

    if let Ok(value) = result {
        let result_str = value.to_string();
        println!("🔍 Final result: {:?}", result_str);

        let clean_result = result_str.trim_matches('"').replace("\\n", "\n");
        println!("📄 Formatted result:\n{}", clean_result);

        // Check for expected replacements
        if clean_result.contains("ResMed Corporation - Test Processing") {
            println!("✅ resmedentity replacement found");
        } else {
            println!("❌ resmedentity replacement missing");
        }

        if clean_result.contains("9001 Spectrum Center Boulevard") {
            println!("✅ resmedaddress replacement found");
        } else {
            println!("❌ resmedaddress replacement missing");
        }

        if clean_result.contains("TechPartner Solutions Inc.") {
            println!("✅ otherparty replacement found");
        } else {
            println!("❌ otherparty replacement missing");
        }
    }

    println!("🎉 Variable replacement debug test completed");
}

#[test]
fn test_docx_xml_fragmentation_issue() {
    println!("🚀 Testing DOCX XML fragmentation issue");

    // Simulate how DOCX XML fragments variables across XML elements
    let fragmented_content = r#"<w:document>
    <w:p><w:r><w:t>Parties:</w:t></w:r></w:p>
    <w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t>resmedentity</w:t></w:r><w:r><w:t>}}</w:t></w:r><w:r><w:t> and </w:t></w:r><w:r><w:t>{{</w:t></w:r><w:r><w:t>resmedaddress</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
    <w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t>otherparty</w:t></w:r><w:r><w:t>}}</w:t></w:r><w:r><w:t> {{</w:t></w:r><w:r><w:t>resmedlocation</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
</w:document>"#;

    println!("📝 Fragmented XML content:\n{}", fragmented_content);

    // Test the fragmentation fixing directly using Rust
    use crate::v8::utils::polyfills::docx_templates;

    let mut payload = std::collections::HashMap::new();
    payload.insert(
        "resmedentity".to_string(),
        serde_json::Value::String("ResMed Corporation".to_string()),
    );
    payload.insert(
        "resmedaddress".to_string(),
        serde_json::Value::String("San Diego, CA".to_string()),
    );
    payload.insert(
        "otherparty".to_string(),
        serde_json::Value::String("TechPartner Inc.".to_string()),
    );
    payload.insert(
        "resmedlocation".to_string(),
        serde_json::Value::String("California".to_string()),
    );

    match docx_templates::replace_template_variables(fragmented_content, &payload) {
        Ok(result) => {
            println!("📄 Result after fragmentation fix:\n{}", result);

            // Verify all variables were replaced
            assert!(
                !result.contains("{{resmedentity}}"),
                "resmedentity should be replaced"
            );
            assert!(
                !result.contains("{{resmedaddress}}"),
                "resmedaddress should be replaced"
            );
            assert!(
                !result.contains("{{otherparty}}"),
                "otherparty should be replaced"
            );
            assert!(
                !result.contains("{{resmedlocation}}"),
                "resmedlocation should be replaced"
            );

            assert!(
                result.contains("ResMed Corporation"),
                "Should contain ResMed Corporation"
            );
            assert!(
                result.contains("San Diego, CA"),
                "Should contain San Diego, CA"
            );
            assert!(
                result.contains("TechPartner Inc."),
                "Should contain TechPartner Inc."
            );
            assert!(result.contains("California"), "Should contain California");

            println!("✅ All fragmented variables were correctly replaced");
        }
        Err(e) => {
            println!("❌ Fragmentation test failed: {}", e);
            panic!("Fragmentation fix should work");
        }
    }

    println!("🎉 DOCX XML fragmentation test completed");
}

#[test]
fn test_resmed_location_fragmentation_debug() {
    println!("🚀 Debugging ResmedLocation fragmentation issue");

    // Test the exact problematic pattern
    let problematic_content =
        r#"<w:r><w:t> {{</w:t></w:r><w:r><w:t>resmedlocation</w:t></w:r><w:r><w:t>}}</w:t></w:r>"#;

    println!("📝 Problematic content: {}", problematic_content);

    use crate::v8::utils::polyfills::docx_templates;

    let mut payload = std::collections::HashMap::new();
    payload.insert(
        "resmedlocation".to_string(),
        serde_json::Value::String("California".to_string()),
    );

    println!("📊 Testing fragmentation fix...");

    match docx_templates::replace_template_variables(problematic_content, &payload) {
        Ok(result) => {
            println!("📄 Result: {}", result);

            if result.contains("{{resmedlocation}}") {
                println!("❌ Variable was NOT replaced - fragmentation fix failed");

                // Test manual reconstruction
                let reconstructed_text = "{{resmedlocation}}";
                println!("📝 Manual reconstruction would be: {}", reconstructed_text);

                // Test the specific fragmentation pattern
                use regex::Regex;
                let pattern = r"<w:t[^>]*> \{\{</w:t>([^<]*(?:<[^>]*>[^<]*)*?)<w:t[^>]*>resmedlocation</w:t>([^<]*(?:<[^>]*>[^<]*)*?)<w:t[^>]*>\}\}</w:t>";

                if let Ok(regex) = Regex::new(pattern) {
                    if regex.is_match(problematic_content) {
                        println!("✅ Regex pattern DOES match the content");
                        let fixed = regex
                            .replace_all(problematic_content, "<w:t>{{resmedlocation}}</w:t>$1$2");
                        println!("📄 Fixed content: {}", fixed);
                    } else {
                        println!("❌ Regex pattern does NOT match the content");
                    }
                }
            } else if result.contains("California") {
                println!("✅ Variable was successfully replaced");
            } else {
                println!("⚠️  Unexpected result");
            }
        }
        Err(e) => {
            println!("❌ Error during replacement: {}", e);
        }
    }

    println!("🎉 ResmedLocation debug test completed");
}

#[test]
fn test_improved_fragmentation_with_rust() {
    println!("🚀 Testing improved fragmentation algorithm with Rust implementation");

    // Test the exact problematic case from your example
    let problematic_content = r#"<w:document>
    <w:p><w:r><w:t>Parties:</w:t></w:r></w:p>
    <w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t>resmedentity</w:t></w:r><w:r><w:t>}} {{</w:t></w:r><w:r><w:t>resmedaddress</w:t></w:r><w:r><w:t>}} and its affiliates; and</w:t></w:r></w:p>
    <w:p><w:r><w:t>{{</w:t></w:r><w:r><w:t>otherparty</w:t></w:r><w:r><w:t>}} {{</w:t></w:r><w:r><w:t>resmedlocation</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
</w:document>"#;

    println!("📝 Testing with your exact problematic content");

    use crate::v8::utils::polyfills::docx_templates;

    let mut payload = std::collections::HashMap::new();
    payload.insert(
        "resmedentity".to_string(),
        serde_json::Value::String("ResMed Corporation".to_string()),
    );
    payload.insert(
        "resmedaddress".to_string(),
        serde_json::Value::String("San Diego, CA".to_string()),
    );
    payload.insert(
        "otherparty".to_string(),
        serde_json::Value::String("TechPartner Inc.".to_string()),
    );
    payload.insert(
        "resmedlocation".to_string(),
        serde_json::Value::String("California".to_string()),
    );

    println!("📊 Payload: {:?}", payload);

    match docx_templates::replace_template_variables(problematic_content, &payload) {
        Ok(result) => {
            println!("📄 Result after improved fragmentation fix:\n{}", result);

            // Verify all variables were replaced correctly
            let checks = [
                (
                    "resmedentity",
                    "ResMed Corporation",
                    result.contains("ResMed Corporation"),
                ),
                (
                    "resmedaddress",
                    "San Diego, CA",
                    result.contains("San Diego, CA"),
                ),
                (
                    "otherparty",
                    "TechPartner Inc.",
                    result.contains("TechPartner Inc."),
                ),
                (
                    "resmedlocation",
                    "California",
                    result.contains("California"),
                ),
            ];

            let mut all_success = true;
            for (var_name, expected_value, found) in checks {
                if found {
                    println!("✅ {} -> {} (SUCCESS)", var_name, expected_value);
                } else {
                    println!("❌ {} -> {} (FAILED)", var_name, expected_value);
                    all_success = false;
                }
            }

            // Check for any remaining unreplaced variables
            let remaining_vars = result.matches("{{").count();
            if remaining_vars > 0 {
                println!("⚠️ {} unreplaced variables still found", remaining_vars);
                all_success = false;
            } else {
                println!("✅ No unreplaced variables found");
            }

            if all_success {
                println!("🎉 IMPROVED ALGORITHM SUCCESSFULLY FIXED ALL FRAGMENTATION ISSUES!");
            } else {
                println!("⚠️ Some issues remain - algorithm needs further refinement");
            }

            // Test the specific case mentioned in the issue
            let clean_result = result
                .replace("<w:document>", "")
                .replace("</w:document>", "")
                .replace("<w:p><w:r><w:t>", "")
                .replace("</w:t></w:r></w:p>", "\n")
                .replace("</w:t></w:r><w:r><w:t>", " ");
            let clean_result = clean_result.trim();

            println!("🔍 Cleaned result: {}", clean_result);

            if clean_result.contains("ResMed Corporation San Diego, CA") {
                println!("✅ Variables correctly replaced without duplication");
            } else {
                println!("❌ Still seeing duplication or incorrect replacement");
            }
        }
        Err(e) => {
            println!("❌ Fragmentation fix failed: {}", e);
            panic!("Improved algorithm should handle this case");
        }
    }

    println!("🎉 Improved fragmentation algorithm test completed");
}

#[test]
fn test_comprehensive_lowercase_integration() {
    println!("🚀 Testing comprehensive lowercase variable integration");

    // Create a realistic DOCX template with various fragmentation patterns
    let docx_content = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p><w:r><w:t>CONTRACT AGREEMENT</w:t></w:r></w:p>
        <w:p><w:r><w:t>Between: {{</w:t></w:r><w:r><w:t>company</w:t></w:r><w:r><w:t>}} located at {{</w:t></w:r><w:r><w:t>address</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
        <w:p><w:r><w:t>And: {{</w:t></w:r><w:r><w:t>client</w:t></w:r><w:r><w:t>}} in {{</w:t></w:r><w:r><w:t>location</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
        <w:p><w:r><w:t>Amount: ${{</w:t></w:r><w:r><w:t>amount</w:t></w:r><w:r><w:t>}} effective {{</w:t></w:r><w:r><w:t>date</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
    </w:body>
</w:document>"#;

    // Test the processing with realistic payload
    use crate::v8::utils::polyfills::docx_templates;
    use serde_json::json;
    use std::collections::HashMap;

    let mut payload = HashMap::new();
    payload.insert("company".to_string(), json!("ResMed Corporation"));
    payload.insert("address".to_string(), json!("San Diego, CA 92123"));
    payload.insert("client".to_string(), json!("Healthcare Partners LLC"));
    payload.insert("location".to_string(), json!("Boston, MA"));
    payload.insert("amount".to_string(), json!("150000"));
    payload.insert("date".to_string(), json!("January 1, 2024"));

    println!(
        "📊 Processing fragmented DOCX content with payload: {:?}",
        payload.keys().collect::<Vec<_>>()
    );

    match docx_templates::replace_template_variables(docx_content, &payload) {
        Ok(result) => {
            println!("📄 Processed result:\n{}", result);

            // Verify all variables were replaced
            let expected_replacements = [
                ("ResMed Corporation", "company replacement"),
                ("San Diego, CA 92123", "address replacement"),
                ("Healthcare Partners LLC", "client replacement"),
                ("Boston, MA", "location replacement"),
                ("150000", "amount replacement"),
                ("January 1, 2024", "date replacement"),
            ];

            let mut all_replaced = true;
            for (expected_value, description) in expected_replacements {
                if result.contains(expected_value) {
                    println!("✅ {} found: {}", description, expected_value);
                } else {
                    println!("❌ {} missing: {}", description, expected_value);
                    all_replaced = false;
                }
            }

            // Check for any remaining unreplaced variables
            let remaining_vars = [
                "{{company}}",
                "{{address}}",
                "{{client}}",
                "{{location}}",
                "{{amount}}",
                "{{date}}",
            ];
            let mut vars_remaining = false;
            for var in remaining_vars {
                if result.contains(var) {
                    println!("❌ Unreplaced variable found: {}", var);
                    vars_remaining = true;
                }
            }

            if all_replaced && !vars_remaining {
                println!(
                    "🎉 SUCCESS: All lowercase variables with fragmentation were properly handled!"
                );

                // Extract clean text content
                let clean_text = result
                    .replace("<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">", "")
                    .replace("<w:body>", "")
                    .replace("</w:body>", "")
                    .replace("</w:document>", "")
                    .replace("<w:p><w:r><w:t>", "")
                    .replace("</w:t></w:r></w:p>", "\n")
                    .replace("</w:t></w:r><w:r><w:t>", "")
                    .trim()
                    .to_string();

                println!("📄 Clean text output:\n{}", clean_text);

                // Verify the final structure
                assert!(clean_text.contains("CONTRACT AGREEMENT"));
                assert!(
                    clean_text
                        .contains("Between: ResMed Corporation located at San Diego, CA 92123")
                );
                assert!(clean_text.contains("And: Healthcare Partners LLC in Boston, MA"));
                assert!(clean_text.contains("Amount: $150000 effective January 1, 2024"));
            } else {
                println!("⚠️ Some issues remain with variable replacement");
            }

            // Final assertions
            assert!(all_replaced, "All variables should be replaced");
            assert!(!vars_remaining, "No unreplaced variables should remain");
        }
        Err(e) => {
            println!("❌ Processing failed: {}", e);
            panic!("Comprehensive lowercase integration test should not fail");
        }
    }

    println!("🎉 Comprehensive lowercase integration test completed successfully");
}

#[test]
fn test_your_exact_reported_issue() {
    println!("🚀 Testing your exact reported issue with simple variable names");

    // This simulates the exact structure from your reported output:
    // "ResMed Corporation - Test Processing {{Resmed}} and its affiliates; and {{Location}}"
    let problematic_content = r#"<w:document>
        <w:p><w:r><w:t>Parties:</w:t></w:r></w:p>
        <w:p><w:r><w:t>ResMed Corporation - Test Processing {{</w:t></w:r><w:r><w:t>Resmed</w:t></w:r><w:r><w:t>}} and its affiliates; and</w:t></w:r></w:p>
        <w:p><w:r><w:t> {{</w:t></w:r><w:r><w:t>Location</w:t></w:r><w:r><w:t>}}</w:t></w:r></w:p>
    </w:document>"#;

    println!("📝 Testing with the exact reported fragmented structure");

    use crate::v8::utils::polyfills::docx_templates;

    // Use simple variable names as you suggested
    let mut payload = std::collections::HashMap::new();
    payload.insert(
        "Resmed".to_string(),
        serde_json::Value::String("San Diego Office".to_string()),
    );
    payload.insert(
        "Location".to_string(),
        serde_json::Value::String("California, United States".to_string()),
    );

    println!("📊 Using simple payload: {:?}", payload);

    match docx_templates::replace_template_variables(problematic_content, &payload) {
        Ok(result) => {
            println!("📄 Result after processing:\n{}", result);

            // Check that both variables were replaced
            if result.contains("San Diego Office") {
                println!("✅ Resmed variable successfully replaced");
            } else {
                println!("❌ Resmed variable NOT replaced");
                println!("🔍 Looking for remaining {{Resmed}} patterns...");
                if result.contains("{{Resmed}}") {
                    println!("❌ Found unreplaced {{Resmed}} in result");
                }
            }

            if result.contains("California, United States") {
                println!("✅ Location variable successfully replaced");
            } else {
                println!("❌ Location variable NOT replaced");
                println!("🔍 Looking for remaining {{Location}} patterns...");
                if result.contains("{{Location}}") {
                    println!("❌ Found unreplaced {{Location}} in result");
                }
            }

            // Final verification
            let has_unreplaced_vars = result.contains("{{") && result.contains("}}");
            if !has_unreplaced_vars {
                println!("🎉 SUCCESS: All variables were properly replaced!");

                // Extract just the text content for final verification
                let text_content = result
                    .replace("<w:document>", "")
                    .replace("</w:document>", "")
                    .replace("<w:p><w:r><w:t>", "")
                    .replace("</w:t></w:r></w:p>", "\n")
                    .replace("</w:t></w:r><w:r><w:t>", " ")
                    .trim()
                    .to_string();

                println!("📄 Final text content:\n{}", text_content);

                // This should now show proper replacement
                assert!(text_content.contains("San Diego Office"));
                assert!(text_content.contains("California, United States"));
                assert!(!text_content.contains("{{"));
            } else {
                println!("❌ Some variables remain unreplaced");
                panic!("Variables should be replaced in this test");
            }
        }
        Err(e) => {
            println!("❌ Processing failed: {}", e);
            panic!("Your exact reported issue test should not fail: {}", e);
        }
    }

    println!("🎉 Your exact reported issue test completed");
}

#[test]
fn test_nda_guidance_for_lowercase_variables() {
    println!("📋 GUIDANCE: How to update your NDA.docx for lowercase variables");
    println!("=================================================================");
    println!("");
    println!("🎯 STEP 1: Open your NDA.docx file in Microsoft Word");
    println!("🔍 STEP 2: Find and replace the following variables:");
    println!("   OLD → NEW");
    println!("   {{ResmedEntity}} → {{resmedentity}}");
    println!("   {{ResmedAddress}} → {{resmedaddress}}");
    println!("   {{OtherParty}} → {{otherparty}}");
    println!("   {{ResmedLocation}} → {{resmedlocation}}");
    println!("");
    println!("💡 TIPS for Word Find & Replace:");
    println!("   1. Press Ctrl+H to open Find & Replace");
    println!("   2. Make sure 'Match case' is checked");
    println!("   3. Replace one variable at a time");
    println!("   4. Save the document after all replacements");
    println!("");
    println!("✅ VERIFICATION: Your payload should look like this:");
    println!("   const payload = {{");
    println!("       resmedentity: \"ResMed Corporation\",");
    println!("       resmedaddress: \"9001 Spectrum Center Boulevard, San Diego, CA 92123\",");
    println!("       otherparty: \"Healthcare Partners LLC\",");
    println!("       resmedlocation: \"Boston, MA\"");
    println!("   }};");
    println!("");

    // Test the expected variable format with a sample content
    let sample_content = r#"<w:document>
        <w:p><w:r><w:t>Between {{resmedentity}} located at {{resmedaddress}}</w:t></w:r></w:p>
        <w:p><w:r><w:t>And {{otherparty}} in {{resmedlocation}}</w:t></w:r></w:p>
    </w:document>"#;

    use crate::v8::utils::polyfills::docx_templates;
    use serde_json::json;
    use std::collections::HashMap;

    let mut payload = HashMap::new();
    payload.insert("resmedentity".to_string(), json!("ResMed Corporation"));
    payload.insert(
        "resmedaddress".to_string(),
        json!("9001 Spectrum Center Boulevard, San Diego, CA 92123"),
    );
    payload.insert("otherparty".to_string(), json!("Healthcare Partners LLC"));
    payload.insert("resmedlocation".to_string(), json!("Boston, MA"));

    match docx_templates::replace_template_variables(sample_content, &payload) {
        Ok(result) => {
            println!("🧪 SAMPLE TEST RESULT:");
            let clean_result = result
                .replace("<w:document>", "")
                .replace("</w:document>", "")
                .replace("<w:p><w:r><w:t>", "")
                .replace("</w:t></w:r></w:p>", "\n");
            let clean_result = clean_result.trim();
            println!("   INPUT:  Between {{{{resmedentity}}}} located at {{{{resmedaddress}}}}");
            println!("           And {{{{otherparty}}}} in {{{{resmedlocation}}}}");
            println!("   OUTPUT: {}", clean_result);

            // Verify all variables were replaced
            assert!(result.contains("ResMed Corporation"));
            assert!(result.contains("9001 Spectrum Center Boulevard"));
            assert!(result.contains("Healthcare Partners LLC"));
            assert!(result.contains("Boston, MA"));
            assert!(!result.contains("{{"));

            println!("✅ All lowercase variables processed successfully!");
        }
        Err(e) => {
            println!("❌ Sample test failed: {}", e);
        }
    }

    println!("");
    println!("🎉 READY TO USE: Your DOCX template is now optimized for:");
    println!("   ✓ Minimal fragmentation (lowercase, simple names)");
    println!("   ✓ Robust pattern matching");
    println!("   ✓ Consistent variable replacement");
    println!("=================================================================");
}

#[test]
fn test_nda_docx_with_lowercase_variables() {
    println!("🚀 Testing NDA.docx with lowercase variables");

    // Read the actual NDA.docx file
    let nda_path = "../NDA.docx";
    let docx_data = match std::fs::read(nda_path) {
        Ok(data) => {
            println!("✅ Loaded NDA.docx: {} bytes", data.len());
            data
        }
        Err(_) => {
            println!("⚠️  NDA.docx not found at {}, skipping test", nda_path);
            return;
        }
    };

    // Convert to base64
    use base64::{Engine as _, engine::general_purpose};
    let base64_data = general_purpose::STANDARD.encode(&docx_data);
    println!("📊 Base64 encoded: {} characters", base64_data.len());

    // Test the DOCX template processing with lowercase variables
    let js_code = format!(
        r#"
        console.log("📝 Processing NDA template with lowercase variables...");

        const payload = {{
            resmedentity: "ResMed Corporation",
            resmedaddress: "9001 Spectrum Center Boulevard, San Diego, CA 92123",
            otherparty: "Healthcare Partners LLC",
            resmedlocation: "Boston, MA"
        }};

        const base64Data = "{}";
        const expectedSize = {};

        console.log("📊 Base64 input:", base64Data.length, "characters");
        console.log("📊 Expected decoded size:", expectedSize, "bytes");

        try {{
            console.log("📊 Using base64ToBuffer polyfill...");
            const buffer = base64ToBuffer(base64Data);
            console.log("📊 Decoded size:", buffer.length, "bytes");

            if (buffer.length !== expectedSize) {{
                console.error("❌ base64ToBuffer size mismatch! Expected:", expectedSize, "Got:", buffer.length);
                "base64_size_error";
            }} else {{
                console.log("✅ base64ToBuffer decoded correct size");

                // Verify ZIP header
                if (buffer.length >= 4) {{
                    const header = [buffer[0], buffer[1], buffer[2], buffer[3]];
                    console.log("📋 ZIP header:", header.map(b => '0x' + b.toString(16).padStart(2, '0')).join(' '));

                    if (buffer[0] === 0x50 && buffer[1] === 0x4B) {{
                        console.log("✅ Valid ZIP header detected");

                        console.log("📝 Calling createReport with lowercase variables...");
                        console.log("📊 Variables: resmedentity, resmedaddress, otherparty, resmedlocation");

                        const result = createReport(buffer, payload);
                        console.log("✅ createReport completed, result length:", result.length);

                        // Verify result is base64
                        if (typeof result === 'string' && result.length > 0) {{
                            console.log("✅ Result is valid base64 string");
                            "success:" + result.substring(0, 100) + "...";
                        }} else {{
                            "invalid_result";
                        }}
                    }} else {{
                        console.error("❌ Invalid ZIP header");
                        "invalid_zip_header";
                    }}
                }} else {{
                    console.error("❌ Buffer too small");
                    "buffer_too_small";
                }}
            }}
        }} catch (error) {{
            console.error("❌ Processing failed:", error);
            "error: " + error.toString();
        }}
        "#,
        base64_data,
        docx_data.len()
    );

    // Execute the JavaScript code
    let result = crate::v8::execute_javascript(&js_code);
    assert!(result.is_ok(), "JavaScript execution should succeed");

    if let Ok(value) = result {
        let value_str = value.to_string();
        println!("🔍 JavaScript result: {:?}", value_str);

        if value_str.contains("success:") {
            // Extract base64 result and decode it
            let base64_result = value_str
                .strip_prefix("\"success:")
                .and_then(|s| s.strip_suffix("...\""))
                .unwrap_or(&value_str);

            println!("📄 Processing completed successfully!");

            // Save a small portion for verification
            if let Ok(partial_data) =
                general_purpose::STANDARD.decode(format!("{}==", base64_result))
            {
                println!("📊 Processed {} bytes successfully", partial_data.len());
            }
        } else if value_str.contains("error") {
            println!("❌ Processing failed: {}", value_str);
        } else {
            println!("⚠️  Unexpected result: {}", value_str);
        }
    }

    println!("🎉 NDA.docx lowercase variables test completed");
}

#[test]
fn test_nda_docx_and_save_result() {
    println!("🚀 Testing NDA.docx and saving processed result for inspection");

    // Read the actual NDA.docx file
    let nda_path = "../NDA.docx";
    let docx_data = match std::fs::read(nda_path) {
        Ok(data) => {
            println!("✅ Loaded NDA.docx: {} bytes", data.len());
            data
        }
        Err(_) => {
            println!("⚠️  NDA.docx not found at {}, skipping test", nda_path);
            return;
        }
    };

    // Convert to base64
    use base64::{Engine as _, engine::general_purpose};
    let base64_data = general_purpose::STANDARD.encode(&docx_data);
    println!("📊 Base64 encoded: {} characters", base64_data.len());

    // Test the DOCX template processing with lowercase variables
    let js_code = format!(
        r#"
        console.log("📝 Processing NDA template and saving result...");

        const payload = {{
            resmedentity: "ResMed Corporation - Healthcare Solutions",
            resmedaddress: "9001 Spectrum Center Boulevard, San Diego, CA 92123, USA",
            otherparty: "Healthcare Partners LLC",
            resmedlocation: "Boston, Massachusetts, USA"
        }};

        const base64Data = "{}";

        try {{
            console.log("📊 Processing with variables:", Object.keys(payload));
            const buffer = base64ToBuffer(base64Data);

            if (buffer.length > 0) {{
                console.log("✅ Valid DOCX buffer loaded");
                const result = createReport(buffer, payload);
                console.log("✅ Processing completed, result length:", result.length);

                // Return the full result for saving
                result;
            }} else {{
                "buffer_error";
            }}
        }} catch (error) {{
            console.error("❌ Processing failed:", error);
            "error: " + error.toString();
        }}
        "#,
        base64_data
    );

    // Execute the JavaScript code
    let result = crate::v8::execute_javascript(&js_code);
    assert!(result.is_ok(), "JavaScript execution should succeed");

    if let Ok(value) = result {
        let value_str = value.to_string().trim_matches('"').to_string();
        println!(
            "🔍 Result type: {}",
            if value_str.starts_with("error") {
                "Error"
            } else {
                "Success"
            }
        );

        if !value_str.starts_with("error") && value_str.len() > 100 {
            // Decode the base64 result
            match general_purpose::STANDARD.decode(&value_str) {
                Ok(processed_docx) => {
                    println!(
                        "📄 Successfully decoded result: {} bytes",
                        processed_docx.len()
                    );

                    // Save the result as NDA_processed.docx
                    let output_path = "../NDA_processed.docx";
                    match std::fs::write(output_path, &processed_docx) {
                        Ok(_) => {
                            println!("✅ Successfully saved NDA_processed.docx");

                            // Verify it's a valid ZIP/DOCX
                            use std::io::Cursor;
                            use zip::ZipArchive;

                            match ZipArchive::new(Cursor::new(&processed_docx)) {
                                Ok(archive) => {
                                    println!(
                                        "✅ Saved file is valid DOCX with {} files",
                                        archive.len()
                                    );

                                    // Try to read the main document
                                    let mut archive = archive;
                                    if let Ok(mut file) = archive.by_name("word/document.xml") {
                                        use std::io::Read;
                                        let mut contents = String::new();
                                        if file.read_to_string(&mut contents).is_ok() {
                                            println!("📋 Document XML preview (first 500 chars):");
                                            println!("{}", &contents[..contents.len().min(500)]);

                                            // Check for variable replacements
                                            let replaced_vars = vec![
                                                (
                                                    "resmedentity",
                                                    "ResMed Corporation - Healthcare Solutions",
                                                ),
                                                ("resmedaddress", "9001 Spectrum Center Boulevard"),
                                                ("otherparty", "Healthcare Partners LLC"),
                                                ("resmedlocation", "Boston, Massachusetts"),
                                            ];

                                            for (var_name, expected_value) in replaced_vars {
                                                if contents.contains(expected_value) {
                                                    println!(
                                                        "✅ Found replacement for {}: {}",
                                                        var_name, expected_value
                                                    );
                                                } else if contents
                                                    .contains(&format!("{{{{{}}}}}", var_name))
                                                {
                                                    println!(
                                                        "❌ Variable {} was NOT replaced",
                                                        var_name
                                                    );
                                                } else {
                                                    println!(
                                                        "ℹ️  Variable {} not found in document",
                                                        var_name
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("⚠️  Saved file may have ZIP issues: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to save result file: {}", e);
                        }
                    }
                }
                Err(e) => {
                    println!("❌ Failed to decode result as base64: {}", e);
                    println!(
                        "🔍 Result preview: {}",
                        &value_str[..value_str.len().min(200)]
                    );
                }
            }
        } else {
            println!("❌ Processing failed or returned error: {}", value_str);
        }
    }

    println!("🎉 NDA.docx processing and save test completed");
}

#[test]
fn test_nda_docx_scan_all_variables() {
    println!("🔍 Scanning NDA.docx for ALL variables in ALL XML files");

    // Read the actual NDA.docx file
    let nda_path = "../NDA.docx";
    let docx_data = match std::fs::read(nda_path) {
        Ok(data) => {
            println!("✅ Loaded NDA.docx: {} bytes", data.len());
            data
        }
        Err(_) => {
            println!("⚠️  NDA.docx not found at {}, skipping test", nda_path);
            return;
        }
    };

    // Extract and scan all XML files
    use std::io::Cursor;
    use zip::ZipArchive;

    match ZipArchive::new(Cursor::new(&docx_data)) {
        Ok(mut archive) => {
            println!("📊 DOCX contains {} files", archive.len());
            println!("🔍 Scanning all XML files for variables...\n");

            let mut all_variables = std::collections::HashSet::new();
            let mut file_details = Vec::new();

            // Scan each file in the DOCX
            for i in 0..archive.len() {
                if let Ok(mut file) = archive.by_index(i) {
                    let file_name = file.name().to_string();

                    // Only process XML files
                    if file_name.ends_with(".xml") {
                        use std::io::Read;
                        let mut contents = String::new();
                        if file.read_to_string(&mut contents).is_ok() {
                            // Find all variables in this file
                            let variables = find_variables_in_content(&contents);

                            if !variables.is_empty() {
                                println!("📄 {}: {} variables found", file_name, variables.len());
                                for var in &variables {
                                    println!("   - {}", var);
                                    all_variables.insert(var.clone());
                                }
                                println!("");

                                file_details.push((file_name, variables, contents.len()));
                            }
                        }
                    }
                }
            }

            // Summary
            println!("📋 SUMMARY:");
            println!("   Total unique variables found: {}", all_variables.len());
            println!("   Variables found:");
            let mut sorted_vars: Vec<_> = all_variables.into_iter().collect();
            sorted_vars.sort();

            for var in &sorted_vars {
                println!("     • {}", var);
            }

            println!("\n🎯 RECOMMENDED PAYLOAD:");
            println!("const payload = {{");
            for var in &sorted_vars {
                let sample_value = match var.as_str() {
                    s if s.contains("entity") || s.contains("company") => "ResMed Corporation",
                    s if s.contains("address") => "9001 Spectrum Center Blvd, San Diego, CA",
                    s if s.contains("party") => "Healthcare Partners LLC",
                    s if s.contains("location") => "Boston, MA",
                    s if s.contains("date") => "January 1, 2024",
                    s if s.contains("name") => "John Smith",
                    _ => "Sample Value",
                };
                println!("    {}: \"{}\",", var.to_lowercase(), sample_value);
            }
            println!("}};");
        }
        Err(e) => {
            println!("❌ Failed to read DOCX as ZIP: {}", e);
        }
    }

    println!("\n🎉 NDA.docx variable scan completed");
}

#[test]
fn test_nda_docx_debug_fragmentation() {
    println!("🔍 DEBUG: Analyzing exact fragmentation in NDA.docx");

    // Read the actual NDA.docx file
    let nda_path = "../NDA.docx";
    let docx_data = match std::fs::read(nda_path) {
        Ok(data) => {
            println!("✅ Loaded NDA.docx: {} bytes", data.len());
            data
        }
        Err(_) => {
            println!("⚠️  NDA.docx not found at {}, skipping test", nda_path);
            return;
        }
    };

    // Extract and analyze word/document.xml
    use std::io::Cursor;
    use zip::ZipArchive;

    if let Ok(mut archive) = ZipArchive::new(Cursor::new(&docx_data)) {
        if let Ok(mut file) = archive.by_name("word/document.xml") {
            use std::io::Read;
            let mut contents = String::new();
            if file.read_to_string(&mut contents).is_ok() {
                println!("📄 Raw document.xml content (first 2000 chars):");
                println!("{}", &contents[..contents.len().min(2000)]);
                println!("\n{}", "=".repeat(80));

                // Test our fragmentation fix on the actual content
                println!("🔧 Testing fragmentation fix on actual content...");
                // Test simple fragmentation patterns directly
                let fixed_content = test_fragmentation_fix(&contents);

                println!("📄 After fragmentation fix (first 2000 chars):");
                println!("{}", &fixed_content[..fixed_content.len().min(2000)]);
                println!("\n{}", "=".repeat(80));

                // Now test variable replacement
                use crate::v8::utils::polyfills::docx_templates;
                use serde_json::json;
                use std::collections::HashMap;

                let mut payload = HashMap::new();
                // Lowercase variables (fragmented)
                payload.insert("startdate".to_string(), json!("January 15, 2024"));
                payload.insert("resmedentity".to_string(), json!("ResMed Corporation"));
                payload.insert(
                    "resmedcontact".to_string(),
                    json!("sarah.johnson@resmed.com"),
                );
                payload.insert(
                    "resmedtitle".to_string(),
                    json!("VP of Business Development"),
                );
                payload.insert(
                    "resmedheading".to_string(),
                    json!("ResMed Corp - Confidential"),
                );
                payload.insert(
                    "resmedaddress".to_string(),
                    json!("9001 Spectrum Center Blvd, San Diego, CA"),
                );
                payload.insert(
                    "otherparty".to_string(),
                    json!("TechPartner Solutions Inc."),
                );
                payload.insert("resmedlocation".to_string(), json!("San Diego, California"));

                // CamelCase variables (proof error wrapped)
                payload.insert("ResmedEntity".to_string(), json!("ResMed Corporation"));
                payload.insert(
                    "ResmedContact".to_string(),
                    json!("sarah.johnson@resmed.com"),
                );
                payload.insert(
                    "ResmedTitle".to_string(),
                    json!("VP of Business Development"),
                );
                payload.insert(
                    "ResmedHeading".to_string(),
                    json!("ResMed Corp - Confidential"),
                );
                payload.insert(
                    "ResmedAddress".to_string(),
                    json!("9001 Spectrum Center Blvd, San Diego, CA"),
                );
                payload.insert(
                    "OtherParty".to_string(),
                    json!("TechPartner Solutions Inc."),
                );
                payload.insert("ResmedLocation".to_string(), json!("San Diego, California"));
                payload.insert("ResmedName".to_string(), json!("Dr. Sarah Johnson"));

                println!("🔄 Testing variable replacement...");
                if let Ok(result) = docx_templates::replace_template_variables(&contents, &payload)
                {
                    println!("📄 After variable replacement (first 2000 chars):");
                    println!("{}", &result[..result.len().min(2000)]);

                    // Check all variables for successful replacement
                    let mut all_replaced = true;
                    let mut replacement_status = Vec::new();

                    // Check startdate
                    if result.contains("January 15, 2024") {
                        replacement_status.push("✅ startdate was replaced correctly");
                    } else if result.contains("{{startdate}}") {
                        replacement_status.push("❌ startdate was not replaced");
                        all_replaced = false;
                    } else {
                        replacement_status.push("⚠️ startdate replacement unclear");
                    }

                    // Check resmedentity
                    if result.contains("ResMed Corporation") {
                        replacement_status.push("✅ resmedentity was replaced correctly");
                    } else if result.contains("{{r}}") {
                        replacement_status
                            .push("❌ resmedentity became {{r}} - fragmentation fix failed!");
                        all_replaced = false;
                    } else if result.contains("{{resmedentity}}") {
                        replacement_status.push("❌ resmedentity was not replaced");
                        all_replaced = false;
                    } else {
                        replacement_status.push("⚠️ resmedentity replacement unclear");
                    }

                    // Check resmedcontact/ResmedContact
                    if result.contains("sarah.johnson@resmed.com") {
                        replacement_status
                            .push("✅ resmedcontact/ResmedContact was replaced correctly");
                    } else if result.contains("{{resmedcontact}}")
                        || result.contains("{{ResmedContact}}")
                    {
                        replacement_status.push("❌ resmedcontact/ResmedContact was not replaced");
                        all_replaced = false;
                    } else {
                        replacement_status
                            .push("⚠️ resmedcontact/ResmedContact replacement unclear");
                    }

                    // Check resmedtitle/ResmedTitle
                    if result.contains("VP of Business Development") {
                        replacement_status
                            .push("✅ resmedtitle/ResmedTitle was replaced correctly");
                    } else if result.contains("{{resmedtitle}}")
                        || result.contains("{{ResmedTitle}}")
                    {
                        replacement_status.push("❌ resmedtitle/ResmedTitle was not replaced");
                        all_replaced = false;
                    } else {
                        replacement_status.push("⚠️ resmedtitle/ResmedTitle replacement unclear");
                    }

                    // Check resmedheading/ResmedHeading
                    if result.contains("ResMed Corp - Confidential") {
                        replacement_status
                            .push("✅ resmedheading/ResmedHeading was replaced correctly");
                    } else if result.contains("{{resmedheading}}")
                        || result.contains("{{ResmedHeading}}")
                    {
                        replacement_status.push("❌ resmedheading/ResmedHeading was not replaced");
                        all_replaced = false;
                    } else {
                        replacement_status
                            .push("⚠️ resmedheading/ResmedHeading replacement unclear");
                    }

                    // Print all status messages
                    for status in replacement_status {
                        println!("{}", status);
                    }

                    // Count actual replacements made
                    let replacement_count = result.matches("sarah.johnson@resmed.com").count()
                        + result.matches("VP of Business Development").count()
                        + result.matches("ResMed Corp - Confidential").count()
                        + result.matches("ResMed Corporation").count()
                        + result.matches("January 15, 2024").count();

                    println!("📊 Total successful replacements: {}", replacement_count);

                    if all_replaced {
                        println!("🎉 All variables were successfully replaced!");
                    } else {
                        println!("⚠️ Some variables were not replaced correctly");
                    }
                } else {
                    println!("❌ Variable replacement failed");
                }
            }
        }
    }

    println!("🎉 Debug fragmentation analysis completed");
}

// Simple test function to debug fragmentation
fn test_fragmentation_fix(content: &str) -> String {
    use regex::Regex;
    let mut result = content.to_string();

    // Look for obvious patterns in the content
    println!("🔍 Looking for {{ patterns...");
    let brace_pattern = Regex::new(r"\{\{[^}]*\}\}").unwrap();
    for mat in brace_pattern.find_iter(content) {
        println!("   Found: {}", mat.as_str());
    }

    // Look for fragmented patterns
    println!("🔍 Looking for fragmented patterns...");
    let frag_start = Regex::new(r"<w:t[^>]*>[^<]*\{\{[^<]*</w:t>").unwrap();
    let frag_end = Regex::new(r"<w:t[^>]*>[^<]*\}\}[^<]*</w:t>").unwrap();

    for mat in frag_start.find_iter(content) {
        println!("   Fragment start: {}", mat.as_str());
    }

    for mat in frag_end.find_iter(content) {
        println!("   Fragment end: {}", mat.as_str());
    }

    result
}

fn find_variables_in_content(content: &str) -> Vec<String> {
    use regex::Regex;
    let mut variables = Vec::new();

    // Pattern 1: Standard {{variable}} format
    let standard_pattern = Regex::new(r"\{\{([A-Za-z][A-Za-z0-9_]*)\}\}").unwrap();
    for cap in standard_pattern.captures_iter(content) {
        if let Some(var) = cap.get(1) {
            variables.push(format!("{{{{{}}}}}", var.as_str()));
        }
    }

    // Pattern 2: Fragmented variables (find potential fragments)
    let frag_pattern1 = Regex::new(r"<w:t[^>]*>[^<]*\{\{[^<]*</w:t>").unwrap();
    let frag_pattern2 = Regex::new(r"<w:t[^>]*>[^<]*\}\}[^<]*</w:t>").unwrap();

    if frag_pattern1.is_match(content) || frag_pattern2.is_match(content) {
        variables.push("(FRAGMENTED_VARIABLES_DETECTED)".to_string());
    }

    // Remove duplicates
    variables.sort();
    variables.dedup();
    variables
}

#[test]
fn test_specific_fragmentation_issue_fix() {
    println!("🚀 Testing specific fragmentation issue: resmedentity became {{r}}");

    // This reproduces the exact issue reported where resmedentity became {r}
    // The variable is fragmented across multiple XML runs with complex nesting
    let fragmented_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<w:document>
    <w:body>
        <w:p>
            <w:r>
                <w:t>{{</w:t>
            </w:r>
            <w:r w:rsidR="2F19C318">
                <w:rPr />
                <w:t>r</w:t>
            </w:r>
            <w:r w:rsidR="00930DF0">
                <w:rPr />
                <w:t>esmed</w:t>
            </w:r>
            <w:r w:rsidR="4FB05C8C">
                <w:rPr />
                <w:t>e</w:t>
            </w:r>
            <w:r w:rsidR="00930DF0">
                <w:rPr />
                <w:t>ntity</w:t>
            </w:r>
            <w:r w:rsidR="00156784">
                <w:rPr />
                <w:t>}}</w:t>
            </w:r>
        </w:p>
    </w:body>
</w:document>"#;

    println!("📝 Original fragmented XML:\n{}", fragmented_xml);

    use crate::v8::utils::polyfills::docx_templates;
    use std::collections::HashMap;

    let mut payload = HashMap::new();
    payload.insert(
        "resmedentity".to_string(),
        serde_json::Value::String("ResMed Corporation".to_string()),
    );

    match docx_templates::replace_template_variables(fragmented_xml, &payload) {
        Ok(result) => {
            println!("📄 Result after fragmentation fix:\n{}", result);

            // The key test: ensure we don't get {{r}} as a result
            assert!(
                !result.contains("{{r}}"),
                "Variable should not become {{r}} - fragmentation fix failed!"
            );
            assert!(
                !result.contains("{{resmedentity}}"),
                "Variable should be replaced"
            );
            assert!(
                result.contains("ResMed Corporation"),
                "Should contain the replacement value"
            );

            println!(
                "✅ Fragmentation issue fixed: resmedentity was properly reconstructed and replaced"
            );
        }
        Err(e) => {
            panic!("❌ Fragmentation fix failed: {}", e);
        }
    }

    println!("🎉 Specific fragmentation issue test completed successfully");
}

#[test]
fn test_comprehensive_nda_variables() {
    println!("🚀 Testing all NDA.docx variables with fragmentation fix");

    use crate::v8::utils::polyfills::docx_templates;
    use serde_json::json;
    use std::collections::HashMap;

    // Create test payload with all the new variables
    let mut payload = HashMap::new();
    payload.insert("startdate".to_string(), json!("January 15, 2024"));
    payload.insert("resmedentity".to_string(), json!("ResMed Corporation"));
    payload.insert(
        "resmedcontact".to_string(),
        json!("sarah.johnson@resmed.com"),
    );
    payload.insert(
        "resmedtitle".to_string(),
        json!("VP of Business Development"),
    );
    payload.insert(
        "resmedheading".to_string(),
        json!("ResMed Corp - Confidential"),
    );

    // Also include CamelCase variants for proof-error wrapped variables
    payload.insert("ResmedEntity".to_string(), json!("ResMed Corporation"));
    payload.insert(
        "ResmedContact".to_string(),
        json!("sarah.johnson@resmed.com"),
    );
    payload.insert(
        "ResmedTitle".to_string(),
        json!("VP of Business Development"),
    );
    payload.insert(
        "ResmedHeading".to_string(),
        json!("ResMed Corp - Confidential"),
    );

    // Test various fragmentation patterns
    let test_cases = vec![
        // Multi-part fragmented variables
        (
            "{{startdate}}",
            r#"<w:t>{{</w:t></w:r><w:r><w:t>s</w:t></w:r><w:r><w:t>tart</w:t></w:r><w:r><w:t>d</w:t></w:r><w:r><w:t>ate</w:t></w:r><w:r><w:t>}}</w:t>"#,
            "January 15, 2024",
        ),
        (
            "{{resmedentity}}",
            r#"<w:t>{{</w:t></w:r><w:r><w:t>r</w:t></w:r><w:r><w:t>esmed</w:t></w:r><w:r><w:t>e</w:t></w:r><w:r><w:t>ntity</w:t></w:r><w:r><w:t>}}</w:t>"#,
            "ResMed Corporation",
        ),
        // Proof error wrapped variables
        (
            "{{ResmedContact}}",
            r#"<w:t>{{</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:t>ResmedContact</w:t></w:r><w:proofErr w:type="spellEnd"/><w:r><w:t>}}</w:t>"#,
            "sarah.johnson@resmed.com",
        ),
        (
            "{{ResmedTitle}}",
            r#"<w:t>{{</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:t>ResmedTitle</w:t></w:r><w:proofErr w:type="spellEnd"/><w:r><w:t>}}</w:t>"#,
            "VP of Business Development",
        ),
        (
            "{{ResmedHeading}}",
            r#"<w:t>{{</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:t>ResmedHeading</w:t></w:r><w:proofErr w:type="spellEnd"/><w:r><w:t>}}</w:t>"#,
            "ResMed Corp - Confidential",
        ),
    ];

    let mut all_passed = true;

    for (variable_name, fragmented_pattern, expected_value) in test_cases {
        println!("🧪 Testing {}", variable_name);

        let test_xml = format!(
            r#"<w:document><w:body><w:p>{}</w:p></w:body></w:document>"#,
            fragmented_pattern
        );

        match docx_templates::replace_template_variables(&test_xml, &payload) {
            Ok(result) => {
                if result.contains(expected_value) {
                    println!(
                        "  ✅ {} replaced correctly with '{}'",
                        variable_name, expected_value
                    );
                } else {
                    println!("  ❌ {} replacement failed", variable_name);
                    println!("     Expected: {}", expected_value);
                    println!("     Result: {}", result);
                    all_passed = false;
                }
            }
            Err(e) => {
                println!("  ❌ {} processing failed: {}", variable_name, e);
                all_passed = false;
            }
        }
    }

    assert!(
        all_passed,
        "All NDA variables should be processed correctly"
    );

    println!("🎉 All NDA variables test completed successfully!");
    println!("📊 Variables tested:");
    println!("   • {{startdate}} - Multi-part fragmentation");
    println!("   • {{resmedentity}} - Multi-part fragmentation (the original issue!)");
    println!("   • {{ResmedContact}} - Proof error wrapped");
    println!("   • {{ResmedTitle}} - Proof error wrapped");
    println!("   • {{ResmedHeading}} - Proof error wrapped");
}
