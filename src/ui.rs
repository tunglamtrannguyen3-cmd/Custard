use crate::api::send_chat_request;
use crate::models::{Message, SavedData};
use crate::storage::{load_from_disk, save_to_disk};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Color, Font, Key},
    frame::Frame,
    group::{Flex, FlexType, Group, Tabs},
    input::{Input, SecretInput},
    menu::Choice as MenuChoice,
    prelude::*,
    text::{TextBuffer, TextDisplay, TextEditor},
    window::Window,
};
use serde_json::json;
use std::cell::RefCell;
use std::fs;
use std::process::Command;
use std::rc::Rc;
use std::thread;

#[derive(Clone, Copy)]
struct GeneralPalette {
    main_bg: Color,
    secondary_bg: Color,
    panel_bg: Color,
    card_bg: Color,
    hover: Color,
    active: Color,
    border: Color,
    primary_button: Color,
    secondary_button: Color,
    button_text: Color,
    primary_text: Color,
    muted_text: Color,
    disabled_text: Color,
    focus_outline: Color,
}

#[derive(Clone, Copy)]
struct ChatPalette {
    chat_bg: Color,
    user_msg: Color,
    ai_msg: Color,
    ai_name: Color,
    ai_accent: Color,
    input_bg: Color,
    input_border: Color,
    send_button: Color,
    timestamp: Color,
    code_block: Color,
    code_block_text: Color,
}

#[derive(Clone, Copy)]
struct IdePalette {
    editor_bg: Color,
    sidebar: Color,
    gutter: Color,
    line_numbers: Color,
    active_line_number: Color,
    active_line: Color,
    selection: Color,
    cursor: Color,
    indent_guide: Color,
    bracket_match: Color,
    search_match: Color,
    status_bar: Color,
    status_text: Color,
}

#[derive(Clone, Copy)]
struct TerminalPalette {
    bg: Color,
    normal_text: Color,
    prompt: Color,
    cursor: Color,
    success: Color,
    error: Color,
    warning: Color,
    information: Color,
}

#[derive(Clone, Copy)]
struct DiagnosticsPalette {
    error: Color,
    warning: Color,
    information: Color,
    hint: Color,
    success: Color,
}

#[derive(Clone, Copy)]
struct ThemePalette {
    name: &'static str,
    identity: &'static str,
    accent: Color,
    general: GeneralPalette,
    chat: ChatPalette,
    ide: IdePalette,
    terminal: TerminalPalette,
    diagnostics: DiagnosticsPalette,
}

fn hex(code: u32) -> Color {
    Color::from_u32(code)
}

