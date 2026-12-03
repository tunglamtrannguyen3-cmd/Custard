// Replace your old imports at the top of tests/custard_tests.rs with this:
use custard::engine::{
    send_chat_request, detect_format, extract_text_from_content, find_functions_in_code,
    EndpointFormat, Message, SavedData, DEFAULT_SYSTEM_PROMPT,
    list_saved_chats, load_chat_from_disk, load_from_disk, save_chat_to_disk, save_to_disk,
    storage_path,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::thread;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct MockRequest {
    request_line: String,
    headers: HashMap<String, String>,
    body: Value,
}

fn mock_server(status: &str, response_body: &str) -> (String, thread::JoinHandle<MockRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind mock server");
    let address = listener
        .local_addr()
        .expect("failed to get mock server address");
    let status = status.to_owned();
    let response_body = response_body.to_owned();

    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().expect("failed to accept request");
        read_request(stream, &status, &response_body)
    });

    (format!("http://{address}"), server)
}

fn read_request(stream: TcpStream, status: &str, response_body: &str) -> MockRequest {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .expect("failed to read request line");

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("failed to read headers");
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    let body = if let Some(length) = headers.get("content-length") {
        let length = length.parse::<usize>().expect("invalid Content-Length");
        let mut bytes = vec![0; length];
        reader
            .read_exact(&mut bytes)
            .expect("failed to read request body");
        serde_json::from_slice(&bytes).expect("request body was not valid JSON")
    } else {
        Value::Null
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
        response_body.len()
    );
    reader
        .get_mut()
        .write_all(response.as_bytes())
        .expect("failed to write mock response");

    MockRequest {
        request_line: request_line.trim().to_owned(),
        headers,
        body,
    }
}

fn message(role: &str, content: Value) -> Message {
    Message {
        role: role.to_owned(),
        content,
    }
}

fn send(
    url: &str,
    key: &str,
    model: &str,
    messages: &[Message],
    format: EndpointFormat,
) -> Result<String, String> {
    send_chat_request(url, key, model, messages, &format)
}

#[test]
fn saved_data_defaults_are_stable() {
    let data = SavedData::default();
    assert_eq!(data.api_url, "https://api.openai.com/v1/chat/completions");
    assert_eq!(data.model, "gpt-4o-mini");
    assert_eq!(data.endpoint_format, EndpointFormat::Auto);
    assert_eq!(data.api_key, "");
    assert_eq!(data.system_prompt, DEFAULT_SYSTEM_PROMPT);
    assert_eq!(data.messages.len(), 1);
    assert_eq!(data.messages[0].role, "system");
    assert_eq!(data.messages[0].content, json!(DEFAULT_SYSTEM_PROMPT));
}

#[test]
fn endpoint_format_indices_round_trip_and_serde() {
    let formats = [
        EndpointFormat::Auto,
        EndpointFormat::OpenAIChat,
        EndpointFormat::OpenAIResponses,
        EndpointFormat::Anthropic,
        EndpointFormat::Gemini,
        EndpointFormat::OllamaNative,
    ];

    for format in formats {
        let index = format.to_index();
        assert_eq!(EndpointFormat::from_index(index), format);
        let serialized = serde_json::to_string(&format).unwrap();
        let deserialized: EndpointFormat = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized, format);
    }
    assert_eq!(EndpointFormat::from_index(-1), EndpointFormat::Auto);
    assert_eq!(EndpointFormat::from_index(999), EndpointFormat::Auto);
}

#[test]
fn message_supports_text_and_multimodal_content_round_trips() {
    let text = message("user", json!("Hello Custard"));
    let encoded = serde_json::to_string(&text).unwrap();
    let decoded: Message = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.role, "user");
    assert_eq!(decoded.content, json!("Hello Custard"));

    let multimodal = message(
        "user",
        json!([
            {"type": "text", "text": "Describe this image"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,abc"}}
        ]),
    );
    let encoded = serde_json::to_string(&multimodal).unwrap();
    let decoded: Message = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.content[0]["text"], "Describe this image");
    assert_eq!(
        decoded.content[1]["image_url"]["url"],
        "data:image/png;base64,abc"
    );
}

