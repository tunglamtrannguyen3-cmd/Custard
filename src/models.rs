use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    pub role: String,
    pub content: Value, // Supports both String and multimodal arrays
}

#[derive(Serialize, Debug)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
}

// Unified v1 and v2 Response Models
#[derive(Deserialize, Debug)]
pub struct V1Message {
    pub content: Value,
}

#[derive(Deserialize, Debug)]
pub struct V1Choice {
    pub message: V1Message,
}

#[derive(Deserialize, Debug)]
pub struct V1ChatResponse {
    pub choices: Vec<V1Choice>,
}

#[derive(Deserialize, Debug)]
pub struct V2ChatResponse {
    pub output: Option<String>,
    pub content: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
pub enum UnifiedChatResponse {
    V1(V1ChatResponse),
    V2(V2ChatResponse),
}

pub const DEFAULT_SYSTEM_PROMPT: &str =
    "You are Custard, a lightweight AI assistant built in Rust.";

fn default_system_prompt() -> String {
    DEFAULT_SYSTEM_PROMPT.to_owned()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedData {
    pub api_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    pub messages: Vec<Message>,
}

impl Default for SavedData {
    fn default() -> Self {
        let prompt = default_system_prompt();
        Self {
            api_url: "https://api.openai.com/v1/chat/completions".to_owned(),
            api_key: String::new(),
            model: "gpt-4o-mini".to_owned(),
            system_prompt: prompt.clone(),
            messages: vec![Message {
                role: "system".to_owned(),
                content: Value::String(prompt),
            }],
        }
    }
}