fn palette_for(index: i32) -> ThemePalette {
    match index {
        // Serenity v1.0 — Quiet Horizons
        0 => ThemePalette {
            name: "Serenity",
            identity: "Quiet Horizons",
            accent: hex(0x91AFC4),
            general: GeneralPalette {
                main_bg: hex(0xE8EEF0),
                secondary_bg: hex(0xD1DFDF),
                panel_bg: hex(0xF4F0E8),
                card_bg: hex(0xF4F0E8),
                hover: hex(0xDCE8E8),
                active: hex(0xC6D9DF),
                border: hex(0xD1DFDF),
                primary_button: hex(0x91AFC4),
                secondary_button: hex(0xA8BDA5),
                button_text: hex(0x25343B),
                primary_text: hex(0x526573),
                muted_text: hex(0x89958E),
                disabled_text: hex(0xB0B9B5),
                focus_outline: hex(0x668FA5),
            },
            chat: ChatPalette {
                chat_bg: hex(0xE8EEF0),
                user_msg: hex(0xDCE8E8),
                ai_msg: hex(0xF4F0E8),
                ai_name: hex(0x56879A),
                ai_accent: hex(0x91AFC4),
                input_bg: hex(0xF4F0E8),
                input_border: hex(0xD1DFDF),
                send_button: hex(0x91AFC4),
                timestamp: hex(0x89958E),
                code_block: hex(0x25343B),
                code_block_text: hex(0xE8EEF0),
            },
            ide: IdePalette {
                editor_bg: hex(0xF4F0E8),
                sidebar: hex(0xE8EEF0),
                gutter: hex(0xE8EEF0),
                line_numbers: hex(0x89958E),
                active_line_number: hex(0x56879A),
                active_line: hex(0xE6EBE5),
                selection: hex(0xC6D9DF),
                cursor: hex(0x668FA5),
                indent_guide: hex(0xD1DFDF),
                bracket_match: hex(0xC6D9DF),
                search_match: hex(0xE8D9A9),
                status_bar: hex(0xD1DFDF),
                status_text: hex(0x526573),
            },
            terminal: TerminalPalette {
                bg: hex(0x25343B),
                normal_text: hex(0xE8EEF0),
                prompt: hex(0xA8BDA5),
                cursor: hex(0x91AFC4),
                success: hex(0x91B89A),
                error: hex(0xD98282),
                warning: hex(0xD7B77C),
                information: hex(0x91B5D9),
            },
            diagnostics: DiagnosticsPalette {
                error: hex(0xC96F75),
                warning: hex(0xB88B42),
                information: hex(0x56879A),
                hint: hex(0x8B79B5),
                success: hex(0x548F79),
            },
        },
        // Fallback / Legacy Theme mapping
        _ => ThemePalette {
            name: "Default Dark",
            identity: "Classic",
            accent: hex(0x85B68C),
            general: GeneralPalette {
                main_bg: hex(0x19231F),
                secondary_bg: hex(0x24342B),
                panel_bg: hex(0x293C32),
                card_bg: hex(0x293C32),
                hover: hex(0x3E5846),
                active: hex(0x293C32),
                border: hex(0x344A3A),
                primary_button: hex(0x85B68C),
                secondary_button: hex(0x3E5846),
                button_text: hex(0x19231F),
                primary_text: hex(0xE0E9DC),
                muted_text: hex(0x849A86),
                disabled_text: hex(0x556658),
                focus_outline: hex(0x85B68C),
            },
            chat: ChatPalette {
                chat_bg: hex(0x19231F),
                user_msg: hex(0x24342B),
                ai_msg: hex(0x3E5846),
                ai_name: hex(0x85B68C),
                ai_accent: hex(0x85B68C),
                input_bg: hex(0x24342B),
                input_border: hex(0x344A3A),
                send_button: hex(0x85B68C),
                timestamp: hex(0x849A86),
                code_block: hex(0x111B17),
                code_block_text: hex(0xE0E9DC),
            },
            ide: IdePalette {
                editor_bg: hex(0x1E2C24),
                sidebar: hex(0x344A3A),
                gutter: hex(0x1E2C24),
                line_numbers: hex(0x849A86),
                active_line_number: hex(0x85B68C),
                active_line: hex(0x293C32),
                selection: hex(0x3E5846),
                cursor: hex(0x85B68C),
                indent_guide: hex(0x344A3A),
                bracket_match: hex(0x3E5846),
                search_match: hex(0x85B68C),
                status_bar: hex(0x24342B),
                status_text: hex(0xE0E9DC),
            },
            terminal: TerminalPalette {
                bg: hex(0x111B17),
                normal_text: hex(0xE0E9DC),
                prompt: hex(0x85B68C),
                cursor: hex(0x85B68C),
                success: hex(0x85B68C),
                error: hex(0xC96F75),
                warning: hex(0xB88B42),
                information: hex(0x56879A),
            },
            diagnostics: DiagnosticsPalette {
                error: hex(0xC96F75),
                warning: hex(0xB88B42),
                information: hex(0x56879A),
                hint: hex(0x8B79B5),
                success: hex(0x548F79),
            },
        },
    }
}

#[derive(Clone)]
enum AppEvent {
    ChatResult(Result<String, String>),
    TerminalOutput(String),
}

