// src/storage.rs
use crate::models::{Message, SavedData};
use std::fs;
use std::path::PathBuf;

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

// --- Multi-Chat Storage Functions ---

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
