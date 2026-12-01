use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub enum EndpointFormat {
    #[default]
    Auto,
    OpenAIChat,      // /v1/chat/completions (OpenAI, OpenRouter, Groq, DeepSeek, LM Studio, vLLM)
    OpenAIResponses, // /v1/responses (OpenAI Responses API)
    Anthropic,       // /v1/messages (Claude)
    Gemini,          // /v1beta/models/{model}:generateContent
    OllamaNative,    // /api/chat or /api/generate
    Cohere,          // Cohere Chat API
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
    pub content: Value, // Supports both String and multimodal arrays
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
    #[serde(default)]
    pub endpoint_format: EndpointFormat,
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
            endpoint_format: EndpointFormat::Auto,
            system_prompt: prompt.clone(),
            messages: vec![Message {
                role: "system".to_owned(),
                content: Value::String(prompt),
            }],
        }
    }
}