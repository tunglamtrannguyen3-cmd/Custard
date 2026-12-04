// src/engine.rs
use anyhow::{anyhow, Result};
use fltk::app;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command as TokioCommand};
use tokio::sync::mpsc;

// ==========================================
// 1. DATA MODELS & CONFIGURATION
// ==========================================

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub enum EndpointFormat {
    #[default]
    Auto,
    OpenAIChat,
    OpenAIResponses,
    Anthropic,
    Gemini,
    OllamaNative,
    Cohere,
}

impl EndpointFormat {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::OpenAIChat,
            2 => Self::OpenAIResponses,
            3 => Self::Anthropic,
            4 => Self::Gemini,
            5 => Self::OllamaNative,
            6 => Self::Cohere,
            _ => Self::Auto,
        }
    }

    pub fn to_index(&self) -> i32 {
        match self {
            Self::Auto => 0,
            Self::OpenAIChat => 1,
            Self::OpenAIResponses => 2,
            Self::Anthropic => 3,
            Self::Gemini => 4,
            Self::OllamaNative => 5,
            Self::Cohere => 6,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    pub role: String,
    pub content: Value,
}

pub const DEFAULT_SYSTEM_PROMPT: &str =
    "You are Custard, a lightweight AI assistant and IDE collaborator built in Rust.";

const TOOL_INSTRUCTIONS: &str = r#"
You have access to local IDE tools. When you need to inspect files, run checks, or edit code, output a single tool call block in this exact format and wait for the result:
<tool_call>{"tool": "TOOL_NAME", "args": {...}}</tool_call>

Available tools:
- read_file: {"path": "relative/or/abs/path"}
- write_file: {"path": "path", "content": "full file content"}
- list_files: {"dir": "."}
- run_command: {"cmd": "cargo check"}
- git_status: {}
- get_diagnostics: {}

Only emit ONE <tool_call> per turn. Once you have the answer, reply normally without <tool_call>.
"#;

fn default_system_prompt() -> String {
    DEFAULT_SYSTEM_PROMPT.to_owned()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedData {
    pub api_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default)]
    pub endpoint_format: EndpointFormat,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    #[serde(default = "default_tools_enabled")]
    pub enable_local_tools: bool,
    pub messages: Vec<Message>,
}

fn default_tools_enabled() -> bool {
    true
}

impl Default for SavedData {
    fn default() -> Self {
        let prompt = default_system_prompt();
        Self {
            api_url: "https://openai.com".to_owned(),
            api_key: String::new(),
            model: "gpt-4o-mini".to_owned(),
            endpoint_format: EndpointFormat::Auto,
            system_prompt: prompt.clone(),
            enable_local_tools: true,
            messages: vec![Message {
                role: "system".to_owned(),
                content: Value::String(prompt),
            }],
        }
    }
}

// ==========================================
// 2. DISK STORAGE & MULTI-CHAT PERSISTENCE
// ==========================================

pub fn config_dir_path() -> Option<PathBuf> {
    dirs::config_dir().map(|mut dir| {
        dir.push("custard");
        let _ = fs::create_dir_all(&dir);
        dir
    })
}

pub fn storage_path() -> Option<PathBuf> {
    config_dir_path().map(|mut dir| {
        dir.push("data.json");
        dir
    })
}

pub fn save_to_disk(data: &SavedData) {
    if let Some(path) = storage_path() {
        if let Ok(json) = serde_json::to_string_pretty(data) {
            let _ = fs::write(path, json);
        }
    }
}

pub fn load_from_disk() -> SavedData {
    storage_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

pub fn chat_dir_path() -> Option<PathBuf> {
    config_dir_path().map(|mut dir| {
        dir.push("chats");
        let _ = fs::create_dir_all(&dir);
        dir
    })
}

pub fn save_chat_to_disk(filename: &str, messages: &[Message]) {
    if let Some(mut dir) = chat_dir_path() {
        dir.push(filename);
        if let Ok(json) = serde_json::to_string_pretty(messages) {
            let _ = fs::write(dir, json);
        }
    }
}

pub fn load_chat_from_disk(filename: &str) -> Option<Vec<Message>> {
    let mut dir = chat_dir_path()?;
    dir.push(filename);
    let content = fs::read_to_string(dir).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn list_saved_chats() -> Vec<String> {
    let mut chats = Vec::new();
    if let Some(dir) = chat_dir_path() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".json") {
                        chats.push(name.to_string());
                    }
                }
            }
        }
    }
    if chats.is_empty() {
        chats.push("default_chat.json".to_string());
    }
    chats
}

