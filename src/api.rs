use crate::models::{ChatRequest, ChatResponse, Message};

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
        .and_then(|r| r.json::<ChatResponse>());

    match res {
        Ok(data) => {
            if let Some(choice) = data.choices.first() {
                // Safely extract text from serde_json::Value content
                let text = match &choice.message.content {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Null => String::new(),
                    other => other.to_string(),
                };

                if text.trim().is_empty() {
                    Err("Received an empty response from the model.".to_string())
                } else {
                    Ok(text)
                }
            } else {
                Err("No response choices returned from API.".to_string())
            }
        }
        Err(e) => Err(format!("API request failed: {}", e)),
    }
}