#[test]
fn saved_data_round_trips_with_all_fields() {
    let original = SavedData {
        api_url: "https://example.test/v1/chat/completions".to_owned(),
        api_key: "secret".to_owned(),
        model: "custom-model".to_owned(),
        endpoint_format: EndpointFormat::OpenAIChat,
        system_prompt: "Be precise".to_owned(),
        messages: vec![
            message("system", json!("Be precise")),
            message("user", json!("Hi")),
        ],
    };

    let encoded = serde_json::to_string_pretty(&original).unwrap();
    let decoded: SavedData = serde_json::from_str(&encoded).unwrap();

    assert_eq!(decoded.api_url, original.api_url);
    assert_eq!(decoded.api_key, original.api_key);
    assert_eq!(decoded.model, original.model);
    assert_eq!(decoded.endpoint_format, original.endpoint_format);
    assert_eq!(decoded.system_prompt, original.system_prompt);
    assert_eq!(decoded.messages.len(), 2);
}

#[test]
fn saved_data_deserialization_defaults_missing_optional_fields() {
    let loaded: SavedData = serde_json::from_str(
        r#"{
        "api_url":"https://example.test/chat",
        "api_key":"",
        "model":"model",
        "messages":[]
    }"#,
    )
    .unwrap();

    assert_eq!(loaded.endpoint_format, EndpointFormat::Auto);
    assert_eq!(loaded.system_prompt, DEFAULT_SYSTEM_PROMPT);
}

#[test]
fn storage_path_resolves_under_custard_directory() {
    let path = storage_path().expect("storage path should resolve");
    assert!(path.ends_with("custard/data.json"));
    assert_eq!(path.file_name().unwrap(), "data.json");
}

#[test]
fn disk_storage_saves_loads_and_lists_saved_chats() {
    let _guard = ENV_LOCK.lock().unwrap();
    let temp = std::env::temp_dir().join(format!("custard-tests-{}", std::process::id()));
    let old_xdg = std::env::var_os("XDG_CONFIG_HOME");
    std::env::set_var("XDG_CONFIG_HOME", &temp);

    let data = SavedData {
        model: "isolated-model".to_owned(),
        ..SavedData::default()
    };
    save_to_disk(&data);
    assert_eq!(load_from_disk().model, "isolated-model");

    let chats = vec![message("user", json!("saved message"))];
    save_chat_to_disk("integration.json", &chats);
    assert_eq!(load_chat_from_disk("integration.json").unwrap().len(), 1);
    assert!(list_saved_chats()
        .iter()
        .any(|name| name == "integration.json"));

    if let Some(old) = old_xdg {
        std::env::set_var("XDG_CONFIG_HOME", old);
    } else {
        std::env::remove_var("XDG_CONFIG_HOME");
    }
    let _ = std::fs::remove_dir_all(temp);
}

