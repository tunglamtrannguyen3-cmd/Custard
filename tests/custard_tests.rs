use custard::api::send_chat_request;
use custard::models::{
    ChatRequest, DEFAULT_SYSTEM_PROMPT, Message, SavedData, UnifiedChatResponse,
};
use custard::storage::storage_path;
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

struct MockRequest {
    request_line: String,
    headers: HashMap<String, String>,
    body: String,
}

fn mock_server(status: &str, response_body: &str) -> (String, thread::JoinHandle<MockRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("Failed to bind mock server");
    let address = listener
        .local_addr()
        .expect("Failed to get mock server address");
    let status = status.to_owned();
    let response_body = response_body.to_owned();

    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().expect("Failed to accept API request");
        read_request(stream, &status, &response_body)
    });

    (format!("http://{address}"), server)
}

fn read_request(stream: TcpStream, status: &str, response_body: &str) -> MockRequest {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .expect("Failed to read request line");

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("Failed to read headers");
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    let content_length = headers
        .get("content-length")
        .expect("Request is missing Content-Length")
        .parse::<usize>()
        .expect("Invalid Content-Length");
    let mut body = vec![0; content_length];
    reader
        .read_exact(&mut body)
        .expect("Failed to read request body");

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
        response_body.len()
    );
    reader
        .get_mut()
        .write_all(response.as_bytes())
        .expect("Failed to write mock response");

    MockRequest {
        request_line: request_line.trim().to_owned(),
        headers,
        body: String::from_utf8(body).expect("Request body was not valid UTF-8"),
    }
}

#[test]
fn test_default_saved_data() {
    let data = SavedData::default();
    assert_eq!(data.api_url, "https://api.openai.com/v1/chat/completions");
    assert_eq!(data.model, "gpt-4o-mini");
    assert!(data.api_key.is_empty());
    assert_eq!(data.system_prompt, DEFAULT_SYSTEM_PROMPT);
    assert_eq!(data.messages.len(), 1);
    assert_eq!(data.messages[0].role, "system");
}

#[test]
fn test_message_serialization() {
    let msg = Message {
        role: "user".to_owned(),
        content: json!("Hello Custard!"),
    };

    let json_str = serde_json::to_string(&msg).expect("Failed to serialize message");
    let value: serde_json::Value =
        serde_json::from_str(&json_str).expect("Failed to parse serialized message");
    assert_eq!(value["role"], "user");
    assert_eq!(value["content"], "Hello Custard!");

    let deserialized: Message = serde_json::from_str(&json_str).expect("Failed to deserialize message");
    assert_eq!(deserialized.role, "user");
    assert_eq!(deserialized.content, json!("Hello Custard!"));
}

#[test]
fn test_chat_request_payload() {
    let messages = vec![
        Message {
            role: "system".to_owned(),
            content: json!("You are a test assistant."),
        },
        Message {
            role: "user".to_owned(),
            content: json!("Ping"),
        },
    ];

    let req = ChatRequest {
        model: "gpt-4o-mini".to_owned(),
        messages,
    };

    let json_str = serde_json::to_string(&req).expect("Failed to serialize ChatRequest");
    let value: serde_json::Value =
        serde_json::from_str(&json_str).expect("Failed to parse serialized ChatRequest");
    assert_eq!(value["model"], "gpt-4o-mini");
    assert_eq!(value["messages"][1]["content"], "Ping");
}

#[test]
fn test_chat_response_deserialization() {
    let json_data = r#"{
        "choices": [
            {
                "message": {
                    "content": "Pong from AI"
                }
            }
        ]
    }"#;

    let res: UnifiedChatResponse = serde_json::from_str(json_data).expect("Failed to parse UnifiedChatResponse");
    match res {
        UnifiedChatResponse::V1(v1) => {
            assert_eq!(v1.choices.len(), 1);
            assert_eq!(v1.choices[0].message.content, json!("Pong from AI"));
        }
        UnifiedChatResponse::V2(_) => {
            panic!("Expected V1 response");
        }
    }
}

#[test]
fn test_storage_path_resolution() {
    if let Some(path) = storage_path() {
        let path_str = path.to_string_lossy();
        assert!(path_str.contains("custard"));
        assert!(path_str.ends_with("data.json"));
    } else {
        panic!("Storage path could not be resolved on this system");
    }
}

#[test]
fn test_saved_data_json_roundtrip() {
    let original = SavedData {
        api_url: "http://localhost:11434/v1/chat/completions".to_owned(),
        api_key: "ollama-dummy-key".to_owned(),
        model: "llama3".to_owned(),
        system_prompt: "System instructions".to_owned(),
        messages: vec![
            Message {
                role: "system".to_owned(),
                content: json!("System instructions"),
            },
            Message {
                role: "user".to_owned(),
                content: json!("Hello!"),
            },
        ],
    };

    let json_str = serde_json::to_string_pretty(&original).expect("Failed to serialize SavedData");
    let loaded: SavedData = serde_json::from_str(&json_str).expect("Failed to deserialize SavedData");

    assert_eq!(loaded.api_url, original.api_url);
    assert_eq!(loaded.api_key, original.api_key);
    assert_eq!(loaded.model, original.model);
    assert_eq!(loaded.system_prompt, original.system_prompt);
    assert_eq!(loaded.messages.len(), 2);
    assert_eq!(loaded.messages[1].content, json!("Hello!"));
}