pub fn sync_system_prompt(msgs: &mut Vec<Message>, prompt: &str) {
    if let Some(first) = msgs.first_mut() {
        if first.role == "system" {
            first.content = Value::String(prompt.to_string());
            return;
        }
    }
    msgs.insert(
        0,
        Message {
            role: "system".to_owned(),
            content: Value::String(prompt.to_string()),
        },
    );
}

// ==========================================
// 3. UI <-> ENGINE EVENTS & ASYNC COMMANDS
// ==========================================

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub line: usize,
    pub message: String,
    pub severity: Option<u8>,
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    ChatResult(Result<String, String>),
    ToolActivity(String),
    TerminalOutput(String),
    LspStatus(String),
    LspDiagnostics {
        uri: String,
        diagnostics: Vec<Diagnostic>,
    },
    FileUpdatedByAi {
        path: String,
        content: String,
    },
}

pub enum EngineCommand {
    SendChat {
        url: String,
        api_key: String,
        model: String,
        messages: Vec<Message>,
        format: EndpointFormat,
        enable_tools: bool,
    },
    RunShell(String),
    StartLsp {
        workspace_dir: String,
    },
    LspOpenFile {
        path: String,
        text: String,
    },
    LspChangeFile {
        path: String,
        version: u32,
        text: String,
    },
}

#[derive(Clone)]
pub struct EngineHandle {
    tx: mpsc::UnboundedSender<EngineCommand>,
}

impl EngineHandle {
    pub fn spawn(ui_sender: app::Sender<AppEvent>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<EngineCommand>();

        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Failed to create Custard Tokio runtime");

            rt.block_on(async move {
                let mut lsp = LspClient::new();
                let shared_diags: Arc<Mutex<HashMap<String, Vec<Diagnostic>>>> =
                    Arc::new(Mutex::new(HashMap::new()));
                let (diag_tx, mut diag_rx) = mpsc::unbounded_channel::<(String, Vec<Diagnostic>)>();

                // Forward LSP diagnostics to FLTK UI and cache them for AI tool queries
                let ui_diag_sender = ui_sender;
                let diags_cache = Arc::clone(&shared_diags);
                tokio::spawn(async move {
                    while let Some((uri, diagnostics)) = diag_rx.recv().await {
                        if let Ok(mut map) = diags_cache.lock() {
                            if diagnostics.is_empty() {
                                map.remove(&uri);
                            } else {
                                map.insert(uri.clone(), diagnostics.clone());
                            }
                        }
                        ui_diag_sender.send(AppEvent::LspDiagnostics { uri, diagnostics });
                    }
                });

                while let Some(cmd) = rx.recv().await {
                    match cmd {
                        EngineCommand::SendChat {
                            url,
                            api_key,
                            model,
                            messages,
                            format,
                            enable_tools,
                        } => {
                            let s = ui_sender;
                            let diags_for_ai = Arc::clone(&shared_diags);
                            tokio::task::spawn_blocking(move || {
                                let res = run_agentic_chat_loop(
                                    &url,
                                    &api_key,
                                    &model,
                                    messages,
                                    &format,
                                    enable_tools,
                                    &diags_for_ai,
                                    s,
                                );
                                s.send(AppEvent::ChatResult(res));
                            });
                        }
                        EngineCommand::RunShell(cmd_str) => {
                            spawn_shell_command(cmd_str, ui_sender);
                        }
                        EngineCommand::StartLsp { workspace_dir } => {
                            let lang = detect_workspace_language(&workspace_dir).unwrap_or("rust");
                            let server_cmd = default_lsp_command(lang);
                            ui_sender.send(AppEvent::LspStatus(format!(
                                "Starting {} for {}...",
                                server_cmd, lang
                            )));
                            match lsp
                                .init_workspace(server_cmd, lang, &workspace_dir, diag_tx.clone())
                                .await
                            {
                                Ok(()) => {
                                    ui_sender.send(AppEvent::LspStatus(format!(
                                        "Connected: {} ({})",
                                        server_cmd, lang
                                    )));
                                }
                                Err(e) => {
                                    ui_sender.send(AppEvent::LspStatus(format!(
                                        "LSP unavailable ({}): {}",
                                        server_cmd, e
                                    )));
                                }
                            }
                        }
                        EngineCommand::LspOpenFile { path, text } => {
                            let _ = lsp.open_file(&path, &text);
                        }
                        EngineCommand::LspChangeFile {
                            path,
                            version,
                            text,
                        } => {
                            let _ = lsp.notify_change(&path, version, &text);
                        }
                    }
                }
            });
        });

        Self { tx }
    }

    pub fn send(&self, cmd: EngineCommand) {
        let _ = self.tx.send(cmd);
    }
}

// ==========================================
// 4. AGENTIC TOOL-CALLING & UNIVERSAL AI CLIENT
// ==========================================