#[test]
fn openai_chat_posts_combined_system_and_bearer_auth() {
    let (url, server) = mock_server("200 OK", r#"{"choices":[{"message":{"content":"Pong"}}]}"#);
    let messages = vec![
        message("system", json!("First instruction")),
        message("system", json!("⚠️ warning should be ignored")),
        message("user", json!("Ping")),
    ];

    let reply = send(
        &format!("{url}/chat/completions"),
        " test-key ",
        " test-model ",
        &messages,
        EndpointFormat::OpenAIChat,
    )
    .unwrap();
    assert_eq!(reply, "Pong");

    let request = server.join().unwrap();
    assert_eq!(request.request_line, "POST /chat/completions HTTP/1.1");
    assert_eq!(request.headers["authorization"], "Bearer test-key");
    assert_eq!(request.body["model"], "test-model");
    assert_eq!(request.body["messages"][0]["role"], "system");
    assert_eq!(request.body["messages"][0]["content"], "First instruction");
    assert_eq!(request.body["messages"][1]["role"], "user");
}

#[test]
fn openai_responses_formats_input_and_instructions() {
    let (url, server) = mock_server("200 OK", r#"{"output_text":"Response API reply"}"#);
    let messages = vec![
        message("system", json!("Follow directions")),
        message("user", json!("Hello")),
    ];

    let reply = send(
        &format!("{url}/v1/responses"),
        "",
        "gpt-test",
        &messages,
        EndpointFormat::OpenAIResponses,
    )
    .unwrap();
    assert_eq!(reply, "Response API reply");

    let request = server.join().unwrap();
    assert_eq!(request.body["instructions"], "Follow directions");
    assert_eq!(request.body["input"][0]["role"], "user");
    assert_eq!(request.body["input"][0]["content"], "Hello");
}

#[test]
fn anthropic_formats_messages_headers_and_multimodal_image() {
    let (url, server) = mock_server(
        "200 OK",
        r#"{"content":[{"text":"Hello"},{"text":" from Claude"}]}"#,
    );
    let messages = vec![
        message("system", json!("Be helpful")),
        message(
            "user",
            json!([
                {"type":"text","text":"Look"},
                {"type":"image_url","image_url":{"url":"data:image/png;base64,AAAA"}}
            ]),
        ),
    ];

    let reply = send(
        &format!("{url}/v1/messages"),
        "anthropic-key",
        "claude-test",
        &messages,
        EndpointFormat::Anthropic,
    )
    .unwrap();
    assert_eq!(reply, "Hello\n from Claude");

    let request = server.join().unwrap();
    assert_eq!(request.headers["x-api-key"], "anthropic-key");
    assert_eq!(request.headers["anthropic-version"], "2023-06-01");
    assert_eq!(request.body["system"], "Be helpful");
    assert_eq!(request.body["max_tokens"], 4096);
    assert_eq!(
        request.body["messages"][0]["content"][1]["source"]["media_type"],
        "image/png"
    );
    assert_eq!(
        request.body["messages"][0]["content"][1]["source"]["data"],
        "AAAA"
    );
}

#[test]
fn gemini_expands_model_url_and_formats_system_and_messages() {
    let (url, server) = mock_server(
        "200 OK",
        r#"{"candidates":[{"content":{"parts":[{"text":"Gemini"},{"text":" reply"}]}}]}"#,
    );
    let messages = vec![
        message("system", json!("System note")),
        message("assistant", json!("Prior answer")),
        message("user", json!("Question")),
    ];

    let reply = send(
        &url,
        "gemini-key",
        "gemini-test",
        &messages,
        EndpointFormat::Gemini,
    )
    .unwrap();
    assert_eq!(reply, "Gemini\n reply");

    let request = server.join().unwrap();
    assert_eq!(
        request.request_line,
        "POST /v1beta/models/gemini-test:generateContent HTTP/1.1"
    );
    assert_eq!(request.headers["x-goog-api-key"], "gemini-key");
    assert_eq!(
        request.body["systemInstruction"]["parts"][0]["text"],
        "System note"
    );
    assert_eq!(request.body["contents"][0]["role"], "model");
    assert_eq!(request.body["contents"][1]["role"], "user");
}

#[test]
fn ollama_chat_formats_native_payload_and_reply() {
    let (url, server) = mock_server("200 OK", r#"{"message":{"content":"Ollama chat reply"}}"#);
    let messages = vec![
        message("system", json!("Be concise")),
        message("user", json!("Hello")),
    ];

    let reply = send(
        &format!("{url}/api/chat"),
        "",
        "llama3",
        &messages,
        EndpointFormat::OllamaNative,
    )
    .unwrap();
    assert_eq!(reply, "Ollama chat reply");

    let request = server.join().unwrap();
    assert_eq!(request.request_line, "POST /api/chat HTTP/1.1");
    assert_eq!(request.body["stream"], false);
    assert_eq!(request.body["messages"][0]["role"], "system");
    assert_eq!(request.body["messages"][1]["content"], "Hello");
}

#[test]
fn ollama_generate_formats_prompt_and_system() {
    let (url, server) = mock_server("200 OK", r#"{"response":"Ollama generate reply"}"#);
    let messages = vec![
        message("system", json!("Use one word")),
        message("user", json!("Ping")),
    ];

    let reply = send(
        &format!("{url}/api/generate"),
        "",
        "llama3",
        &messages,
        EndpointFormat::OllamaNative,
    )
    .unwrap();
    assert_eq!(reply, "Ollama generate reply");

    let request = server.join().unwrap();
    assert_eq!(request.body["system"], "Use one word");
    assert_eq!(request.body["prompt"], "user: Ping");
    assert_eq!(request.body["stream"], false);
}

#[test]
fn auto_detection_uses_url_for_supported_apis() {
    let cases = [
        ("/v1/messages", r#"{"content":[{"text":"ok"}]}"#),
        (
            "/v1beta/models/a:generateContent",
            r#"{"candidates":[{"content":{"parts":[{"text":"ok"}]}}]}"#,
        ),
        ("/v1/responses", r#"{"output_text":"ok"}"#),
        ("/api/chat", r#"{"message":{"content":"ok"}}"#),
        (
            "/v1/chat/completions",
            r#"{"choices":[{"message":{"content":"ok"}}]}"#,
        ),
    ];

    for (path, response) in cases {
        let (mock_url, server) = mock_server("200 OK", response);
        let mock_url = mock_url + path;
        let reply = send(&mock_url, "", "model", &[], EndpointFormat::Auto);
        assert_eq!(reply.unwrap(), "ok", "auto format failed for {path}");
        server.join().unwrap();
    }
}

#[test]
fn universal_extractor_handles_all_supported_response_shapes() {
    let cases = [
        (r#"{"choices":[{"text":"choice text"}]}"#, "choice text"),
        (
            r#"{"output":[{"content":[{"text":"one"},{"text":"two"}]}]}"#,
            "one\ntwo",
        ),
        (r#"{"content":[{"text":"anthropic"}]}"#, "anthropic"),
        (
            r#"{"candidates":[{"content":{"parts":[{"text":"gemini"}]}}]}"#,
            "gemini",
        ),
        (r#"{"message":{"content":"ollama"}}"#, "ollama"),
        (r#"{"response":"ollama response"}"#, "ollama response"),
        (r#"{"reply":"generic reply"}"#, "generic reply"),
        (r#"{"result":"generic result"}"#, "generic result"),
    ];

    for (response, expected) in cases {
        let (url, server) = mock_server("200 OK", response);
        let reply = send(&url, "", "model", &[], EndpointFormat::OpenAIChat).unwrap();
        assert_eq!(reply, expected);
        server.join().unwrap();
    }
}

#[test]
fn rejects_empty_url_before_networking() {
    let error = send("  ", "", "model", &[], EndpointFormat::OpenAIChat).unwrap_err();
    assert_eq!(error, "API Endpoint URL is empty.");
}

#[test]
fn rejects_unrecognized_empty_and_whitespace_responses() {
    let cases = [
        (r#"{"choices":[]}"#, "unrecognized"),
        (
            r#"{"choices":[{"message":{"content":"  "}}]}"#,
            "whitespace",
        ),
        (r#"{"unknown":true}"#, "unrecognized"),
    ];
    for (response, kind) in cases {
        let (url, server) = mock_server("200 OK", response);
        let error = send(&url, "", "model", &[], EndpointFormat::OpenAIChat).unwrap_err();
        if kind == "whitespace" {
            assert!(error.contains("Unrecognized response schema") || error.contains("empty"));
        } else {
            assert!(error.starts_with("Unrecognized response schema"));
        }
        server.join().unwrap();
    }
}

#[test]
fn reports_http_status_and_server_error_message() {
    let (url, server) = mock_server(
        "429 Too Many Requests",
        r#"{"error":{"message":"rate limit"}}"#,
    );
    let error = send(&url, "", "model", &[], EndpointFormat::OpenAIChat).unwrap_err();
    assert_eq!(error, "HTTP 429 — rate limit");
    server.join().unwrap();
}

#[test]
fn reports_plain_http_error_preview() {
    let (url, server) = mock_server("503 Service Unavailable", "temporarily unavailable");
    let error = send(&url, "", "model", &[], EndpointFormat::OpenAIChat).unwrap_err();
    assert_eq!(error, "HTTP 503 — temporarily unavailable");
    server.join().unwrap();
}

#[test]
fn reports_malformed_json() {
    let (url, server) = mock_server("200 OK", "not-json");
    let error = send(&url, "", "model", &[], EndpointFormat::OpenAIChat).unwrap_err();
    assert!(error.starts_with("Invalid JSON from server"));
    server.join().unwrap();
}

#[test]
fn cohere_chat_formats_preamble_and_history() {
    let (url, server) = mock_server("200 OK", r#"{"text":"Cohere reply"}"#);
    let messages = vec![
        message("system", json!("Preamble text")),
        message("user", json!("First question")),
        message("assistant", json!("Prior answer")),
        message("user", json!("Latest question")),
    ];

    let reply = send(
        &url,
        "cohere-key",
        "command-r",
        &messages,
        EndpointFormat::Cohere,
    )
    .unwrap();
    assert_eq!(reply, "Cohere reply");

    let request = server.join().unwrap();
    assert_eq!(request.headers["authorization"], "Bearer cohere-key");
    assert_eq!(request.body["preamble"], "Preamble text");
    assert_eq!(request.body["message"], "Latest question");
    assert_eq!(request.body["chat_history"].as_array().unwrap().len(), 2);
    assert_eq!(request.body["chat_history"][0]["role"], "USER");
    assert_eq!(request.body["chat_history"][1]["role"], "CHATBOT");
}

#[test]
fn reports_network_connection_error() {
    // Attempt to connect to a closed port on localhost where no server is listening
    let error = send(
        "http://127.0.0.1:1",
        "",
        "model",
        &[message("user", json!("Hi"))],
        EndpointFormat::OpenAIChat,
    )
    .unwrap_err();

    assert!(error.starts_with("Network error"));
}

#[test]
fn multiple_system_prompts_are_combined_correctly() {
    let (url, server) = mock_server("200 OK", r#"{"choices":[{"message":{"content":"OK"}}]}"#);
    let messages = vec![
        message("system", json!("Rule one")),
        message("system", json!("⚠️ warning text")),
        message("system", json!("Rule two")),
        message("user", json!("Execute")),
    ];

    let _ = send(&url, "", "model", &messages, EndpointFormat::OpenAIChat).unwrap();

    let request = server.join().unwrap();
    // Verify that warning system prompts are filtered out and valid ones are joined with double newlines
    assert_eq!(request.body["messages"][0]["role"], "system");
    assert_eq!(
        request.body["messages"][0]["content"],
        "Rule one\n\nRule two"
    );
    assert_eq!(request.body["messages"][1]["role"], "user");
}

#[test]
fn test_extract_text_from_content_edge_cases() {
    // Test with plain string
    let val_str = json!("Simple text");
    assert_eq!(extract_text_from_content(&val_str), "Simple text");

    // Test with array of text blocks
    let val_arr = json!([
        {"type": "text", "text": "Block one"},
        {"type": "text", "text": "Block two"}
    ]);
    assert_eq!(extract_text_from_content(&val_arr), "Block one\nBlock two");

    // Test with invalid / missing types
    let val_empty = json!([{"type": "image_url", "url": "test"}]);
    assert_eq!(extract_text_from_content(&val_empty), "");
}

#[test]
fn test_detect_format_edge_cases() {
    // Custom endpoint formats via URL hints
    assert_eq!(
        detect_format("https://api.anthropic.com/v1/messages", &EndpointFormat::Auto),
        EndpointFormat::Anthropic
    );
    assert_eq!(
        detect_format("https://generativelanguage.googleapis.com/v1beta/models/gemini:generateContent", &EndpointFormat::Auto),
        EndpointFormat::Gemini
    );
    assert_eq!(
        detect_format("http://localhost:11434/api/chat", &EndpointFormat::Auto),
        EndpointFormat::OllamaNative
    );
    assert_eq!(
        detect_format("https://api.cohere.ai/v1/chat", &EndpointFormat::Auto),
        EndpointFormat::Cohere
    );
    
    // Explicit override takes precedence over auto-detection
    assert_eq!(
        detect_format("https://api.anthropic.com/v1/messages", &EndpointFormat::OpenAIChat),
        EndpointFormat::OpenAIChat
    );
}

#[test]
fn test_find_functions_in_code_variants() {
    let code_snippet = r#"
        fn main() {
            println!("hello");
        }

        pub fn calculate_sum(a: i32, b: i32) -> i32 {
            a + b
        }

        def python_style_func():
            pass
    "#;

    let symbols = find_functions_in_code(code_snippet);
    assert!(symbols.contains(&"fn main() {".to_string()));
    assert!(symbols.contains(&"pub fn calculate_sum(a: i32, b: i32) -> i32 {".to_string()));
    assert!(symbols.contains(&"def python_style_func():".to_string()));
}

#[test]
fn test_find_functions_empty_buffer() {
    let empty_snippet = "let x = 42;\n// just a comment";
    let symbols = find_functions_in_code(empty_snippet);
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0], "No functions detected in current buffer.");
}