#[test]
fn test_send_chat_request_posts_payload_and_returns_reply() {
    let response = r#"{"choices":[{"message":{"content":"Pong"}}]}"#;
    let (url, server) = mock_server("200 OK", response);
    let messages = vec![Message {
        role: "user".to_owned(),
        content: json!("Ping"),
    }];

    let reply = send_chat_request(
        &format!("{url}/chat/completions"),
        "test-key",
        "test-model",
        &messages,
    )
    .expect("API request should succeed");
    assert_eq!(reply, "Pong");

    let request = server.join().expect("Mock server failed");
    assert_eq!(request.request_line, "POST /chat/completions HTTP/1.1");
    assert_eq!(
        request.headers.get("authorization").map(String::as_str),
        Some("Bearer test-key")
    );

    let body: serde_json::Value =
        serde_json::from_str(&request.body).expect("Failed to parse request JSON");
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(body["messages"][0]["content"], "Ping");
}

#[test]
fn test_send_chat_request_reports_empty_choices() {
    let (url, server) = mock_server("200 OK", r#"{"choices":[]}"#);

    let error = send_chat_request(&url, "", "test-model", &[])
        .expect_err("An empty choices list should be rejected");

    assert_eq!(error, "No response choices returned from v1 API.");
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_reports_http_errors() {
    let (url, server) = mock_server("500 Internal Server Error", r#"{"error":"unavailable"}"#);

    let error = send_chat_request(&url, "", "test-model", &[])
        .expect_err("A non-success HTTP response should be rejected");

    assert!(error.starts_with("API request failed:"));
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_accepts_v2_output() {
    let (url, server) = mock_server("200 OK", r#"{"output":"V2 response"}"#);

    let reply = send_chat_request(&url, "", "test-model", &[])
        .expect("A v2 output response should succeed");

    assert_eq!(reply, "V2 response");
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_accepts_v2_content() {
    let (url, server) = mock_server("200 OK", r#"{"content":"V2 content"}"#);

    let reply = send_chat_request(&url, "", "test-model", &[])
        .expect("A v2 content response should succeed");

    assert_eq!(reply, "V2 content");
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_rejects_empty_v1_response() {
    let (url, server) = mock_server(
        "200 OK",
        r#"{"choices":[{"message":{"content":"   "}}]}"#,
    );

    let error = send_chat_request(&url, "", "test-model", &[])
        .expect_err("Whitespace-only v1 content should be rejected");

    assert_eq!(error, "Received an empty response from the v1 model.");
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_rejects_empty_v2_response() {
    let (url, server) = mock_server("200 OK", r#"{"output":"  "}"#);

    let error = send_chat_request(&url, "", "test-model", &[])
        .expect_err("Whitespace-only v2 content should be rejected");

    assert_eq!(error, "Received an empty response from the v2 model.");
    server.join().expect("Mock server failed");
}

#[test]
fn test_send_chat_request_reports_malformed_json() {
    let (url, server) = mock_server("200 OK", r#"not-json"#);

    let error = send_chat_request(&url, "", "test-model", &[])
        .expect_err("Malformed JSON should be rejected");

    assert!(error.starts_with("API request failed:"));
    server.join().expect("Mock server failed");
}

#[test]
fn test_message_supports_multimodal_array_content() {
    let message = Message {
        role: "user".to_owned(),
        content: json!([
            {"type": "text", "text": "Describe this image"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,abc"}}
        ]),
    };

    let serialized = serde_json::to_string(&message).expect("Failed to serialize multimodal message");
    let loaded: Message = serde_json::from_str(&serialized)
        .expect("Failed to deserialize multimodal message");

    assert_eq!(loaded.role, "user");
    assert!(loaded.content.is_array());
    assert_eq!(loaded.content[0]["text"], "Describe this image");
}

#[test]
fn test_saved_data_defaults_missing_system_prompt() {
    let json_data = r#"{
        "api_url":"https://example.test/chat",
        "api_key":"key",
        "model":"model",
        "messages":[]
    }"#;

    let loaded: SavedData = serde_json::from_str(json_data)
        .expect("Missing system_prompt should use the serde default");

    assert_eq!(loaded.system_prompt, DEFAULT_SYSTEM_PROMPT);
}

#[test]
fn test_v2_chat_response_deserialization() {
    let res: UnifiedChatResponse = serde_json::from_str(r#"{"output":"done"}"#)
        .expect("Failed to parse v2 ChatResponse");

    let UnifiedChatResponse::V2(res) = res else {
        panic!("Expected v2 response");
    };
    assert_eq!(res.output.as_deref(), Some("done"));
    assert_eq!(res.content, None);
}