fn parse_tool_call(reply: &str) -> Option<(String, Value)> {
    let start = reply.find("<tool_call>")? + "<tool_call>".len();
    let end = reply[start..].find("</tool_call>")? + start;
    let raw_json = reply[start..end].trim();
    let parsed: Value = serde_json::from_str(raw_json).ok()?;
    let tool = parsed.get("tool")?.as_str()?.to_string();
    let args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
    Some((tool, args))
}

fn execute_local_tool(
    tool: &str,
    args: &Value,
    diags_cache: &Arc<Mutex<HashMap<String, Vec<Diagnostic>>>>,
    ui_sender: app::Sender<AppEvent>,
) -> String {
    match tool {
        "read_file" => {
            let path = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
            match fs::read_to_string(path) {
                Ok(content) => {
                    let truncated: String = content.chars().take(12_000).collect();
                    format!("File `{}`:\n```\n{}\n```", path, truncated)
                }
                Err(e) => format!("Error reading `{}`: {}", path, e),
            }
        }
        "write_file" => {
            let path = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
            let content = args.get("content").and_then(|c| c.as_str()).unwrap_or("");
            if path.is_empty() {
                return "Error: empty path".to_string();
            }
            if let Some(parent) = Path::new(path).parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            match fs::write(path, content) {
                Ok(()) => {
                    ui_sender.send(AppEvent::FileUpdatedByAi {
                        path: path.to_string(),
                        content: content.to_string(),
                    });
                    format!("Successfully wrote {} bytes to `{}`.", content.len(), path)
                }
                Err(e) => format!("Error writing `{}`: {}", path, e),
            }
        }
        "list_files" => {
            let dir = args.get("dir").and_then(|d| d.as_str()).unwrap_or(".");
            let mut files = Vec::new();
            let walker = ignore::WalkBuilder::new(dir)
                .max_depth(Some(3))
                .hidden(true)
                .git_ignore(true)
                .build();
            for entry in walker.flatten().take(150) {
                if entry.path().is_file() {
                    files.push(entry.path().display().to_string());
                }
            }
            if files.is_empty() {
                "No files found.".to_string()
            } else {
                files.join("\n")
            }
        }
        "run_command" => {
            let cmd_str = args.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
            if cmd_str.is_empty() {
                return "Error: empty command".to_string();
            }
            let out_text = run_shell_blocking(cmd_str);
            ui_sender.send(AppEvent::TerminalOutput(out_text.clone()));
            out_text
        }
        "git_status" => run_git_command(&["status", "-sb"]),
        "get_diagnostics" => {
            if let Ok(map) = diags_cache.lock() {
                if map.is_empty() {
                    return "No active LSP diagnostics reported.".to_string();
                }
                let mut lines = Vec::new();
                for (uri, list) in map.iter() {
                    for d in list {
                        lines.push(format!("{}:{} — {}", uri, d.line, d.message));
                    }
                }
                lines.join("\n")
            } else {
                "Diagnostics lock unavailable.".to_string()
            }
        }
        other => format!("Unknown tool `{}`.", other),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_agentic_chat_loop(
    raw_url: &str,
    api_key: &str,
    model: &str,
    mut history: Vec<Message>,
    format_hint: &EndpointFormat,
    enable_tools: bool,
    diags_cache: &Arc<Mutex<HashMap<String, Vec<Diagnostic>>>>,
    ui_sender: app::Sender<AppEvent>,
) -> Result<String, String> {
    if enable_tools {
        if let Some(first) = history.first_mut() {
            if first.role == "system" {
                let base = extract_text_from_content(&first.content);
                first.content = Value::String(format!("{}\n\n{}", base, TOOL_INSTRUCTIONS));
            }
        }
    }

    // Allow up to 5 autonomous tool steps per user prompt
    for _step in 0..5 {
        let reply = send_chat_request(raw_url, api_key, model, &history, format_hint)?;

        if enable_tools {
            if let Some((tool_name, args)) = parse_tool_call(&reply) {
                ui_sender.send(AppEvent::ToolActivity(format!(
                    "🛠️ Running tool `{}`...",
                    tool_name
                )));
                let tool_output = execute_local_tool(&tool_name, &args, diags_cache, ui_sender);
                history.push(Message {
                    role: "assistant".to_owned(),
                    content: Value::String(reply),
                });
                history.push(Message {
                    role: "user".to_owned(),
                    content: Value::String(format!(
                        "<tool_result name=\"{}\">\n{}\n</tool_result>",
                        tool_name, tool_output
                    )),
                });
                continue;
            }
        }

        return Ok(reply);
    }

    Err("Tool execution limit (5 steps) reached without final answer.".to_string())
}

pub fn detect_format(url: &str, configured: &EndpointFormat) -> EndpointFormat {
    if *configured != EndpointFormat::Auto {
        return configured.clone();
    }
    let lower = url.to_lowercase();
    if lower.contains("anthropic.com") || lower.ends_with("/v1/messages") {
        EndpointFormat::Anthropic
    } else if lower.contains("googleapis.com") || lower.contains(":generatecontent") {
        EndpointFormat::Gemini
    } else if lower.contains("cohere.ai")
        || lower.ends_with("/v1/chat")
        || lower.ends_with("/v2/chat")
    {
        EndpointFormat::Cohere
    } else if lower.ends_with("/v1/responses") || lower.contains("/responses") {
        EndpointFormat::OpenAIResponses
    } else if lower.ends_with("/api/chat") || lower.ends_with("/api/generate") {
        EndpointFormat::OllamaNative
    } else {
        EndpointFormat::OpenAIChat
    }
}

pub fn extract_text_from_content(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(|item| {
                item.get("text")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

pub fn extract_universal_reply(json_val: &Value) -> Option<String> {
    if let Some(choices) = json_val.get("choices").and_then(|c| c.as_array()) {
        if let Some(first) = choices.first() {
            if let Some(content) = first.pointer("/message/content") {
                let text = extract_text_from_content(content);
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
            if let Some(text) = first.get("text").and_then(|t| t.as_str()) {
                if !text.trim().is_empty() {
                    return Some(text.to_string());
                }
            }
        }
    }

    if let Some(output_arr) = json_val.get("output").and_then(|o| o.as_array()) {
        for item in output_arr {
            if let Some(content) = item.get("content") {
                let text = extract_text_from_content(content);
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
    }

    if let Some(content) = json_val.get("content") {
        let text = extract_text_from_content(content);
        if !text.trim().is_empty() {
            return Some(text);
        }
    }

    if let Some(candidates) = json_val.get("candidates").and_then(|c| c.as_array()) {
        if let Some(first) = candidates.first() {
            if let Some(parts) = first.pointer("/content/parts") {
                let text = extract_text_from_content(parts);
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
    }

    if let Some(t) = json_val.get("output_text").and_then(|t| t.as_str()) {
        if !t.trim().is_empty() {
            return Some(t.to_string());
        }
    }

    if let Some(msg) = json_val.get("message") {
        if let Some(content) = msg.get("content") {
            let text = extract_text_from_content(content);
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }

    if let Some(t) = json_val.get("response").and_then(|t| t.as_str()) {
        if !t.trim().is_empty() {
            return Some(t.to_string());
        }
    }

    for key in ["output", "reply", "text", "result"] {
        if let Some(t) = json_val.get(key).and_then(|v| v.as_str()) {
            if !t.trim().is_empty() {
                return Some(t.to_string());
            }
        }
    }

    None
}

pub fn send_chat_request(
    raw_url: &str,
    api_key: &str,
    model: &str,
    messages: &[Message],
    format_hint: &EndpointFormat,
) -> Result<String, String> {
    let url = raw_url.trim();
    if url.is_empty() {
        return Err("API Endpoint URL is empty.".to_string());
    }

    let format = detect_format(url, format_hint);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let mut system_prompts = Vec::new();
    let mut chat_turns = Vec::new();
    for m in messages {
        let txt = extract_text_from_content(&m.content);
        if m.role == "system" {
            if !txt.starts_with("⚠️") && !txt.trim().is_empty() {
                system_prompts.push(txt);
            }
        } else {
            chat_turns.push(m);
        }
    }
    let combined_system = system_prompts.join("\n\n");

    let mut final_url = url.to_string();
    let mut req_builder = match format {
        EndpointFormat::Auto | EndpointFormat::OpenAIChat => {
            let mut clean_msgs = Vec::new();
            if !combined_system.is_empty() {
                clean_msgs.push(json!({ "role": "system", "content": combined_system }));
            }
            for m in &chat_turns {
                clean_msgs.push(json!({ "role": m.role, "content": m.content }));
            }
            let body = json!({ "model": model.trim(), "messages": clean_msgs });
            let mut rb = client.post(&final_url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }
        EndpointFormat::OpenAIResponses => {
            let mut input_msgs = Vec::new();
            for m in &chat_turns {
                input_msgs.push(json!({ "role": m.role, "content": m.content }));
            }
            let body = json!({
                "model": model.trim(),
                "instructions": combined_system,
                "input": input_msgs
            });
            let mut rb = client.post(&final_url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }
        EndpointFormat::Anthropic => {
            let mut anthropic_msgs = Vec::new();
            for m in &chat_turns {
                let role = if m.role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                let content_val = match &m.content {
                    Value::Array(arr) => {
                        let mut converted_blocks = Vec::new();
                        for block in arr {
                            if let Some(url_str) =
                                block.pointer("/image_url/url").and_then(|u| u.as_str())
                            {
                                if let Some((meta, b64)) = url_str.split_once(";base64,") {
                                    let media_type =
                                        meta.strip_prefix("data:").unwrap_or("image/png");
                                    converted_blocks.push(json!({
                                        "type": "image",
                                        "source": {
                                            "type": "base64",
                                            "media_type": media_type,
                                            "data": b64
                                        }
                                    }));
                                    continue;
                                }
                            }
                            converted_blocks.push(block.clone());
                        }
                        Value::Array(converted_blocks)
                    }
                    other => other.clone(),
                };
                anthropic_msgs.push(json!({ "role": role, "content": content_val }));
            }
            let body = json!({
                "model": model.trim(),
                "max_tokens": 4096,
                "system": combined_system,
                "messages": anthropic_msgs
            });
            let mut rb = client
                .post(&final_url)
                .json(&body)
                .header("anthropic-version", "2023-06-01");
            if !api_key.trim().is_empty() {
                rb = rb.header("x-api-key", api_key.trim());
            }
            rb
        }
        EndpointFormat::Gemini => {
            if !final_url.contains(":generateContent") {
                let base = final_url.trim_end_matches('/');
                final_url = format!("{}/v1beta/models/{}:generateContent", base, model.trim());
            }
            let mut contents = Vec::new();
            for m in &chat_turns {
                let role = if m.role == "assistant" {
                    "model"
                } else {
                    "user"
                };
                let parts = match &m.content {
                    Value::String(s) => json!([{ "text": s }]),
                    Value::Array(arr) => {
                        let mapped: Vec<Value> = arr
                            .iter()
                            .filter_map(|item| match item.get("type")?.as_str()? {
                                "text" => Some(json!({ "text": item.get("text")?.as_str()? })),
                                "image_url" => {
                                    let data_url = item.pointer("/image_url/url")?.as_str()?;
                                    let (meta, b64) = data_url.split_once(",")?;
                                    let mime =
                                        meta.strip_prefix("data:")?.strip_suffix(";base64")?;
                                    Some(json!({
                                        "inline_data": {
                                            "mime_type": mime,
                                            "data": b64
                                        }
                                    }))
                                }
                                _ => None,
                            })
                            .collect();
                        Value::Array(mapped)
                    }
                    _ => json!([{ "text": extract_text_from_content(&m.content) }]),
                };
                contents.push(json!({ "role": role, "parts": parts }));
            }
            let body = json!({
                "systemInstruction": { "parts": [{ "text": combined_system }] },
                "contents": contents
            });
            let mut rb = client.post(&final_url).json(&body);
            if !api_key.trim().is_empty() && !final_url.contains("key=") {
                rb = rb.header("x-goog-api-key", api_key.trim());
            }
            rb
        }
        EndpointFormat::OllamaNative => {
            let body = if final_url.ends_with("/api/generate") {
                let prompt_text = chat_turns
                    .iter()
                    .map(|m| format!("{}: {}", m.role, extract_text_from_content(&m.content)))
                    .collect::<Vec<_>>()
                    .join("\n");
                json!({
                    "model": model.trim(),
                    "prompt": prompt_text,
                    "system": combined_system,
                    "stream": false
                })
            } else {
                let mut clean_msgs = Vec::new();
                if !combined_system.is_empty() {
                    clean_msgs.push(json!({ "role": "system", "content": combined_system }));
                }
                for m in &chat_turns {
                    clean_msgs.push(json!({ "role": m.role, "content": m.content }));
                }
                json!({
                    "model": model.trim(),
                    "messages": clean_msgs,
                    "stream": false
                })
            };
            let mut rb = client.post(&final_url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }
        EndpointFormat::Cohere => {
            let latest_msg = chat_turns
                .last()
                .map(|m| extract_text_from_content(&m.content))
                .unwrap_or_default();

            let mut history = Vec::new();
            if chat_turns.len() > 1 {
                for m in &chat_turns[..chat_turns.len() - 1] {
                    let role = if m.role == "assistant" {
                        "CHATBOT"
                    } else {
                        "USER"
                    };
                    history.push(json!({
                        "role": role,
                        "message": extract_text_from_content(&m.content)
                    }));
                }
            }

            let body = json!({
                "model": model.trim(),
                "message": latest_msg,
                "preamble": combined_system,
                "chat_history": history
            });
            let mut rb = client.post(&final_url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }
    };

    if final_url.contains("openrouter.ai") {
        req_builder = req_builder
            .header("HTTP-Referer", "https://custard.local")
            .header("X-Title", "Custard");
    }

    let response = req_builder
        .send()
        .map_err(|e| format!("Network error: {}", e))?;
    let status = response.status();
    let raw_text = response
        .text()
        .map_err(|e| format!("Failed reading response: {}", e))?;

    if !status.is_success() {
        let error_msg = if let Ok(json_val) = serde_json::from_str::<Value>(&raw_text) {
            if let Some(msg) = json_val.pointer("/error/message").and_then(|v| v.as_str()) {
                msg.to_string()
            } else {
                raw_text
            }
        } else {
            raw_text
        };
        return Err(format!("HTTP {} — {}", status.as_u16(), error_msg));
    }

    let parsed: Value =
        serde_json::from_str(&raw_text).map_err(|e| format!("Invalid JSON from server: {}", e))?;
    extract_universal_reply(&parsed).ok_or_else(|| "Unrecognized response schema".to_string())
}

// ==========================================
// 5. SHELL, GIT & CODE OUTLINE HELPERS
// ==========================================

pub fn run_shell_blocking(cmd_str: &str) -> String {
    let output = if cfg!(target_os = "windows") {
        StdCommand::new("cmd").args(["/C", cmd_str]).output()
    } else {
        StdCommand::new("sh").args(["-c", cmd_str]).output()
    };

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let mut combined = String::new();
            if !stdout.is_empty() {
                combined.push_str(&stdout);
            }
            if !stderr.is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&stderr);
            }
            if combined.trim().is_empty() {
                format!("$ {}\n[Exit code: {:?}]\n", cmd_str, out.status.code())
            } else {
                format!("$ {}\n{}\n", cmd_str, combined.trim_end())
            }
        }
        Err(e) => format!("$ {}\n[Execution Error: {}]\n", cmd_str, e),
    }
}

pub fn spawn_shell_command(cmd_str: String, sender: app::Sender<AppEvent>) {
    thread::spawn(move || {
        let result_text = run_shell_blocking(&cmd_str);
        sender.send(AppEvent::TerminalOutput(result_text));
    });
}

pub fn run_git_command(args: &[&str]) -> String {
    match StdCommand::new("git").args(args).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !stdout.is_empty() {
                stdout.to_string()
            } else {
                stderr.to_string()
            }
        }
        Err(e) => format!("Git execution error: {}", e),
    }
}

pub fn find_functions_in_code(source_code: &str) -> Vec<String> {
    let mut symbols = Vec::new();
    for (idx, line) in source_code.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("fn ")
            || trimmed.starts_with("pub fn ")
            || trimmed.starts_with("async fn ")
            || trimmed.starts_with("pub async fn ")
            || trimmed.starts_with("def ")
            || trimmed.starts_with("function ")
        {
            symbols.push(format!("Line {}: {}", idx + 1, trimmed));
        }
    }
    if symbols.is_empty() {
        symbols.push("No functions detected in current buffer.".to_string());
    }
    symbols
}

// ==========================================
// 6. ASYNC LSP CLIENT & DIAGNOSTICS
// ==========================================

pub fn default_lsp_command(language_id: &str) -> &'static str {
    match language_id {
        "rust" => "rust-analyzer",
        "python" => "pyright-langserver --stdio",
        "typescript" | "javascript" => "typescript-language-server --stdio",
        "go" => "gopls",
        "c" | "cpp" => "clangd",
        "zig" => "zls",
        _ => "rust-analyzer",
    }
}

#[derive(Clone)]
pub struct LspWriter {
    tx: mpsc::UnboundedSender<Value>,
}

impl LspWriter {
    pub fn spawn(mut stdin: tokio::process::ChildStdin) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();

        tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                let msg_str = msg.to_string();
                let payload = format!("Content-Length: {}\r\n\r\n{}", msg_str.len(), msg_str);

                if stdin.write_all(payload.as_bytes()).await.is_err()
                    || stdin.flush().await.is_err()
                {
                    break;
                }
            }
        });

        Self { tx }
    }

    pub fn send(&self, msg: Value) -> Result<()> {
        self.tx.send(msg)?;
        Ok(())
    }
}

pub struct LspClient {
    pub server_name: String,
    pub language_id: String,
    child: Option<Child>,
    writer: Option<LspWriter>,
    next_id: Arc<AtomicU64>,
    opened_uris: Arc<Mutex<HashSet<String>>>,
}

impl LspClient {
    pub fn new() -> Self {
        Self {
            server_name: "Disconnected".to_string(),
            language_id: "plaintext".to_string(),
            child: None,
            writer: None,
            next_id: Arc::new(AtomicU64::new(1)),
            opened_uris: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub async fn init_workspace(
        &mut self,
        lsp_cmd: &str,
        language_id: &str,
        workspace_dir: &str,
        diag_tx: mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) -> Result<()> {
        if let Some(ref writer) = self.writer {
            let shutdown_id = self.next_id.fetch_add(1, Ordering::SeqCst);
            let _ = writer.send(json!({
                "jsonrpc": "2.0",
                "id": shutdown_id,
                "method": "shutdown",
                "params": null
            }));
            let _ = writer.send(json!({
                "jsonrpc": "2.0",
                "method": "exit",
                "params": null
            }));
        }

        if let Some(mut old_child) = self.child.take() {
            tokio::select! {
                _ = old_child.wait() => {}
                _ = tokio::time::sleep(Duration::from_millis(150)) => {
                    let _ = old_child.kill().await;
                }
            }
        }

        if let Ok(mut opened) = self.opened_uris.lock() {
            opened.clear();
        }

        let tokens = parse_cli_tokens(lsp_cmd);
        let program = tokens
            .first()
            .cloned()
            .ok_or_else(|| anyhow!("Empty LSP command provided"))?;
        let args: Vec<String> = tokens.into_iter().skip(1).collect();

        let mut child = TokioCommand::new(&program)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                self.server_name = format!("Failed to launch {}", program);
                anyhow!("Failed to spawn '{}': {}", lsp_cmd, e)
            })?;

        self.server_name = lsp_cmd.to_string();
        self.language_id = language_id.to_string();
        let active_lang = language_id.to_string();

        let stdin = child.stdin.take().expect("Failed to open LSP stdin");
        let stdout = child.stdout.take().expect("Failed to open LSP stdout");
        self.child = Some(child);

        let writer = LspWriter::spawn(stdin);
        self.writer = Some(writer.clone());

        let root_uri = get_file_uri(workspace_dir);
        let init_id = self.next_id.fetch_add(1, Ordering::SeqCst);

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": init_id,
            "method": "initialize",
            "params": {
                "processId": std::process::id(),
                "rootUri": root_uri,
                "workspaceFolders": [{
                    "uri": &root_uri,
                    "name": "workspace"
                }],
                "capabilities": {
                    "workspace": { "workspaceFolders": true },
                    "textDocument": {
                        "synchronization": { "dynamicRegistration": false },
                        "publishDiagnostics": { "relatedInformation": true }
                    }
                }
            }
        });
        writer.send(init_req)?;

        let mut reader = BufReader::new(stdout);
        let init_future = async {
            loop {
                let msg = read_lsp_message(&mut reader).await?;
                if let Ok(json) = serde_json::from_slice::<Value>(&msg) {
                    if json.get("id").and_then(|id| id.as_u64()) == Some(init_id) {
                        break;
                    }
                }
            }
            Ok::<(), anyhow::Error>(())
        };

        tokio::time::timeout(Duration::from_secs(6), init_future)
            .await
            .map_err(|_| anyhow!("LSP initialization timed out"))??;

        writer.send(json!({
            "jsonrpc": "2.0",
            "method": "initialized",
            "params": {}
        }))?;

        let workspace_path = PathBuf::from(workspace_dir);
        let target_lang = active_lang.clone();
        let writer_clone = writer.clone();
        let opened_uris_clone = Arc::clone(&self.opened_uris);

        tokio::spawn(async move {
            let walker = ignore::WalkBuilder::new(&workspace_path)
                .hidden(true)
                .git_ignore(true)
                .build();

            for entry in walker.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let path_str = path.to_string_lossy();
                    if path_str.contains("/target/")
                        || path_str.contains("/node_modules/")
                        || path_str.contains("/.git/")
                    {
                        continue;
                    }

                    if get_language_id(&path_str) == target_lang {
                        if let Ok(content) = fs::read_to_string(path) {
                            let file_uri = get_file_uri(&path_str);
                            let did_open_req = json!({
                                "jsonrpc": "2.0",
                                "method": "textDocument/didOpen",
                                "params": {
                                    "textDocument": {
                                        "uri": file_uri.clone(),
                                        "languageId": target_lang,
                                        "version": 1,
                                        "text": content
                                    }
                                }
                            });
                            if writer_clone.send(did_open_req).is_ok() {
                                if let Ok(mut opened) = opened_uris_clone.lock() {
                                    opened.insert(file_uri);
                                }
                            }
                        }
                    }
                }
            }
        });

        tokio::spawn(async move {
            while let Ok(body) = read_lsp_message(&mut reader).await {
                if let Ok(json) = serde_json::from_slice::<Value>(&body) {
                    if json.get("method").and_then(|m| m.as_str())
                        == Some("textDocument/publishDiagnostics")
                    {
                        if let Some(uri_str) = json.pointer("/params/uri").and_then(|u| u.as_str())
                        {
                            if let Some(diags_array) = json
                                .pointer("/params/diagnostics")
                                .and_then(|d| d.as_array())
                            {
                                let parsed_diags: Vec<Diagnostic> = diags_array
                                    .iter()
                                    .map(|d| {
                                        let line = d
                                            .pointer("/range/start/line")
                                            .and_then(|l| l.as_u64())
                                            .unwrap_or(0)
                                            as usize
                                            + 1;
                                        let message = d
                                            .get("message")
                                            .and_then(|m| m.as_str())
                                            .unwrap_or("Unknown diagnostic")
                                            .to_string();
                                        let severity = d
                                            .get("severity")
                                            .and_then(|s| s.as_u64())
                                            .map(|n| n as u8);
                                        Diagnostic {
                                            line,
                                            message,
                                            severity,
                                        }
                                    })
                                    .collect();

                                let _ = diag_tx.send((uri_str.to_string(), parsed_diags));
                            }
                        }
                    }
                }
            }
        });

        Ok(())
    }

    pub fn open_file(&mut self, filename: &str, text: &str) -> Result<()> {
        let uri = get_file_uri(filename);
        if let Ok(mut opened) = self.opened_uris.lock() {
            if opened.contains(&uri) {
                return self.notify_change(filename, 1, text);
            }
            opened.insert(uri.clone());
        }

        if let Some(writer) = &self.writer {
            writer.send(json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": uri,
                        "languageId": get_language_id(filename),
                        "version": 1,
                        "text": text
                    }
                }
            }))?;
        }
        Ok(())
    }

    pub fn notify_change(&self, filename: &str, version: u32, text: &str) -> Result<()> {
        if let Some(writer) = &self.writer {
            writer.send(json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didChange",
                "params": {
                    "textDocument": {
                        "uri": get_file_uri(filename),
                        "version": version
                    },
                    "contentChanges": [{ "text": text }]
                }
            }))?;
        }
        Ok(())
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
        }
    }
}