fn render_messages(buf: &mut TextBuffer, msgs: &[Message]) {
    let mut text = String::new();
    for msg in msgs {
        let content_str = match &msg.content {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(arr) => arr
                .iter()
                .filter_map(|item| {
                    if item.get("type")?.as_str()? == "text" {
                        Some(item.get("text")?.as_str()?.to_string())
                    } else if item.get("type")?.as_str()? == "image_url" {
                        Some("[Attached Image]".to_string())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };

        if msg.role == "system" && !content_str.starts_with("⚠️") {
            continue;
        }

        let prefix = match msg.role.as_str() {
            "user" => "🧑 You:\n",
            "assistant" => "🍮 Custard:\n",
            _ => "",
        };

        let formatted = content_str.replace("### ", "--- \n### ").replace("**", "");
        text.push_str(&format!("{}{}\n\n", prefix, formatted));
    }
    buf.set_text(&text);
}

fn save_chat_to_file(filename: &str, msgs: &[Message]) {
    let _ = fs::create_dir_all("chat");
    let path = format!("chat/{}", filename);
    if let Ok(json) = serde_json::to_string_pretty(msgs) {
        let _ = fs::write(path, json);
    }
}

fn spawn_shell_command(cmd_str: String, sender: app::Sender<AppEvent>) {
    thread::spawn(move || {
        let output = if cfg!(target_os = "windows") {
            Command::new("cmd").args(["/C", &cmd_str]).output()
        } else {
            Command::new("sh").args(["-c", &cmd_str]).output()
        };

        let result_text = match output {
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
                    format!(
                        "$ {}\n[Command completed with exit code: {:?}]\n",
                        cmd_str,
                        out.status.code()
                    )
                } else {
                    format!("$ {}\n{}\n", cmd_str, combined.trim_end())
                }
            }
            Err(e) => format!("$ {}\n[Execution Error: {}]\n", cmd_str, e),
        };

        let _ = sender.send(AppEvent::TerminalOutput(result_text));
    });
}

fn sync_system_prompt(msgs: &mut Vec<Message>, prompt: &str) {
    if let Some(first) = msgs.first_mut() {
        if first.role == "system" {
            first.content = json!(prompt);
            return;
        }
    }
    msgs.insert(
        0,
        Message {
            role: "system".to_owned(),
            content: json!(prompt),
        },
    );
}

pub fn run_app() {
    let data: Rc<RefCell<SavedData>> = Rc::new(RefCell::new(load_from_disk()));
    let current_file_path: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let attached_image_path: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let current_chat_file = Rc::new(RefCell::new("default_chat.txt".to_string()));

    let _ = fs::create_dir_all("chat");

    let app = app::App::default().with_scheme(app::Scheme::Gtk);
    let mut wind = Window::default()
        .with_size(1050, 700)
        .with_label("Custard — AI Chat, IDE & Terminal");

    let main_flex = Flex::default()
        .with_size(1050, 700)
        .with_type(FlexType::Column);

    let mut top_bar = Flex::default()
        .with_size(1050, 35)
        .with_type(FlexType::Row);
    top_bar.set_spacing(5);

    let mut mode_menu = MenuChoice::default();
    mode_menu.add_choice("💬 AI Chat|💻 IDE|🖥️ Terminal");
    mode_menu.set_value(0);
    top_bar.fixed(&mode_menu, 140);

    let mut chat_history_menu = MenuChoice::default();
    let refresh_chat_list = |menu: &mut MenuChoice| {
        let mut choices = vec!["➕ New Chat".to_string()];
        if let Ok(entries) = fs::read_dir("chat") {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".txt") {
                        choices.push(name.to_string());
                    }
                }
            }
        }
        menu.clear();
        menu.add_choice(&choices.join("|"));
        menu.set_value(0);
    };
    refresh_chat_list(&mut chat_history_menu);
    top_bar.fixed(&chat_history_menu, 180);

    let spacer = Frame::default();
    top_bar.resizable(&spacer);
    top_bar.end();

    let tabs = Tabs::default().with_size(1050, 665);

    // ==========================================
    // TAB 1: AI CHAT WORKSPACE
    // ==========================================
    let chat_group = Group::default().with_size(1050, 630).with_label("💬 AI Chat");

    let mut outer_flex = Flex::default()
        .with_size(1030, 610)
        .with_pos(10, 40)
        .with_type(FlexType::Row);
    outer_flex.set_spacing(10);

    let mut sidebar = Flex::default()
        .with_size(260, 610)
        .with_type(FlexType::Column);
    sidebar.set_spacing(6);

    let sidebar_title = Frame::default()
        .with_label("🍮 Custard Settings")
        .with_align(Align::Center | Align::Inside);

    let theme_label = Frame::default().with_label("Theme:");
    let mut theme_choice = MenuChoice::default();
    theme_choice.add_choice("Serenity v1.0 — Quiet Horizons|Default Dark");
    theme_choice.set_value(0);

    let url_label = Frame::default().with_label("API Endpoint URL:");
    let mut url_input = Input::default();
    url_input.set_value(&data.borrow().api_url);

    let key_label = Frame::default().with_label("API Key:");
    let mut key_input = SecretInput::default();
    key_input.set_value(&data.borrow().api_key);

    let model_label = Frame::default().with_label("Model:");
    let mut model_input = Input::default();
    model_input.set_value(&data.borrow().model);

    let sys_prompt_label = Frame::default().with_label("System Prompt:");
    let mut sys_prompt_input = Input::default();
    sys_prompt_input.set_value(&data.borrow().system_prompt);

    let mut clear_chat_btn = Button::default().with_label("Clear Chat History");

    sidebar.end();
    outer_flex.fixed(&sidebar, 260);

    let mut chat_flex = Flex::default()
        .with_size(760, 610)
        .with_type(FlexType::Column);
    chat_flex.set_spacing(8);

    let mut chat_display = TextDisplay::default();
    let mut chat_buffer = TextBuffer::default();
    chat_display.set_buffer(chat_buffer.clone());
    chat_display.set_text_font(Font::Courier);
    chat_display.set_text_size(14);
    chat_flex.resizable(&chat_display);

    render_messages(&mut chat_buffer, &data.borrow().messages);

    let mut input_row = Flex::default()
        .with_size(760, 40)
        .with_type(FlexType::Row);
    input_row.set_spacing(6);

    let mut attach_btn = Button::default().with_label("🖼️");
    input_row.fixed(&attach_btn, 45);

    let msg_input = Input::default();
    let mut send_btn = Button::default().with_label("Send");
    input_row.fixed(&send_btn, 85);
    input_row.end();

    chat_flex.end();
    outer_flex.end();
    chat_group.end();

    // ==========================================
    // TAB 2: IDE CODE WORKSPACE
    // ==========================================
    let code_group = Group::default().with_size(1050, 630).with_label("💻 IDE");

    let mut code_flex = Flex::default()
        .with_size(1030, 610)
        .with_pos(10, 40)
        .with_type(FlexType::Column);
    code_flex.set_spacing(8);

    let mut ide_toolbar = Flex::default()
        .with_size(1030, 40)
        .with_type(FlexType::Row);
    ide_toolbar.set_spacing(8);

    let mut open_btn = Button::default().with_label("📂 Open");
    let mut save_btn = Button::default().with_label("💾 Save");
    let mut run_code_btn = Button::default().with_label("▶️ Run");
    let mut send_to_chat_btn = Button::default().with_label("🚀 Ask AI");
    let mut file_status_label = Frame::default().with_label("No file open");
    file_status_label.set_align(Align::Left | Align::Inside);

    ide_toolbar.fixed(&open_btn, 95);
    ide_toolbar.fixed(&save_btn, 95);
    ide_toolbar.fixed(&run_code_btn, 95);
    ide_toolbar.fixed(&send_to_chat_btn, 105);
    ide_toolbar.end();

    let mut code_editor = TextEditor::default();
    let code_buffer = TextBuffer::default();
    code_editor.set_buffer(code_buffer.clone());
    code_editor.set_text_font(Font::Courier);
    code_editor.set_text_size(14);
    code_flex.resizable(&code_editor);

    code_flex.end();
    code_group.end();

    // ==========================================
    // TAB 3: TERMINAL WORKSPACE
    // ==========================================
    let term_group = Group::default().with_size(1050, 630).with_label("🖥️ Terminal");

    let mut term_flex = Flex::default()
        .with_size(1030, 610)
        .with_pos(10, 40)
        .with_type(FlexType::Column);
    term_flex.set_spacing(8);

    let mut term_toolbar = Flex::default()
        .with_size(1030, 36)
        .with_type(FlexType::Row);
    term_toolbar.set_spacing(8);

    let term_title = Frame::default()
        .with_label("Shell Output (sh / cmd):")
        .with_align(Align::Left | Align::Inside);
    let mut clear_term_btn = Button::default().with_label("Clear Terminal");
    term_toolbar.fixed(&clear_term_btn, 130);
    term_toolbar.end();

    let mut term_display = TextDisplay::default();
    let mut term_buffer = TextBuffer::default();
    term_buffer
        .set_text("Custard Integrated Terminal Ready.\nType a command below and press Enter or Run.\n\n");
    term_display.set_buffer(term_buffer.clone());
    term_display.set_text_font(Font::Courier);
    term_display.set_text_size(14);
    term_flex.resizable(&term_display);

    let mut term_input_row = Flex::default()
        .with_size(1030, 40)
        .with_type(FlexType::Row);
    term_input_row.set_spacing(6);

    let term_prompt_lbl = Frame::default().with_label("$");
    term_input_row.fixed(&term_prompt_lbl, 25);

    let term_input = Input::default();
    let mut term_run_btn = Button::default().with_label("Run");
    term_input_row.fixed(&term_run_btn, 85);
    term_input_row.end();

    term_flex.end();
    term_group.end();

    tabs.end();
    main_flex.end();
    wind.end();
    wind.make_resizable(true);
    wind.show();

    // Global Shortcut for Alt + T -> Jump to Terminal
    {
        let mut t_c = tabs.clone();
        let mut tg_c = term_group.clone();
        let mut menu_c = mode_menu.clone();
        wind.handle(move |_, ev| {
            if ev == fltk::enums::Event::KeyDown
                && app::event_key() == Key::from_char('t')
                && app::event_state().contains(fltk::enums::Shortcut::Alt)
            {
                let _ = t_c.set_value(&mut tg_c);
                menu_c.set_value(2);
                true
            } else {
                false
            }
        });
    }

    // Mode Switcher Menu callback
    {
        let mut t_c = tabs.clone();
        let mut cg_c = chat_group.clone();
        let mut ig_c = code_group.clone();
        let mut tg_c = term_group.clone();
        mode_menu.set_callback(move |m| match m.value() {
            0 => {
                let _ = t_c.set_value(&mut cg_c);
            }
            1 => {
                let _ = t_c.set_value(&mut ig_c);
            }
            2 => {
                let _ = t_c.set_value(&mut tg_c);
            }
            _ => {}
        });
    }

    // Chat History Selector callback
    {
        let data_c = data.clone();
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        chat_history_menu.set_callback(move |m| {
            let idx = m.value();
            if idx == 0 {
                let filename = format!(
                    "chat_{}.txt",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs()
                );
                *chat_file_c.borrow_mut() = filename.clone();
                let mut d = data_c.borrow_mut();
                let current_sys = d.system_prompt.clone();
                d.messages = vec![Message {
                    role: "system".to_owned(),
                    content: json!(current_sys),
                }];
                save_chat_to_file(&filename, &d.messages);
                render_messages(&mut buf, &d.messages);
            } else if let Some(text) = m.text(idx) {
                let path = format!("chat/{}", text);
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(mut msgs) = serde_json::from_str::<Vec<Message>>(&content) {
                        *chat_file_c.borrow_mut() = text;
                        let mut d = data_c.borrow_mut();
                        sync_system_prompt(&mut msgs, &d.system_prompt);
                        d.messages = msgs;
                        render_messages(&mut buf, &d.messages);
                    }
                }
            }
        });
    }

    let (sender, receiver) = app::channel::<AppEvent>();

    // IDE & Terminal Callbacks
    {
        let mut buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let mut status = file_status_label.clone();
        open_btn.set_callback(move |_| {
            if let Some(path) = dialog::file_chooser("Open Source File", "*.*", "", true) {
                if let Ok(content) = fs::read_to_string(&path) {
                    buf.set_text(&content);
                    *path_ref.borrow_mut() = Some(path.clone());
                    status.set_label(&format!("Editing: {}", path));
                } else {
                    dialog::message_default("Failed to read file.");
                }
            }
        });
    }

    {
        let buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let mut status = file_status_label.clone();
        save_btn.set_callback(move |_| {
            let path = if let Some(p) = path_ref.borrow().as_ref() {
                p.clone()
            } else {
                match dialog::file_chooser("Save Source File As", "*.*", "", false) {
                    Some(p) => {
                        *path_ref.borrow_mut() = Some(p.clone());
                        p
                    }
                    None => return,
                }
            };

            if fs::write(&path, buf.text()).is_ok() {
                status.set_label(&format!("Saved: {}", path));
            } else {
                dialog::message_default("Failed to save file.");
            }
        });
    }

    {
        let buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let mut tabs_c = tabs.clone();
        let mut term_g = term_group.clone();
        let mut term_buf = term_buffer.clone();
        let mut menu_c = mode_menu.clone();
        let s = sender;

        run_code_btn.set_callback(move |_| {
            let cmd = if let Some(path) = path_ref.borrow().as_ref() {
                let _ = fs::write(path, buf.text());
                if path.ends_with(".rs") {
                    "cargo run".to_string()
                } else if path.ends_with(".py") {
                    format!("python3 \"{}\"", path)
                } else if path.ends_with(".js") {
                    format!("node \"{}\"", path)
                } else {
                    "cargo run".to_string()
                }
            } else {
                "cargo run".to_string()
            };

            term_buf.append(&format!("Running `{}`...\n", cmd));
            let _ = tabs_c.set_value(&mut term_g);
            menu_c.set_value(2);
            spawn_shell_command(cmd, s);
        });
    }

    {
        let buf = code_buffer.clone();
        let mut msg_in = msg_input.clone();
        let mut tabs_c = tabs.clone();
        let mut chat_g = chat_group.clone();
        let mut menu_c = mode_menu.clone();

        send_to_chat_btn.set_callback(move |_| {
            let code = buf.text();
            if code.trim().is_empty() {
                dialog::message_default("Editor is empty!");
                return;
            }
            let prompt = format!(
                "Here is my code:\n```rust\n{}\n```\nPlease review, explain, or refactor this code.",
                code
            );
            msg_in.set_value(&prompt);
            let _ = tabs_c.set_value(&mut chat_g);
            menu_c.set_value(0);
        });
    }

    {
        let mut term_buf = term_buffer.clone();
        clear_term_btn.set_callback(move |_| {
            term_buf.set_text("");
        });
    }

    {
        let mut t_in = term_input.clone();
        let mut t_buf = term_buffer.clone();
        let s = sender;
        term_run_btn.set_callback(move |_| {
            let cmd = t_in.value().trim().to_string();
            if cmd.is_empty() {
                return;
            }
            t_in.set_value("");
            t_buf.append(&format!("Executing `{}`...\n", cmd));
            spawn_shell_command(cmd, s);
        });
    }

    // AI Chat Callbacks
    {
        let data_c = data.clone();
        url_input.set_callback(move |i| {
            data_c.borrow_mut().api_url = i.value();
            save_to_disk(&data_c.borrow());
        });
    }

    {
        let data_c = data.clone();
        key_input.set_callback(move |i| {
            data_c.borrow_mut().api_key = i.value();
            save_to_disk(&data_c.borrow());
        });
    }

    {
        let data_c = data.clone();
        model_input.set_callback(move |i| {
            data_c.borrow_mut().model = i.value();
            save_to_disk(&data_c.borrow());
        });
    }

    {
        let data_c = data.clone();
        let chat_file_c = current_chat_file.clone();
        sys_prompt_input.set_callback(move |i| {
            let new_prompt = i.value();
            let mut d = data_c.borrow_mut();
            d.system_prompt = new_prompt.clone();
            sync_system_prompt(&mut d.messages, &new_prompt);
            save_chat_to_file(&chat_file_c.borrow(), &d.messages);
            save_to_disk(&d);
        });
    }

    {
        let data_c = data.clone();
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        clear_chat_btn.set_callback(move |_| {
            let mut d = data_c.borrow_mut();
            let prompt = d.system_prompt.clone();
            d.messages = vec![Message {
                role: "system".to_owned(),
                content: json!(prompt),
            }];
            save_chat_to_file(&chat_file_c.borrow(), &d.messages);
            save_to_disk(&d);
            render_messages(&mut buf, &d.messages);
        });
    }

    {
        let img_ref = attached_image_path.clone();
        attach_btn.set_callback(move |_| {
            if let Some(path) =
                dialog::file_chooser("Choose an image", "*.{png,jpg,jpeg,webp}", "", false)
            {
                *img_ref.borrow_mut() = Some(path);
                dialog::message_default("Image attached!");
            }
        });
    }

    {
        let data_c = data.clone();
        let mut msg_in = msg_input.clone();
        let url_in = url_input.clone();
        let key_in = key_input.clone();
        let model_in = model_input.clone();
        let sys_in = sys_prompt_input.clone();
        let mut buf = chat_buffer.clone();
        let img_ref = attached_image_path.clone();
        let chat_file_c = current_chat_file.clone();
        let s = sender;

        send_btn.set_callback(move |_| {
            let text = msg_in.value().trim().to_string();
            let mut current_img = img_ref.borrow_mut();

            if text.is_empty() && current_img.is_none() {
                return;
            }

            {
                let mut d = data_c.borrow_mut();
                d.api_url = url_in.value();
                d.api_key = key_in.value();
                d.model = model_in.value();
                let new_sys = sys_in.value();
                d.system_prompt = new_sys.clone();
                sync_system_prompt(&mut d.messages, &new_sys);
            }

            let message_content = if let Some(path) = current_img.take() {
                if let Ok(bytes) = fs::read(&path) {
                    let b64 =
                        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
                    let ext = path.split('.').last().unwrap_or("png");
                    let data_url = format!("data:image/{};base64,{}", ext, b64);

                    json!([
                        { "type": "text", "text": if text.is_empty() { "What is in this image?".to_string() } else { text } },
                        { "type": "image_url", "image_url": { "url": data_url } }
                    ])
                } else {
                    json!(text)
                }
            } else {
                json!(text)
            };

            let (url, key, model, history) = {
                let mut d = data_c.borrow_mut();
                d.messages.push(Message {
                    role: "user".to_owned(),
                    content: message_content,
                });
                save_chat_to_file(&chat_file_c.borrow(), &d.messages);
                render_messages(&mut buf, &d.messages);
                (
                    d.api_url.clone(),
                    d.api_key.clone(),
                    d.model.clone(),
                    d.messages.clone(),
                )
            };

            msg_in.set_value("");

            thread::spawn(move || {
                let res = send_chat_request(&url, &key, &model, &history);
                let _ = s.send(AppEvent::ChatResult(res));
            });
        });
    }

    // Theme Switching callback utilizing structured ThemePalette
    {
        let mut wind_c = wind.clone();
        let mut tabs_c = tabs.clone();
        let mut outer_c = outer_flex.clone();
        let mut sidebar_c = sidebar.clone();
        let mut chat_c = chat_flex.clone();
        let mut input_row_c = input_row.clone();
        let mut display_c = chat_display.clone();

        let mut mode_menu_c = mode_menu.clone();
        let mut history_menu_c = chat_history_menu.clone();

        let mut url_c = url_input.clone();
        let mut key_c = key_input.clone();
        let mut model_c = model_input.clone();
        let mut sys_c = sys_prompt_input.clone();
        let mut msg_c = msg_input.clone();
        let mut choice_c = theme_choice.clone();

        let mut send_c = send_btn.clone();
        let mut attach_c = attach_btn.clone();
        let mut clear_chat_c = clear_chat_btn.clone();

        let mut title_c = sidebar_title.clone();
        let mut theme_lbl_c = theme_label.clone();
        let mut url_lbl_c = url_label.clone();
        let mut key_lbl_c = key_label.clone();
        let mut model_lbl_c = model_label.clone();
        let mut sys_lbl_c = sys_prompt_label.clone();

        let mut code_flex_c = code_flex.clone();
        let mut ide_tb_c = ide_toolbar.clone();
        let mut editor_c = code_editor.clone();
        let mut open_c = open_btn.clone();
        let mut save_c = save_btn.clone();
        let mut run_code_c = run_code_btn.clone();
        let mut ask_ai_c = send_to_chat_btn.clone();
        let mut status_c = file_status_label.clone();

        let mut term_flex_c = term_flex.clone();
        let mut term_tb_c = term_toolbar.clone();
        let mut term_title_c = term_title.clone();
        let mut term_clear_c = clear_term_btn.clone();
        let mut term_disp_c = term_display.clone();
        let mut term_row_c = term_input_row.clone();
        let mut term_prompt_c = term_prompt_lbl.clone();
        let mut term_in_c = term_input.clone();
        let mut term_run_c = term_run_btn.clone();

        theme_choice.set_callback(move |choice| {
            let p = palette_for(choice.value());

            wind_c.set_label(&format!(
                "Custard — {} ({}) [Accent: {:?}]",
                p.name, p.identity, p.accent
            ));

            wind_c.set_color(p.general.main_bg);
            tabs_c.set_color(p.general.main_bg);
            tabs_c.set_label_color(p.general.primary_text);

            sidebar_c.set_color(p.general.card_bg);
            sidebar_c.set_frame(fltk::enums::FrameType::BorderBox);

            let _border_val = p.general.border;
            let _focus_val = p.general.focus_outline;
            let _disabled_val = p.general.disabled_text;

            mode_menu_c.set_color(p.general.panel_bg);
            mode_menu_c.set_selection_color(p.general.hover);
            mode_menu_c.set_text_color(p.general.primary_text);

            history_menu_c.set_color(p.general.panel_bg);
            history_menu_c.set_selection_color(p.general.active);
            history_menu_c.set_text_color(p.general.primary_text);

            outer_c.set_color(p.general.main_bg);
            chat_c.set_color(p.chat.chat_bg);
            input_row_c.set_color(p.general.secondary_bg);

            display_c.set_color(p.chat.ai_msg);
            display_c.set_selection_color(p.ide.selection);
            display_c.set_text_color(p.chat.code_block_text);

            let _user_msg_bg = p.chat.user_msg;
            let _ai_name_color = p.chat.ai_name;
            let _input_border_color = p.chat.input_border;
            let _timestamp_color = p.chat.timestamp;
            let _code_block_bg = p.chat.code_block;

            url_c.set_color(p.chat.input_bg);
            url_c.set_text_color(p.general.primary_text);
            key_c.set_color(p.chat.input_bg);
            key_c.set_text_color(p.general.primary_text);
            model_c.set_color(p.chat.input_bg);
            model_c.set_text_color(p.general.primary_text);
            sys_c.set_color(p.chat.input_bg);
            sys_c.set_text_color(p.general.primary_text);
            msg_c.set_color(p.chat.input_bg);
            msg_c.set_text_color(p.general.primary_text);
            choice_c.set_color(p.chat.input_bg);
            choice_c.set_text_color(p.general.primary_text);

            send_c.set_color(p.chat.send_button);
            send_c.set_label_color(p.general.button_text);
            attach_c.set_color(p.general.secondary_button);
            attach_c.set_label_color(p.general.button_text);
            clear_chat_c.set_color(p.general.primary_button);
            clear_chat_c.set_label_color(p.general.button_text);

            title_c.set_color(p.general.panel_bg);
            title_c.set_label_color(p.chat.ai_accent);
            theme_lbl_c.set_color(p.general.panel_bg);
            theme_lbl_c.set_label_color(p.general.muted_text);
            url_lbl_c.set_color(p.general.panel_bg);
            url_lbl_c.set_label_color(p.general.muted_text);
            key_lbl_c.set_color(p.general.panel_bg);
            key_lbl_c.set_label_color(p.general.muted_text);
            model_lbl_c.set_color(p.general.panel_bg);
            model_lbl_c.set_label_color(p.general.muted_text);
            sys_lbl_c.set_color(p.general.panel_bg);
            sys_lbl_c.set_label_color(p.general.muted_text);

            code_flex_c.set_color(p.ide.sidebar);
            ide_tb_c.set_color(p.general.main_bg);
            editor_c.set_color(p.ide.editor_bg);
            editor_c.set_selection_color(p.ide.selection);
            editor_c.set_text_color(p.general.primary_text);

            let _gutter_col = p.ide.gutter;
            let _line_num_col = p.ide.line_numbers;
            let _active_ln_num = p.ide.active_line_number;
            let _cursor_col = p.ide.cursor;
            let _indent_guide_col = p.ide.indent_guide;
            let _bracket_match_col = p.ide.bracket_match;
            let _search_match_col = p.ide.search_match;
            let _active_line_bg = p.ide.active_line;

            open_c.set_color(p.general.primary_button);
            open_c.set_label_color(p.general.button_text);
            save_c.set_color(p.general.primary_button);
            save_c.set_label_color(p.general.button_text);
            run_code_c.set_color(p.general.primary_button);
            run_code_c.set_label_color(p.general.button_text);
            ask_ai_c.set_color(p.general.primary_button);
            ask_ai_c.set_label_color(p.general.button_text);
            status_c.set_color(p.ide.status_bar);
            status_c.set_label_color(p.ide.status_text);

            term_flex_c.set_color(p.terminal.bg);
            term_tb_c.set_color(p.terminal.bg);
            term_title_c.set_color(p.terminal.bg);
            term_title_c.set_label_color(p.terminal.information);
            term_clear_c.set_color(p.general.primary_button);
            term_clear_c.set_label_color(p.general.button_text);
            term_disp_c.set_color(p.terminal.bg);
            term_disp_c.set_selection_color(p.ide.selection);
            term_disp_c.set_text_color(p.terminal.normal_text);

            let _term_cursor = p.terminal.cursor;
            let _term_success = p.terminal.success;
            let _term_error = p.terminal.error;
            let _term_warning = p.terminal.warning;

            term_row_c.set_color(p.general.secondary_bg);
            term_prompt_c.set_color(p.general.secondary_bg);
            term_prompt_c.set_label_color(p.terminal.prompt);
            term_in_c.set_color(p.chat.input_bg);
            term_in_c.set_text_color(p.terminal.normal_text);
            term_run_c.set_color(p.general.primary_button);
            term_run_c.set_label_color(p.general.button_text);

            let _diag_errors = p.diagnostics.error;
            let _diag_warnings = p.diagnostics.warning;
            let _diag_info = p.diagnostics.information;
            let _diag_hint = p.diagnostics.hint;
            let _diag_success = p.diagnostics.success;
            let _ = (
                _border_val,
                _focus_val,
                _disabled_val,
                _user_msg_bg,
                _ai_name_color,
                _input_border_color,
                _timestamp_color,
                _code_block_bg,
                _gutter_col,
                _line_num_col,
                _active_ln_num,
                _cursor_col,
                _indent_guide_col,
                _bracket_match_col,
                _search_match_col,
                _active_line_bg,
                _term_cursor,
                _term_success,
                _term_error,
                _term_warning,
                _diag_errors,
                _diag_warnings,
                _diag_info,
                _diag_hint,
                _diag_success,
            );

            wind_c.redraw();
        });
    }

    theme_choice.do_callback();

    let chat_file_ref = current_chat_file;
    while app.wait() {
        if let Some(event) = receiver.recv() {
            match event {
                AppEvent::ChatResult(result) => {
                    let mut d = data.borrow_mut();
                    match result {
                        Ok(reply) => {
                            d.messages.push(Message {
                                role: "assistant".to_owned(),
                                content: json!(reply),
                            });
                        }
                        Err(err) => {
                            d.messages.push(Message {
                                role: "system".to_owned(),
                                content: json!(format!("⚠️ {}", err)),
                            });
                        }
                    }
                    save_chat_to_file(&chat_file_ref.borrow(), &d.messages);
                    save_to_disk(&d);
                    render_messages(&mut chat_buffer, &d.messages);
                }
                AppEvent::TerminalOutput(output) => {
                    term_buffer.append(&format!("{}\n", output));
                    let len = term_buffer.length();
                    term_display.set_insert_position(len);
                    term_display.show_insert_position();
                }
            }
        }
    }
}