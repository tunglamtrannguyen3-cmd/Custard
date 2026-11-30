use crate::models::{ChatRequest, Message, UnifiedChatResponse};
use serde_json::Value;

pub fn send_chat_request(
    url: &str,
    api_key: &str,
    model: &str,
    messages: &[Message],
) -> Result<String, String> {
    let client = reqwest::blocking::Client::new();
    let body = ChatRequest {
        model: model.to_string(),
        messages: messages.to_vec(),
    };

    let res = client
        .post(url)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json::<UnifiedChatResponse>());

    match res {
        Ok(UnifiedChatResponse::V1(v1_data)) => {
            if let Some(choice) = v1_data.choices.first() {
                let text = match &choice.message.content {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                };

                if text.trim().is_empty() {
                    Err("Received an empty response from the v1 model.".to_string())
                } else {
                    Ok(text)
                }
            } else {
                Err("No response choices returned from v1 API.".to_string())
            }
        }
        Ok(UnifiedChatResponse::V2(v2_data)) => {
            let text = v2_data.output.or(v2_data.content).unwrap_or_default();

            if text.trim().is_empty() {
                Err("Received an empty response from the v2 model.".to_string())
            } else {
                Ok(text)
            }
        }
        Err(e) => Err(format!("API request failed: {}", e)),
    }
}