impl Default for LspClient {
    fn default() -> Self {
        Self::new()
    }
}

pub fn detect_workspace_language(dir: &str) -> Option<&'static str> {
    let path = Path::new(dir);
    let mut ext_counts: HashMap<&'static str, usize> = HashMap::new();

    fn visit_dirs(dir: &Path, counts: &mut HashMap<&'static str, usize>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    if name.starts_with('.')
                        || name == "target"
                        || name == "node_modules"
                        || name == "build"
                    {
                        continue;
                    }
                    visit_dirs(&path, counts);
                } else if path.is_file() {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    let lang = get_language_id(&format!("f.{}", ext));
                    if lang != "plaintext" {
                        *counts.entry(lang).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    visit_dirs(path, &mut ext_counts);
    ext_counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(lang, _)| lang)
}

async fn read_lsp_message<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> Result<Vec<u8>> {
    let mut len = 0;
    loop {
        let mut header_line = String::new();
        if reader.read_line(&mut header_line).await? == 0 {
            return Err(anyhow!("LSP stream closed prematurely"));
        }
        let header_line = header_line.trim();
        if header_line.is_empty() {
            break;
        }
        if header_line.to_lowercase().starts_with("content-length:") {
            if let Some(len_str) = header_line.split(':').nth(1) {
                len = len_str.trim().parse::<usize>()?;
            }
        }
    }
    if len == 0 {
        return Err(anyhow!("Missing Content-Length header"));
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body).await?;
    Ok(body)
}

fn get_file_uri(filename: &str) -> String {
    let file_path = fs::canonicalize(filename)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(filename));
    url::Url::from_file_path(file_path)
        .map(|u| u.to_string())
        .unwrap_or_else(|_| format!("file://{}", filename))
}

pub fn get_language_id(filename: &str) -> &'static str {
    let path = Path::new(filename);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(filename)
        .to_lowercase();

    if file_name.ends_with("dockerfile") || file_name.starts_with("dockerfile.") {
        return "dockerfile";
    }
    if file_name == "makefile" || file_name.ends_with(".mk") {
        return "makefile";
    }
    let ext = file_name.rsplit('.').next().unwrap_or("");
    match ext {
        "rs" => "rust",
        "zig" => "zig",
        "c" => "c",
        "cpp" | "cxx" | "cc" | "h" | "hpp" => "cpp",
        "go" => "go",
        "py" | "pyw" => "python",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" => "javascript",
        _ => "plaintext",
    }
}

fn parse_cli_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for c in input.chars() {
        match c {
            '"' | '\'' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    tokens.push(current.clone());
                    current.clear();
                }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}
