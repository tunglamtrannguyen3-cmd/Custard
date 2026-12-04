// src/api.rs
use crate::models::{EndpointFormat, Message};
use serde_json::{json, Value};

fn detect_format(url: &str, configured: &EndpointFormat) -> EndpointFormat {
    if *configured != EndpointFormat::Auto {
        return configured.clone();
    }
    let lower = url.to_lowercase();
    if lower.contains("anthropic.com") || lower.ends_with("/v1/messages") {
        EndpointFormat::Anthropic
    } else if lower.contains("generativelanguage.googleapis.com")
        || lower.contains(":generatecontent")
    {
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

fn extract_text_from_content(val: &Value) -> String {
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

fn extract_universal_reply(json_val: &Value) -> Option<String> {
    // 1. OpenAI Chat Completions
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

    // 2. OpenAI Responses API
    if let Some(out_text) = json_val.get("output_text").and_then(|t| t.as_str()) {
        if !out_text.trim().is_empty() {
            return Some(out_text.to_string());
        }
    }
    if let Some(outputs) = json_val.get("output").and_then(|o| o.as_array()) {
        let mut collected = Vec::new();
        for item in outputs {
            if let Some(contents) = item.get("content").and_then(|c| c.as_array()) {
                for c in contents {
                    if let Some(t) = c.get("text").and_then(|t| t.as_str()) {
                        collected.push(t.to_string());
                    }
                }
            } else if let Some(t) = item.get("text").and_then(|t| t.as_str()) {
                collected.push(t.to_string());
            }
        }
        let joined = collected.join("\n");
        if !joined.trim().is_empty() {
            return Some(joined);
        }
    }

    // 3. Anthropic Messages API
    if let Some(contents) = json_val.get("content").and_then(|c| c.as_array()) {
        let joined = contents
            .iter()
            .filter_map(|c| c.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Some(joined);
        }
    }

    // 4. Google Gemini API
    if let Some(parts) = json_val
        .pointer("/candidates/0/content/parts")
        .and_then(|p| p.as_array())
    {
        let joined = parts
            .iter()
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Some(joined);
        }
    }

    // 5. Ollama Native / Cohere / Generic Fallbacks
    if let Some(t) = json_val
        .pointer("/message/content")
        .and_then(|t| t.as_str())
    {
        if !t.trim().is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(t) = json_val.get("response").and_then(|t| t.as_str()) {
        if !t.trim().is_empty() {
            return Some(t.to_string());
        }
    }

    for key in ["output", "content", "reply", "text", "result"] {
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
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let mut system_prompts = Vec::new();
    let mut chat_turns: Vec<&Message> = Vec::new();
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

    let mut req_builder = match format {
        EndpointFormat::Auto | EndpointFormat::OpenAIChat => {
            let mut clean_msgs = Vec::new();
            if !combined_system.is_empty() {
                clean_msgs.push(json!({ "role": "system", "content": combined_system }));
            }
            for m in chat_turns {
                clean_msgs.push(json!({
                    "role": m.role,
                    "content": m.content
                }));
            }

            let body = json!({
                "model": model.trim(),
                "messages": clean_msgs
            });

            let mut rb = client.post(url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }
        EndpointFormat::Anthropic => {
            let formatted_msgs: Vec<Value> = chat_turns
                .iter()
                .map(|m| {
                    let content = match &m.content {
                        Value::String(s) => json!(s),
                        Value::Array(arr) => {
                            let parts: Vec<Value> = arr
                                .iter()
                                .filter_map(|item| match item.get("type")?.as_str()? {
                                    "text" => Some(json!({
                                        "type": "text",
                                        "text": item.get("text")?.as_str()?
                                    })),
                                    "image_url" => {
                                        let data_url = item.pointer("/image_url/url")?.as_str()?;
                                        let (meta, b64) = data_url.split_once(",")?;
                                        let media_type =
                                            meta.strip_prefix("data:")?.strip_suffix(";base64")?;
                                        Some(json!({
                                            "type": "image",
                                            "source": {
                                                "type": "base64",
                                                "media_type": media_type,
                                                "data": b64
                                            }
                                        }))
                                    }
                                    _ => None,
                                })
                                .collect();
                            json!(parts)
                        }
                        other => other.clone(),
                    };
                    json!({ "role": m.role, "content": content })
                })
                .collect();

            let mut body = json!({
                "model": model.trim(),
                "max_tokens": 4096,
                "messages": formatted_msgs
            });
            if !combined_system.is_empty() {
                body["system"] = json!(combined_system);
            }

            let mut rb = client
                .post(url)
                .header("anthropic-version", "2023-06-01")
                .header("content-type", "application/json")
                .json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.header("x-api-key", api_key.trim());
            }
            rb
        }

        EndpointFormat::Gemini => {
            let target_url =
                if !url.contains(":generateContent") && !url.contains(":streamGenerateContent") {
                    let base = url.trim_end_matches('/');
                    if base.contains("/models/") {
                        format!("{}:generateContent", base)
                    } else {
                        format!("{}/v1beta/models/{}:generateContent", base, model.trim())
                    }
                } else {
                    url.to_string()
                };

            let contents: Vec<Value> = chat_turns
                .iter()
                .map(|m| {
                    let role = if m.role == "assistant" {
                        "model"
                    } else {
                        "user"
                    };
                    let parts: Vec<Value> = match &m.content {
                        Value::String(s) => vec![json!({ "text": s })],
                        Value::Array(arr) => arr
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
                            .collect(),
                        _ => vec![],
                    };
                    json!({ "role": role, "parts": parts })
                })
                .collect();

            let mut body = json!({ "contents": contents });
            if !combined_system.is_empty() {
                body["systemInstruction"] = json!({
                    "parts": [{ "text": combined_system }]
                });
            }

            let mut rb = client.post(&target_url).json(&body);
            if !api_key.trim().is_empty() && !target_url.contains("key=") {
                rb = rb.header("x-goog-api-key", api_key.trim());
            }
            rb
        }

        EndpointFormat::OpenAIResponses => {
            let input_items: Vec<Value> = chat_turns
                .iter()
                .map(|m| {
                    let content = match &m.content {
                        Value::String(s) => json!(s),
                        Value::Array(arr) => {
                            let parts: Vec<Value> = arr
                                .iter()
                                .filter_map(|item| match item.get("type")?.as_str()? {
                                    "text" => Some(json!({
                                        "type": "input_text",
                                        "text": item.get("text")?.as_str()?
                                    })),
                                    "image_url" => Some(json!({
                                        "type": "input_image",
                                        "image_url": item.pointer("/image_url/url")?.as_str()?
                                    })),
                                    _ => None,
                                })
                                .collect();
                            json!(parts)
                        }
                        other => other.clone(),
                    };
                    json!({ "role": m.role, "content": content })
                })
                .collect();

            let mut body = json!({
                "model": model.trim(),
                "input": input_items
            });
            if !combined_system.is_empty() {
                body["instructions"] = json!(combined_system);
            }

            let mut rb = client.post(url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.bearer_auth(api_key.trim());
            }
            rb
        }

        EndpointFormat::OllamaNative => {
            if url.ends_with("/api/generate") {
                let prompt = chat_turns
                    .iter()
                    .map(|m| format!("{}: {}", m.role, extract_text_from_content(&m.content)))
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut body = json!({
                    "model": model.trim(),
                    "prompt": prompt,
                    "stream": false
                });
                if !combined_system.is_empty() {
                    body["system"] = json!(combined_system);
                }
                client.post(url).json(&body)
            } else {
                let mut ollama_msgs = Vec::new();
                if !combined_system.is_empty() {
                    ollama_msgs.push(json!({ "role": "system", "content": combined_system }));
                }
                for m in chat_turns {
                    ollama_msgs.push(json!({
                        "role": m.role,
                        "content": extract_text_from_content(&m.content)
                    }));
                }
                let body = json!({
                    "model": model.trim(),
                    "messages": ollama_msgs,
                    "stream": false
                });
                client.post(url).json(&body)
            }
        }

        EndpointFormat::Cohere => {
            let mut message = String::new();
            let mut chat_history = Vec::new();
            for (i, m) in chat_turns.iter().enumerate() {
                let txt = extract_text_from_content(&m.content);
                if i == chat_turns.len() - 1 && m.role == "user" {
                    message = txt;
                } else {
                    let cohere_role = if m.role == "assistant" {
                        "CHATBOT"
                    } else {
                        "USER"
                    };
                    chat_history.push(json!({
                        "role": cohere_role,
                        "message": txt
                    }));
                }
            }
            if message.is_empty() && !chat_turns.is_empty() {
                message = extract_text_from_content(&chat_turns.last().unwrap().content);
            }

            let mut body = json!({
                "model": model.trim(),
                "message": message,
                "chat_history": chat_history
            });
            if !combined_system.is_empty() {
                body["preamble"] = json!(combined_system);
            }

            let mut rb = client.post(url).json(&body);
            if !api_key.trim().is_empty() {
                rb = rb.header("Authorization", format!("Bearer {}", api_key.trim()));
            }
            rb
        }
    };

    if url.contains("openrouter.ai") {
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
        .map_err(|e| format!("Failed reading response body: {}", e))?;

    if !status.is_success() {
        if let Ok(err_json) = serde_json::from_str::<Value>(&raw_text) {
            if let Some(msg) = err_json
                .pointer("/error/message")
                .and_then(|m| m.as_str())
                .or_else(|| err_json.get("message").and_then(|m| m.as_str()))
            {
                return Err(format!("HTTP {} — {}", status.as_u16(), msg));
            }
        }
        let preview: String = raw_text.chars().take(240).collect();
        return Err(format!("HTTP {} — {}", status.as_u16(), preview));
    }

    let parsed: Value = serde_json::from_str(&raw_text).map_err(|e| {
        format!(
            "Invalid JSON from server ({}): {}",
            e,
            raw_text.chars().take(160).collect::<String>()
        )
    })?;

    extract_universal_reply(&parsed).ok_or_else(|| {
        let preview: String = raw_text.chars().take(220).collect();
        format!("Unrecognized response schema: {}", preview)
    })
}
