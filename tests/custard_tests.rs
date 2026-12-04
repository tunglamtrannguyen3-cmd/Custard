use custard::colors::palette_for;
use custard::engine::{
    default_lsp_command, detect_format, detect_workspace_language, extract_text_from_content,
    extract_universal_reply, find_functions_in_code, get_language_id, list_saved_chats,
    load_chat_from_disk, load_from_disk, run_git_command, run_shell_blocking, save_chat_to_disk,
    save_to_disk, storage_path, sync_system_prompt, EndpointFormat, Message, SavedData,
    DEFAULT_SYSTEM_PROMPT,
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
    reader.read_line(&mut request_line).unwrap();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    let body = if let Some(length) = headers.get("content-length") {
        let length = length.parse::<usize>().unwrap();
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
        response_body.len()
    );
    reader.get_mut().write_all(response.as_bytes()).unwrap();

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

#[test]
fn saved_data_defaults_and_round_trip() {
    let data = SavedData::default();
    assert_eq!(data.api_url, "https://openai.com");
    assert_eq!(data.model, "gpt-4o-mini");
    assert_eq!(data.endpoint_format, EndpointFormat::Auto);
    assert_eq!(data.api_key, "");
    assert_eq!(data.system_prompt, DEFAULT_SYSTEM_PROMPT);
    assert!(data.enable_local_tools);
    assert_eq!(data.messages[0].role, "system");
    assert_eq!(data.messages[0].content, json!(DEFAULT_SYSTEM_PROMPT));

    let original = SavedData {
        api_url: "https://example.test/v1/chat/completions".to_owned(),
        api_key: "secret".to_owned(),
        model: "custom-model".to_owned(),
        endpoint_format: EndpointFormat::Cohere,
        system_prompt: "Be precise".to_owned(),
        enable_local_tools: false,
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
    assert_eq!(decoded.endpoint_format, EndpointFormat::Cohere);
    assert_eq!(decoded.system_prompt, "Be precise");
    assert!(!decoded.enable_local_tools);
    assert_eq!(decoded.messages.len(), 2);
}

#[test]
fn saved_data_deserializes_missing_optional_fields() {
    let loaded: SavedData = serde_json::from_str(
        r#"{"api_url":"https://example.test/chat","api_key":"","model":"model","messages":[]}"#,
    )
    .unwrap();
    assert_eq!(loaded.endpoint_format, EndpointFormat::Auto);
    assert_eq!(loaded.system_prompt, DEFAULT_SYSTEM_PROMPT);
    assert!(loaded.enable_local_tools);
}

#[test]
fn endpoint_format_indices_serde_and_invalid_indexes() {
    let formats = [
        EndpointFormat::Auto,
        EndpointFormat::OpenAIChat,
        EndpointFormat::OpenAIResponses,
        EndpointFormat::Anthropic,
        EndpointFormat::Gemini,
        EndpointFormat::OllamaNative,
        EndpointFormat::Cohere,
    ];
    for format in formats {
        assert_eq!(EndpointFormat::from_index(format.to_index()), format);
        let serialized = serde_json::to_string(&format).unwrap();
        assert_eq!(
            serde_json::from_str::<EndpointFormat>(&serialized).unwrap(),
            format
        );
    }
    assert_eq!(EndpointFormat::from_index(-1), EndpointFormat::Auto);
    assert_eq!(EndpointFormat::from_index(999), EndpointFormat::Auto);
}

#[test]
fn message_supports_text_and_multimodal_round_trips() {
    let text = message("user", json!("Hello Custard"));
    let decoded: Message = serde_json::from_str(&serde_json::to_string(&text).unwrap()).unwrap();
    assert_eq!(decoded.content, json!("Hello Custard"));

    let multimodal = message(
        "user",
        json!([
            {"type":"text","text":"Describe this image"},
            {"type":"image_url","image_url":{"url":"data:image/png;base64,abc"}}
        ]),
    );
    let decoded: Message =
        serde_json::from_str(&serde_json::to_string(&multimodal).unwrap()).unwrap();
    assert_eq!(decoded.content[0]["text"], "Describe this image");
    assert_eq!(
        decoded.content[1]["image_url"]["url"],
        "data:image/png;base64,abc"
    );
}

#[test]
fn disk_storage_config_and_chat_features() {
    let _guard = ENV_LOCK.lock().unwrap();
    let temp = std::env::temp_dir().join(format!(
        "custard-tests-{}-{}",
        std::process::id(),
        thread::current().name().unwrap_or("test")
    ));
    let old_xdg = std::env::var_os("XDG_CONFIG_HOME");
    std::env::set_var("XDG_CONFIG_HOME", &temp);

    assert!(storage_path().unwrap().ends_with("custard/data.json"));
    let data = SavedData {
        model: "isolated-model".to_owned(),
        enable_local_tools: false,
        ..SavedData::default()
    };
    save_to_disk(&data);
    assert_eq!(load_from_disk().model, "isolated-model");
    assert!(!load_from_disk().enable_local_tools);

    let chats = vec![message("user", json!("saved message"))];
    save_chat_to_disk("integration.json", &chats);
    assert_eq!(load_chat_from_disk("integration.json").unwrap().len(), 1);
    assert!(list_saved_chats()
        .iter()
        .any(|name| name == "integration.json"));

    let mut prompts = vec![
        message("system", json!("Old")),
        message("user", json!("Hi")),
    ];
    sync_system_prompt(&mut prompts, "New");
    assert_eq!(prompts[0].content, "New");
    prompts.remove(0);
    sync_system_prompt(&mut prompts, "Inserted");
    assert_eq!(prompts[0].role, "system");
    assert_eq!(prompts[0].content, "Inserted");

    if let Some(old) = old_xdg {
        std::env::set_var("XDG_CONFIG_HOME", old);
    } else {
        std::env::remove_var("XDG_CONFIG_HOME");
    }
    let _ = std::fs::remove_dir_all(temp);
}

#[test]
fn openai_chat_combines_system_and_sends_bearer_auth() {
    let (url, server) = mock_server("200 OK", r#"{"choices":[{"message":{"content":"Pong"}}]}"#);
    let messages = vec![
        message("system", json!("First instruction")),
        message("system", json!("⚠️ warning should be ignored")),
        message("user", json!("Ping")),
    ];
    let reply = custard::engine::send_chat_request(
        &format!("{url}/chat/completions"),
        " test-key ",
        " test-model ",
        &messages,
        &EndpointFormat::OpenAIChat,
    )
    .unwrap();
    assert_eq!(reply, "Pong");

    let request = server.join().unwrap();
    assert_eq!(request.request_line, "POST /chat/completions HTTP/1.1");
    assert_eq!(request.headers["authorization"], "Bearer test-key");
    assert_eq!(request.body["model"], "test-model");
    assert_eq!(request.body["messages"][0]["content"], "First instruction");
    assert_eq!(request.body["messages"][1]["role"], "user");
}

#[test]
fn openai_responses_formats_instructions_input_and_auth() {
    let (url, server) = mock_server("200 OK", r#"{"output_text":"Response API reply"}"#);
    let messages = vec![
        message("system", json!("Follow directions")),
        message("user", json!("Hello")),
    ];
    let reply = custard::engine::send_chat_request(
        &format!("{url}/v1/responses"),
        "responses-key",
        "gpt-test",
        &messages,
        &EndpointFormat::OpenAIResponses,
    )
    .unwrap();
    assert_eq!(reply, "Response API reply");
    let request = server.join().unwrap();
    assert_eq!(request.headers["authorization"], "Bearer responses-key");
    assert_eq!(request.body["instructions"], "Follow directions");
    assert_eq!(request.body["input"][0]["role"], "user");
}

#[test]
fn anthropic_formats_headers_system_and_multimodal_image() {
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
    let reply = custard::engine::send_chat_request(
        &format!("{url}/v1/messages"),
        "anthropic-key",
        "claude-test",
        &messages,
        &EndpointFormat::Anthropic,
    )
    .unwrap();
    assert_eq!(reply, "Hello\n from Claude");
    let request = server.join().unwrap();
    assert_eq!(request.headers["x-api-key"], "anthropic-key");
    assert_eq!(request.headers["anthropic-version"], "2023-06-01");
    assert_eq!(request.body["system"], "Be helpful");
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
fn gemini_expands_url_and_formats_system_messages_and_image() {
    let (url, server) = mock_server(
        "200 OK",
        r#"{"candidates":[{"content":{"parts":[{"text":"Gemini"},{"text":" reply"}]}}]}"#,
    );
    let messages = vec![
        message("system", json!("System note")),
        message("assistant", json!("Prior answer")),
        message("user", json!("Question")),
    ];
    let reply = custard::engine::send_chat_request(
        &url,
        "gemini-key",
        "gemini-test",
        &messages,
        &EndpointFormat::Gemini,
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
fn ollama_chat_and_generate_formats() {
    let (chat_url, chat_server) =
        mock_server("200 OK", r#"{"message":{"content":"Ollama chat reply"}}"#);
    let chat_reply = custard::engine::send_chat_request(
        &format!("{chat_url}/api/chat"),
        "",
        "llama3",
        &[
            message("system", json!("Be concise")),
            message("user", json!("Hello")),
        ],
        &EndpointFormat::OllamaNative,
    )
    .unwrap();
    assert_eq!(chat_reply, "Ollama chat reply");
    let chat_request = chat_server.join().unwrap();
    assert_eq!(chat_request.body["stream"], false);
    assert_eq!(chat_request.body["messages"][1]["content"], "Hello");

    let (gen_url, gen_server) = mock_server("200 OK", r#"{"response":"Ollama generate reply"}"#);
    let gen_reply = custard::engine::send_chat_request(
        &format!("{gen_url}/api/generate"),
        "",
        "llama3",
        &[
            message("system", json!("Use one word")),
            message("user", json!("Ping")),
        ],
        &EndpointFormat::OllamaNative,
    )
    .unwrap();
    assert_eq!(gen_reply, "Ollama generate reply");
    let gen_request = gen_server.join().unwrap();
    assert_eq!(gen_request.body["system"], "Use one word");
    assert_eq!(gen_request.body["prompt"], "user: Ping");
    assert_eq!(gen_request.body["stream"], false);
}

#[test]
fn cohere_formats_preamble_history_and_latest_message() {
    let (url, server) = mock_server("200 OK", r#"{"text":"Cohere reply"}"#);
    let messages = vec![
        message("system", json!("Preamble text")),
        message("user", json!("First question")),
        message("assistant", json!("Prior answer")),
        message("user", json!("Latest question")),
    ];
    let reply = custard::engine::send_chat_request(
        &url,
        "cohere-key",
        "command-r",
        &messages,
        &EndpointFormat::Cohere,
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
fn auto_detection_and_explicit_override() {
    let cases = [
        (
            "https://api.anthropic.com/v1/messages",
            EndpointFormat::Anthropic,
        ),
        (
            "https://generativelanguage.googleapis.com/v1beta/models/a:generateContent",
            EndpointFormat::Gemini,
        ),
        (
            "http://localhost:11434/api/chat",
            EndpointFormat::OllamaNative,
        ),
        ("https://api.cohere.ai/v1/chat", EndpointFormat::Cohere),
        (
            "https://example.test/v1/responses",
            EndpointFormat::OpenAIResponses,
        ),
        (
            "https://example.test/v1/chat/completions",
            EndpointFormat::OpenAIChat,
        ),
    ];
    for (url, expected) in cases {
        assert_eq!(detect_format(url, &EndpointFormat::Auto), expected);
    }
    assert_eq!(
        detect_format(
            "https://api.anthropic.com/v1/messages",
            &EndpointFormat::OpenAIChat
        ),
        EndpointFormat::OpenAIChat
    );
}

#[test]
fn universal_extractors_handle_supported_shapes() {
    let cases = [
        (r#"{"choices":[{"text":"choice text"}]}"#, "choice text"),
        (
            r#"{"choices":[{"message":{"content":"chat text"}}]}"#,
            "chat text",
        ),
        (
            r#"{"output":[{"content":[{"text":"one"},{"text":"two"}]}]}"#,
            "one\ntwo",
        ),
        (r#"{"content":[{"text":"anthropic"}]}"#, "anthropic"),
        (
            r#"{"candidates":[{"content":{"parts":[{"text":"gemini"}]}}]}"#,
            "gemini",
        ),
        (r#"{"output_text":"responses"}"#, "responses"),
        (r#"{"message":{"content":"ollama"}}"#, "ollama"),
        (r#"{"response":"generate"}"#, "generate"),
        (r#"{"reply":"generic reply"}"#, "generic reply"),
        (r#"{"text":"top text"}"#, "top text"),
        (r#"{"result":"generic result"}"#, "generic result"),
    ];
    for (raw, expected) in cases {
        let value: Value = serde_json::from_str(raw).unwrap();
        assert_eq!(extract_universal_reply(&value).as_deref(), Some(expected));
    }
    assert_eq!(extract_universal_reply(&json!({"unknown":true})), None);
}

#[test]
fn text_content_extraction_handles_text_arrays_and_invalid_values() {
    assert_eq!(
        extract_text_from_content(&json!("Simple text")),
        "Simple text"
    );
    assert_eq!(
        extract_text_from_content(&json!([
            {"type":"text","text":"Block one"},
            {"type":"text","text":"Block two"}
        ])),
        "Block one\nBlock two"
    );
    assert_eq!(
        extract_text_from_content(&json!([{"type":"image_url"}])),
        ""
    );
    assert_eq!(extract_text_from_content(&json!(42)), "");
}

#[test]
fn sends_auto_format_requests_for_all_provider_urls() {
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
        ("/v1/chat", r#"{"text":"ok"}"#),
    ];
    for (path, response) in cases {
        let (mock_url, server) = mock_server("200 OK", response);
        let reply = custard::engine::send_chat_request(
            &(mock_url + path),
            "",
            "model",
            &[],
            &EndpointFormat::Auto,
        );
        assert_eq!(reply.unwrap(), "ok", "auto format failed for {path}");
        server.join().unwrap();
    }
}

#[test]
fn rejects_empty_url_network_status_json_and_schema_errors() {
    assert_eq!(
        custard::engine::send_chat_request("  ", "", "model", &[], &EndpointFormat::OpenAIChat)
            .unwrap_err(),
        "API Endpoint URL is empty."
    );

    let (status_url, status_server) = mock_server(
        "429 Too Many Requests",
        r#"{"error":{"message":"rate limit"}}"#,
    );
    assert_eq!(
        custard::engine::send_chat_request(
            &status_url,
            "",
            "model",
            &[],
            &EndpointFormat::OpenAIChat
        )
        .unwrap_err(),
        "HTTP 429 — rate limit"
    );
    status_server.join().unwrap();

    let (plain_url, plain_server) =
        mock_server("503 Service Unavailable", "temporarily unavailable");
    assert_eq!(
        custard::engine::send_chat_request(
            &plain_url,
            "",
            "model",
            &[],
            &EndpointFormat::OpenAIChat
        )
        .unwrap_err(),
        "HTTP 503 — temporarily unavailable"
    );
    plain_server.join().unwrap();

    let (bad_url, bad_server) = mock_server("200 OK", "not-json");
    let bad =
        custard::engine::send_chat_request(&bad_url, "", "model", &[], &EndpointFormat::OpenAIChat)
            .unwrap_err();
    assert!(bad.starts_with("Invalid JSON from server"));
    bad_server.join().unwrap();

    let (schema_url, schema_server) = mock_server("200 OK", r#"{"unknown":true}"#);
    assert_eq!(
        custard::engine::send_chat_request(
            &schema_url,
            "",
            "model",
            &[],
            &EndpointFormat::OpenAIChat,
        )
        .unwrap_err(),
        "Unrecognized response schema"
    );
    schema_server.join().unwrap();

    let network = custard::engine::send_chat_request(
        "http://127.0.0.1:1",
        "",
        "model",
        &[message("user", json!("Hi"))],
        &EndpointFormat::OpenAIChat,
    )
    .unwrap_err();
    assert!(network.starts_with("Network error"));
}

#[test]
fn openrouter_metadata_headers_are_added() {
    let (url, server) = mock_server(
        "200 OK",
        r#"{"choices":[{"message":{"content":"routed"}}]}"#,
    );
    let openrouter = format!("{url}/openrouter.ai/api/v1/chat/completions");
    let reply = custard::engine::send_chat_request(
        &openrouter,
        "",
        "model",
        &[],
        &EndpointFormat::OpenAIChat,
    )
    .unwrap();
    assert_eq!(reply, "routed");
    let request = server.join().unwrap();
    assert_eq!(request.headers["http-referer"], "https://custard.local");
    assert_eq!(request.headers["x-title"], "Custard");
}

#[test]
fn shell_git_and_code_outline_helpers() {
    let shell = run_shell_blocking("printf 'custard-shell'");
    assert!(shell.contains("custard-shell"));
    assert!(shell.contains("$"));

    let git_status = run_git_command(&["status", "-sb"]);
    assert!(!git_status.is_empty());

    let code = r#"
fn main() {}
pub fn calculate_sum(a: i32, b: i32) -> i32 { a + b }
async fn load() {}
def python_style_func():
    pass
function javascriptStyle() {}
const x = 1;
"#;
    let symbols = find_functions_in_code(code);
    assert!(symbols.iter().any(|s| s.contains("fn main()")));
    assert!(symbols.iter().any(|s| s.contains("pub fn calculate_sum")));
    assert!(symbols.iter().any(|s| s.contains("def python_style_func")));
    assert!(symbols
        .iter()
        .any(|s| s.contains("function javascriptStyle")));
    assert_eq!(
        find_functions_in_code("const x = 1;")[0],
        "No functions detected in current buffer."
    );
}

#[test]
fn language_detection_lsp_commands_and_workspace_detection() {
    assert_eq!(get_language_id("src/main.rs"), "rust");
    assert_eq!(get_language_id("script.py"), "python");
    assert_eq!(get_language_id("app.tsx"), "typescript");
    assert_eq!(get_language_id("app.jsx"), "javascript");
    assert_eq!(get_language_id("main.go"), "go");
    assert_eq!(get_language_id("header.hpp"), "cpp");
    assert_eq!(get_language_id("Dockerfile"), "dockerfile");
    assert_eq!(get_language_id("README.md"), "plaintext");

    assert_eq!(default_lsp_command("rust"), "rust-analyzer");
    assert_eq!(default_lsp_command("python"), "pyright-langserver --stdio");
    assert_eq!(
        default_lsp_command("typescript"),
        "typescript-language-server --stdio"
    );
    assert_eq!(
        default_lsp_command("javascript"),
        "typescript-language-server --stdio"
    );
    assert_eq!(default_lsp_command("go"), "gopls");
    assert_eq!(default_lsp_command("c"), "clangd");
    assert_eq!(default_lsp_command("cpp"), "clangd");
    assert_eq!(default_lsp_command("zig"), "zls");
    assert_eq!(default_lsp_command("unknown"), "rust-analyzer");

    let temp = std::env::temp_dir().join(format!("custard-workspace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(temp.join("src")).unwrap();
    std::fs::write(temp.join("src/main.rs"), "fn main() {}").unwrap();
    std::fs::write(temp.join("src/lib.rs"), "pub fn lib() {}").unwrap();
    std::fs::write(temp.join("README.md"), "docs").unwrap();
    assert_eq!(
        detect_workspace_language(temp.to_str().unwrap()),
        Some("rust")
    );
    let _ = std::fs::remove_dir_all(temp);
}

#[test]
fn all_theme_palettes_are_available() {
    for index in -1..=10 {
        let palette = palette_for(index);
        assert_ne!(palette.bg, palette.border);
    }
    assert_ne!(palette_for(0).bg, palette_for(1).bg);
}
