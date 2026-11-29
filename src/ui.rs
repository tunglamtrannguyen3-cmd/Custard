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
struct ThemePalette {
    bg: Color,
    bg_secondary: Color,
    ai_panel: Color,
    ai_message: Color,
    ai_accent: Color,
    terminal_bg: Color,
    terminal_text: Color,
    menu_bg: Color,
    menu_hover: Color,
    ide_editor: Color,
    ide_sidebar: Color,
    selection: Color,
    active_line: Color,
    text: Color,
    muted: Color,
    button: Color,
    button_text: Color,
}

fn hex(code: u32) -> Color {
    Color::from_u32(code)
}

fn palette_for(index: i32) -> ThemePalette {
    match index {
        0 => ThemePalette {
            bg: hex(0xF8F1E9),
            bg_secondary: hex(0xEDE1D6),
            ai_panel: hex(0xF0E5EC),
            ai_message: hex(0xDDBDCE),
            ai_accent: hex(0xC66C77),
            terminal_bg: hex(0x29252C),
            terminal_text: hex(0xF2E9E0),
            menu_bg: hex(0xF2E5DB),
            menu_hover: hex(0xE8CEDA),
            ide_editor: hex(0xFFF9F2),
            ide_sidebar: hex(0xE9D7CF),
            selection: hex(0xE8CEDA),
            active_line: hex(0xF5EAE5),
            text: hex(0x4D3F47),
            muted: hex(0xA99BA3),
            button: hex(0xC66C77),
            button_text: hex(0xFFF9F2),
        },
        1 => ThemePalette {
            bg: hex(0x191724),
            bg_secondary: hex(0x242033),
            ai_panel: hex(0x29243B),
            ai_message: hex(0x49375C),
            ai_accent: hex(0x9475C9),
            terminal_bg: hex(0x13111C),
            terminal_text: hex(0xE4D8F0),
            menu_bg: hex(0x29243A),
            menu_hover: hex(0x49375C),
            ide_editor: hex(0x211D30),
            ide_sidebar: hex(0x39304C),
            selection: hex(0x49375C),
            active_line: hex(0x2B2540),
            text: hex(0xE4D8F0),
            muted: hex(0x9589A7),
            button: hex(0x9475C9),
            button_text: hex(0x191724),
        },
        2 => ThemePalette {
            bg: hex(0x20171D),
            bg_secondary: hex(0x302027),
            ai_panel: hex(0x38232D),
            ai_message: hex(0x613440),
            ai_accent: hex(0xB95D68),
            terminal_bg: hex(0x171116),
            terminal_text: hex(0xF0DFE3),
            menu_bg: hex(0x302028),
            menu_hover: hex(0x613440),
            ide_editor: hex(0x261B23),
            ide_sidebar: hex(0x412832),
            selection: hex(0x613440),
            active_line: hex(0x33212C),
            text: hex(0xF0DFE3),
            muted: hex(0x9E8791),
            button: hex(0xB95D68),
            button_text: hex(0x20171D),
        },
        3 => ThemePalette {
            bg: hex(0x171D2C),
            bg_secondary: hex(0x222C40),
            ai_panel: hex(0x252F45),
            ai_message: hex(0x384C69),
            ai_accent: hex(0x91B5D9),
            terminal_bg: hex(0x101725),
            terminal_text: hex(0xDDE7F4),
            menu_bg: hex(0x253047),
            menu_hover: hex(0x384C69),
            ide_editor: hex(0x1D2739),
            ide_sidebar: hex(0x34425A),
            selection: hex(0x384C69),
            active_line: hex(0x26344A),
            text: hex(0xDDE7F4),
            muted: hex(0x8595AD),
            button: hex(0x91B5D9),
            button_text: hex(0x171D2C),
        },
        4 => ThemePalette {
            bg: hex(0xEDEFE4),
            bg_secondary: hex(0xDDE5D2),
            ai_panel: hex(0xE2EBDD),
            ai_message: hex(0xC6D9C2),
            ai_accent: hex(0x719B70),
            terminal_bg: hex(0x19251D),
            terminal_text: hex(0xE3E8D7),
            menu_bg: hex(0xE0E8D9),
            menu_hover: hex(0xC6D9C2),
            ide_editor: hex(0xF5F6EC),
            ide_sidebar: hex(0xD6E2D1),
            selection: hex(0xC6D9C2),
            active_line: hex(0xE6EDDE),
            text: hex(0x354236),
            muted: hex(0x819783),
            button: hex(0x719B70),
            button_text: hex(0xF5F6EC),
        },
        5 => ThemePalette {
            bg: hex(0xF1F2E7),
            bg_secondary: hex(0xE3E8D7),
            ai_panel: hex(0xE3EBDC),
            ai_message: hex(0xC7D8C1),
            ai_accent: hex(0x83A77B),
            terminal_bg: hex(0x202A23),
            terminal_text: hex(0xE6EBDD),
            menu_bg: hex(0xE4EADB),
            menu_hover: hex(0xC7D8C1),
            ide_editor: hex(0xF8F8EF),
            ide_sidebar: hex(0xDFE8D9),
            selection: hex(0xC7D8C1),
            active_line: hex(0xEAF0E4),
            text: hex(0x38483B),
            muted: hex(0x819D83),
            button: hex(0x83A77B),
            button_text: hex(0xF8F8EF),
        },
        6 => ThemePalette {
            bg: hex(0xF8F0DE),
            bg_secondary: hex(0xEFE1C5),
            ai_panel: hex(0xF1E4CE),
            ai_message: hex(0xE6CFA6),
            ai_accent: hex(0xC99B5C),
            terminal_bg: hex(0x29251D),
            terminal_text: hex(0xF1E4CE),
            menu_bg: hex(0xF0E2C9),
            menu_hover: hex(0xE6CFA6),
            ide_editor: hex(0xFFF9EC),
            ide_sidebar: hex(0xEDE0C8),
            selection: hex(0xE6CFA6),
            active_line: hex(0xF5EAD5),
            text: hex(0x4D3F2E),
            muted: hex(0xA99B83),
            button: hex(0xC99B5C),
            button_text: hex(0xFFF9EC),
        },
        7 => ThemePalette {
            bg: hex(0x172528),
            bg_secondary: hex(0x20373A),
            ai_panel: hex(0x254044),
            ai_message: hex(0x35605F),
            ai_accent: hex(0xD18A57),
            terminal_bg: hex(0x101C20),
            terminal_text: hex(0xD9E9DF),
            menu_bg: hex(0x244044),
            menu_hover: hex(0x35605F),
            ide_editor: hex(0x1C3033),
            ide_sidebar: hex(0x304B4E),
            selection: hex(0x35605F),
            active_line: hex(0x294347),
            text: hex(0xD9E9DF),
            muted: hex(0x849D9A),
            button: hex(0xD18A57),
            button_text: hex(0x172528),
        },
        8 => ThemePalette {
            bg: hex(0xEDF5F5),
            bg_secondary: hex(0xDCEBED),
            ai_panel: hex(0xE0EDF1),
            ai_message: hex(0xC4DDE4),
            ai_accent: hex(0x6F9EAE),
            terminal_bg: hex(0x19262B),
            terminal_text: hex(0xE7F0EE),
            menu_bg: hex(0xE2EFF0),
            menu_hover: hex(0xC4DDE4),
            ide_editor: hex(0xF7FBFA),
            ide_sidebar: hex(0xD8E8EA),
            selection: hex(0xC4DDE4),
            active_line: hex(0xE5F0F0),
            text: hex(0x2D434A),
            muted: hex(0x91B3A7),
            button: hex(0x6F9EAE),
            button_text: hex(0xF7FBFA),
        },
        _ => ThemePalette {
            bg: hex(0x19231F),
            bg_secondary: hex(0x24342B),
            ai_panel: hex(0x293C32),
            ai_message: hex(0x3E5846),
            ai_accent: hex(0x85B68C),
            terminal_bg: hex(0x111B17),
            terminal_text: hex(0xE0E9DC),
            menu_bg: hex(0x26392F),
            menu_hover: hex(0x3E5846),
            ide_editor: hex(0x1E2C24),
            ide_sidebar: hex(0x344A3A),
            selection: hex(0x3E5846),
            active_line: hex(0x293C32),
            text: hex(0xE0E9DC),
            muted: hex(0x849A86),
            button: hex(0x85B68C),
            button_text: hex(0x19231F),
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
                    format!("$ {}\n[Command completed with exit code: {:?}]\n", cmd_str, out.status.code())
                } else {
                    format!("$ {}\n{}\n", cmd_str, combined.trim_end())
                }
            }
            Err(e) => format!("$ {}\n[Execution Error: {}]\n", cmd_str, e),
        };

        let _ = sender.send(AppEvent::TerminalOutput(result_text));
    });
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
    sidebar.set_spacing(8);

    let sidebar_title = Frame::default()
        .with_label("🍮 Custard Settings")
        .with_align(Align::Center | Align::Inside);

    let theme_label = Frame::default().with_label("Theme:");
    let mut theme_choice = MenuChoice::default();
    theme_choice.add_choice(
        "Hakurei Spring|Phantom Memory|Scarlet Devil|Eternal Moon|\
         Mountain of Faith|Totoro's Garden|Golden Hour|Spirit Lantern|\
         Seaside Delivery|Forest of Spirits",
    );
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
    term_buffer.set_text("Custard Integrated Terminal Ready.\nType a command below and press Enter or Run.\n\n");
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
        mode_menu.set_callback(move |m| {
            match m.value() {
                0 => { let _ = t_c.set_value(&mut cg_c); }
                1 => { let _ = t_c.set_value(&mut ig_c); }
                2 => { let _ = t_c.set_value(&mut tg_c); }
                _ => {}
            }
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
                let filename = format!("chat_{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());
                *chat_file_c.borrow_mut() = filename.clone();
                let mut d = data_c.borrow_mut();
                d.messages = vec![Message {
                    role: "system".to_owned(),
                    content: json!("You are Custard, a lightweight AI assistant built in Rust."),
                }];
                save_chat_to_file(&filename, &d.messages);
                render_messages(&mut buf, &d.messages);
            } else if let Some(text) = m.text(idx) {
                let path = format!("chat/{}", text);
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(msgs) = serde_json::from_str::<Vec<Message>>(&content) {
                        *chat_file_c.borrow_mut() = text;
                        let mut d = data_c.borrow_mut();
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
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        clear_chat_btn.set_callback(move |_| {
            let mut d = data_c.borrow_mut();
            d.messages.truncate(1);
            save_chat_to_file(&chat_file_c.borrow(), &d.messages);
            render_messages(&mut buf, &d.messages);
        });
    }

    {
        let img_ref = attached_image_path.clone();
        attach_btn.set_callback(move |_| {
            if let Some(path) = dialog::file_chooser("Choose an image", "*.{png,jpg,jpeg,webp}", "", false) {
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
            }

            let message_content = if let Some(path) = current_img.take() {
                if let Ok(bytes) = fs::read(&path) {
                    let b64 = base64::Engine::encode(
                        &base64::engine::general_purpose::STANDARD,
                        &bytes,
                    );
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

    // Theme Switching callback utilizing all palette fields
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

            wind_c.set_color(p.bg);
            tabs_c.set_color(p.bg);
            tabs_c.set_label_color(p.text);

            mode_menu_c.set_color(p.menu_bg);
            mode_menu_c.set_selection_color(p.menu_hover);
            mode_menu_c.set_text_color(p.text);
            history_menu_c.set_color(p.menu_bg);
            history_menu_c.set_selection_color(p.menu_hover);
            history_menu_c.set_text_color(p.text);

            outer_c.set_color(p.bg);
            sidebar_c.set_color(p.ai_panel);
            chat_c.set_color(p.bg);
            input_row_c.set_color(p.bg_secondary);

            display_c.set_color(p.ai_message);
            display_c.set_selection_color(p.selection);
            display_c.set_text_color(p.text);

            url_c.set_color(p.active_line);
            url_c.set_text_color(p.text);
            key_c.set_color(p.active_line);
            key_c.set_text_color(p.text);
            model_c.set_color(p.active_line);
            model_c.set_text_color(p.text);
            msg_c.set_color(p.active_line);
            msg_c.set_text_color(p.text);
            choice_c.set_color(p.active_line);
            choice_c.set_text_color(p.text);

            send_c.set_color(p.button);
            send_c.set_label_color(p.button_text);
            attach_c.set_color(p.button);
            attach_c.set_label_color(p.button_text);
            clear_chat_c.set_color(p.button);
            clear_chat_c.set_label_color(p.button_text);

            title_c.set_color(p.ai_panel);
            title_c.set_label_color(p.ai_accent);
            theme_lbl_c.set_color(p.ai_panel);
            theme_lbl_c.set_label_color(p.muted);
            url_lbl_c.set_color(p.ai_panel);
            url_lbl_c.set_label_color(p.muted);
            key_lbl_c.set_color(p.ai_panel);
            key_lbl_c.set_label_color(p.muted);
            model_lbl_c.set_color(p.ai_panel);
            model_lbl_c.set_label_color(p.muted);

            code_flex_c.set_color(p.ide_sidebar);
            ide_tb_c.set_color(p.bg);
            editor_c.set_color(p.ide_editor);
            editor_c.set_selection_color(p.selection);
            editor_c.set_text_color(p.text);
            open_c.set_color(p.button);
            open_c.set_label_color(p.button_text);
            save_c.set_color(p.button);
            save_c.set_label_color(p.button_text);
            run_code_c.set_color(p.button);
            run_code_c.set_label_color(p.button_text);
            ask_ai_c.set_color(p.button);
            ask_ai_c.set_label_color(p.button_text);
            status_c.set_color(p.bg);
            status_c.set_label_color(p.muted);

            term_flex_c.set_color(p.bg);
            term_tb_c.set_color(p.bg);
            term_title_c.set_color(p.bg);
            term_title_c.set_label_color(p.muted);
            term_clear_c.set_color(p.button);
            term_clear_c.set_label_color(p.button_text);
            term_disp_c.set_color(p.terminal_bg);
            term_disp_c.set_selection_color(p.selection);
            term_disp_c.set_text_color(p.terminal_text);
            term_row_c.set_color(p.bg_secondary);
            term_prompt_c.set_color(p.bg_secondary);
            term_prompt_c.set_label_color(p.ai_accent);
            term_in_c.set_color(p.active_line);
            term_in_c.set_text_color(p.text);
            term_run_c.set_color(p.button);
            term_run_c.set_label_color(p.button_text);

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