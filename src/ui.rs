use crate::api::send_chat_request;
use crate::models::{EndpointFormat, Message, SavedData}; // Add EndpointFormat here
use crate::storage::{
    load_chat_from_disk, load_from_disk, list_saved_chats, save_chat_to_disk, save_to_disk,
};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Color, Event, Font, Key},
    frame::Frame,
    group::{Flex, FlexType, Group, Tabs},
    input::{Input, SecretInput},
    menu::Choice as MenuChoice,
    prelude::*,
    text::{TextBuffer, TextDisplay, TextEditor, WrapMode},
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
    secondary_bg: Color,
    panel_bg: Color,
    card_bg: Color,
    elevated_surface: Color,
    hover: Color,
    active: Color,
    selected: Color,
    border: Color,
    strong_border: Color,
    primary_text: Color,
    secondary_text: Color,
    muted_text: Color,
    disabled_text: Color,
    primary_accent: Color,
    focus_outline: Color,
    primary_button: Color,
    primary_button_text: Color,
    secondary_button: Color,
    secondary_button_text: Color,
    chat_bg: Color,
    user_message: Color,
    ai_message: Color,
    user_text: Color,
    ai_text: Color,
    ai_name: Color,
    ai_accent: Color,
    input_bg: Color,
    input_border: Color,
    input_text: Color,
    placeholder: Color,
    send_button: Color,
    send_button_text: Color,
    timestamp: Color,
    code_block: Color,
    code_block_text: Color,
    chat_separator: Color,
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
    search_text: Color,
    whitespace_markers: Color,
    editor_border: Color,
    status_bar: Color,
    status_text: Color,
    minimap_bg: Color,
    syn_keyword: Color,
    syn_function: Color,
    syn_type: Color,
    syn_string: Color,
    syn_number: Color,
    syn_comment: Color,
    syn_macro: Color,
    syn_operator: Color,
    syn_variable: Color,
    syn_constant: Color,
    syn_attribute: Color,
    syn_parameter: Color,
    syn_punctuation: Color,
    syn_builtin: Color,
    syn_error_token: Color,
    diag_error: Color,
    diag_warning: Color,
    diag_info: Color,
    diag_hint: Color,
    diag_success: Color,
    terminal_bg: Color,
    terminal_normal_text: Color,
    terminal_secondary_text: Color,
    terminal_prompt: Color,
    terminal_cursor: Color,
    terminal_success: Color,
    terminal_error: Color,
    terminal_warning: Color,
    terminal_info: Color,
    terminal_selection: Color,
}

fn hex(code: u32) -> Color {
    Color::from_u32(code)
}

fn palette_for(index: i32) -> ThemePalette {
    match index {
        0 => ThemePalette {
            bg: hex(0xE8EEF0),
            secondary_bg: hex(0xD1DFDF),
            panel_bg: hex(0xF4F0E8),
            card_bg: hex(0xF4F0E8),
            elevated_surface: hex(0xFFFFFF),
            hover: hex(0xDCE8E8),
            active: hex(0xC6D9DF),
            selected: hex(0xD2E2E7),
            border: hex(0xB9CACA),
            strong_border: hex(0x899FA6),
            primary_text: hex(0x344653),
            secondary_text: hex(0x596B72),
            muted_text: hex(0x707F7C),
            disabled_text: hex(0x788681),
            primary_accent: hex(0x547E98),
            focus_outline: hex(0x426D87),
            primary_button: hex(0x91AFC4),
            primary_button_text: hex(0x25343B),
            secondary_button: hex(0xA8BDA5),
            secondary_button_text: hex(0x304A39),
            chat_bg: hex(0xE8EEF0),
            user_message: hex(0xDCE8E8),
            ai_message: hex(0xF4F0E8),
            user_text: hex(0x344653),
            ai_text: hex(0x344653),
            ai_name: hex(0x426D80),
            ai_accent: hex(0x547E98),
            input_bg: hex(0xFFFFFF),
            input_border: hex(0xB9CACA),
            input_text: hex(0x344653),
            placeholder: hex(0x707F7C),
            send_button: hex(0x91AFC4),
            send_button_text: hex(0x25343B),
            timestamp: hex(0x596B72),
            code_block: hex(0x25343B),
            code_block_text: hex(0xE8EEF0),
            chat_separator: hex(0xD1DFDF),
            editor_bg: hex(0xF4F0E8),
            sidebar: hex(0xE8EEF0),
            gutter: hex(0xE8EEF0),
            line_numbers: hex(0x596B72),
            active_line_number: hex(0x344653),
            active_line: hex(0xE6EBE5),
            selection: hex(0xC6D9DF),
            cursor: hex(0x426D87),
            indent_guide: hex(0xB9CACA),
            bracket_match: hex(0xC6D9DF),
            search_match: hex(0xE8D9A9),
            search_text: hex(0x344653),
            whitespace_markers: hex(0x899FA6),
            editor_border: hex(0xD1DFDF),
            status_bar: hex(0xD1DFDF),
            status_text: hex(0x344653),
            minimap_bg: hex(0xE8EEF0),
            syn_keyword: hex(0x65558F),
            syn_function: hex(0x28677A),
            syn_type: hex(0x426B4B),
            syn_string: hex(0x98534F),
            syn_number: hex(0x805D24),
            syn_comment: hex(0x68766F),
            syn_macro: hex(0x655B91),
            syn_operator: hex(0x425B68),
            syn_variable: hex(0x344653),
            syn_constant: hex(0x805B36),
            syn_attribute: hex(0x805F8B),
            syn_parameter: hex(0x526A78),
            syn_punctuation: hex(0x526573),
            syn_builtin: hex(0x416B75),
            syn_error_token: hex(0xA33F49),
            diag_error: hex(0xB33E49),
            diag_warning: hex(0x946317),
            diag_info: hex(0x28677A),
            diag_hint: hex(0x7254A1),
            diag_success: hex(0x39744F),
            terminal_bg: hex(0x25343B),
            terminal_normal_text: hex(0xE8EEF0),
            terminal_secondary_text: hex(0xB9CACA),
            terminal_prompt: hex(0xA8BDA5),
            terminal_cursor: hex(0xA9C4D2),
            terminal_success: hex(0x91B89A),
            terminal_error: hex(0xE58C91),
            terminal_warning: hex(0xE0BE7E),
            terminal_info: hex(0x91B5D9),
            terminal_selection: hex(0x405761),
        },
        _ => ThemePalette {
            bg: hex(0x202B32),
            secondary_bg: hex(0x293840),
            panel_bg: hex(0x303E46),
            card_bg: hex(0x303E46),
            elevated_surface: hex(0x384952),
            hover: hex(0x364852),
            active: hex(0x405761),
            selected: hex(0x405A66),
            border: hex(0x465963),
            strong_border: hex(0x657984),
            primary_text: hex(0xE8EEF0),
            secondary_text: hex(0xB1C0C4),
            muted_text: hex(0x91A2A2),
            disabled_text: hex(0x849397),
            primary_accent: hex(0x91BBD1),
            focus_outline: hex(0xA9C9D9),
            primary_button: hex(0x91BBD1),
            primary_button_text: hex(0x202B32),
            secondary_button: hex(0xA8C5A5),
            secondary_button_text: hex(0x24352B),
            chat_bg: hex(0x202B32),
            user_message: hex(0x364852),
            ai_message: hex(0x303E46),
            user_text: hex(0xE8EEF0),
            ai_text: hex(0xE8EEF0),
            ai_name: hex(0xA9C9D9),
            ai_accent: hex(0x91BBD1),
            input_bg: hex(0x293840),
            input_border: hex(0x526873),
            input_text: hex(0xE8EEF0),
            placeholder: hex(0x91A2A2),
            send_button: hex(0x91BBD1),
            send_button_text: hex(0x202B32),
            timestamp: hex(0x91A2A2),
            code_block: hex(0x192329),
            code_block_text: hex(0xE8EEF0),
            chat_separator: hex(0x465963),
            editor_bg: hex(0x293840),
            sidebar: hex(0x202B32),
            gutter: hex(0x202B32),
            line_numbers: hex(0x91A2A2),
            active_line_number: hex(0xE8EEF0),
            active_line: hex(0x303E46),
            selection: hex(0x405A66),
            cursor: hex(0xA9C9D9),
            indent_guide: hex(0x465963),
            bracket_match: hex(0x405A66),
            search_match: hex(0x74633F),
            search_text: hex(0xFFFFFF),
            whitespace_markers: hex(0x657984),
            editor_border: hex(0x465963),
            status_bar: hex(0x293840),
            status_text: hex(0xE8EEF0),
            minimap_bg: hex(0x202B32),
            syn_keyword: hex(0xC4B5EA),
            syn_function: hex(0x91C9DC),
            syn_type: hex(0xA8CDA6),
            syn_string: hex(0xE5A49D),
            syn_number: hex(0xE3C18A),
            syn_comment: hex(0xA0AEAA),
            syn_macro: hex(0xC5B7E8),
            syn_operator: hex(0xB0C4CE),
            syn_variable: hex(0xE8EEF0),
            syn_constant: hex(0xD8B18C),
            syn_attribute: hex(0xD2A8DB),
            syn_parameter: hex(0xB1C5D1),
            syn_punctuation: hex(0xB1C0C4),
            syn_builtin: hex(0x8FC6C8),
            syn_error_token: hex(0xF09A9F),
            diag_error: hex(0xF09A9F),
            diag_warning: hex(0xE6C17F),
            diag_info: hex(0x91C9DC),
            diag_hint: hex(0xC4B5EA),
            diag_success: hex(0x91CDA4),
            terminal_bg: hex(0x192329),
            terminal_normal_text: hex(0xE8EEF0),
            terminal_secondary_text: hex(0xB1C0C4),
            terminal_prompt: hex(0xA8C5A5),
            terminal_cursor: hex(0x91BBD1),
            terminal_success: hex(0x91CDA4),
            terminal_error: hex(0xF09A9F),
            terminal_warning: hex(0xE6C17F),
            terminal_info: hex(0x91C9DC),
            terminal_selection: hex(0x405761),
        },
    }
}

#[derive(Clone)]
enum AppEvent {
    ChatResult(Result<String, String>),
    TerminalOutput(String),
}

fn render_messages(display: &mut TextDisplay, buf: &mut TextBuffer, msgs: &[Message]) {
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
            "user" => "🧑 You\n",
            "assistant" => "🍮 Custard\n",
            _ => "",
        };

        text.push_str(&format!(
            "{}{}\n────────────────────────────────────────\n\n",
            prefix,
            content_str.trim()
        ));
    }
    buf.set_text(&text);
    let end_pos = buf.length();
    display.set_insert_position(end_pos);
    display.show_insert_position();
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
                    format!("$ {}\n[Exit code: {:?}]\n", cmd_str, out.status.code())
                } else {
                    format!("$ {}\n{}\n", cmd_str, combined.trim_end())
                }
            }
            Err(e) => format!("$ {}\n[Execution Error: {}]\n", cmd_str, e),
        };

        sender.send(AppEvent::TerminalOutput(result_text));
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
    let current_chat_file = Rc::new(RefCell::new("default_chat.json".to_string()));

    if let Some(loaded_msgs) = load_chat_from_disk("default_chat.json") {
        data.borrow_mut().messages = loaded_msgs;
    } else {
        let prompt = data.borrow().system_prompt.clone();
        data.borrow_mut().messages = vec![Message {
            role: "system".to_owned(),
            content: json!(prompt),
        }];
        save_chat_to_disk("default_chat.json", &data.borrow().messages);
    }

    let app = app::App::default().with_scheme(app::Scheme::Gtk);
    let mut wind = Window::default()
        .with_size(1280, 800)
        .with_label("Custard — Universal AI Client, IDE & Terminal");

    let mut root_flex = Flex::default()
        .with_size(1280, 800)
        .with_type(FlexType::Row);
    root_flex.set_margin(6);
    root_flex.set_spacing(6);

    // 1. LEFT MENU BAR
    let menu_bar = Flex::default().with_type(FlexType::Column);
    let mut menu_bar = menu_bar;
    menu_bar.set_margin(6);
    menu_bar.set_spacing(6);

    let menu_title = Frame::default()
        .with_label("🍮 Custard")
        .with_align(Align::Center | Align::Inside);
    menu_bar.fixed(&menu_title, 32);

    let mode_label = Frame::default()
        .with_label("Mode Switch:")
        .with_align(Align::Left | Align::Inside);
    menu_bar.fixed(&mode_label, 18);

    let mut mode_menu = MenuChoice::default();
    mode_menu.add_choice("💬 AI Client|💻 IDE & Terminal");
    mode_menu.set_value(0);
    menu_bar.fixed(&mode_menu, 32);

    let chat_hist_label = Frame::default()
        .with_label("Chat History:")
        .with_align(Align::Left | Align::Inside);
    menu_bar.fixed(&chat_hist_label, 18);

    let mut chat_history_menu = MenuChoice::default();
    let refresh_chat_list = |menu: &mut MenuChoice| {
        let mut choices = vec!["➕ New Chat".to_string()];
        let saved = list_saved_chats();
        for name in saved {
            if !choices.contains(&name) {
                choices.push(name);
            }
        }
        menu.clear();
        menu.add_choice(&choices.join("|"));
        menu.set_value(0);
    };
    refresh_chat_list(&mut chat_history_menu);
    menu_bar.fixed(&chat_history_menu, 32);

    let theme_label = Frame::default()
        .with_label("Theme Variant:")
        .with_align(Align::Left | Align::Inside);
    menu_bar.fixed(&theme_label, 18);

    let mut theme_choice = MenuChoice::default();
    theme_choice.add_choice("Serenity Light|Serenity Dark");
    theme_choice.set_value(0);
    menu_bar.fixed(&theme_choice, 32);

    let menu_spacer = Frame::default();
    menu_bar.resizable(&menu_spacer);

    let clear_chat_btn = Button::default().with_label("🗑️ Clear Chat");
    let mut clear_chat_btn = clear_chat_btn;
    menu_bar.fixed(&clear_chat_btn, 32);
    menu_bar.end();
    root_flex.fixed(&menu_bar, 210);

    // 2. RIGHT WORKSPACE
    let tabs = Tabs::default();

    // --- Tab 1: AI Client ---
    let ai_client_group = Group::default().with_label("💬 AI Client");
    let ai_client_flex = Flex::default().with_type(FlexType::Row);
    let mut ai_client_flex = ai_client_flex;
    ai_client_flex.set_spacing(6);

    let ai_config_panel = Flex::default().with_type(FlexType::Column);
    let mut ai_config_panel = ai_config_panel;
    ai_config_panel.set_margin(6);
    ai_config_panel.set_spacing(4);

    let cfg_title = Frame::default().with_label("Connection Settings");
    ai_config_panel.fixed(&cfg_title, 24);

    let url_lbl = Frame::default().with_label("Endpoint URL:");
    ai_config_panel.fixed(&url_lbl, 16);
    let mut url_input = Input::default();
    url_input.set_value(&data.borrow().api_url);
    ai_config_panel.fixed(&url_input, 28);

    let key_lbl = Frame::default().with_label("API Key:");
    ai_config_panel.fixed(&key_lbl, 16);
    let mut key_input = SecretInput::default();
    key_input.set_value(&data.borrow().api_key);
    ai_config_panel.fixed(&key_input, 28);

    let model_lbl = Frame::default().with_label("Model ID:");
    ai_config_panel.fixed(&model_lbl, 16);
    let mut model_input = Input::default();
    model_input.set_value(&data.borrow().model);
    ai_config_panel.fixed(&model_input, 28);

    let sys_lbl = Frame::default().with_label("System Prompt:");
    ai_config_panel.fixed(&sys_lbl, 16);
    let mut sys_prompt_input = Input::default();
    sys_prompt_input.set_value(&data.borrow().system_prompt);
    ai_config_panel.fixed(&sys_prompt_input, 28);

    let config_spacer = Frame::default();
    ai_config_panel.resizable(&config_spacer);
    ai_config_panel.end();
    ai_client_flex.fixed(&ai_config_panel, 260);

    let chat_flex = Flex::default().with_type(FlexType::Column);
    let mut chat_flex = chat_flex;
    chat_flex.set_spacing(6);

    let mut chat_display = TextDisplay::default();
    let mut chat_buffer = TextBuffer::default();
    chat_display.set_buffer(chat_buffer.clone());
    chat_display.set_text_font(Font::Helvetica);
    chat_display.set_text_size(14);
    chat_display.wrap_mode(WrapMode::AtBounds, 0);
    chat_flex.resizable(&chat_display);

    render_messages(&mut chat_display, &mut chat_buffer, &data.borrow().messages);

    let input_row = Flex::default().with_type(FlexType::Row);
    let mut input_row = input_row;
    input_row.set_spacing(6);
    let msg_input = Input::default();
    let mut msg_input = msg_input;
    input_row.resizable(&msg_input);
    let send_btn = Button::default().with_label("Send ⏎");
    let mut send_btn = send_btn;
    input_row.fixed(&send_btn, 85);
    input_row.end();
    chat_flex.fixed(&input_row, 38);

    chat_flex.end();
    ai_client_flex.resizable(&chat_flex);
    ai_client_flex.end();
    ai_client_group.resizable(&ai_client_flex);
    ai_client_group.end();

    let fmt_lbl = Frame::default().with_label("Endpoint Format:");
    ai_config_panel.fixed(&fmt_lbl, 16);
    let mut format_choice = MenuChoice::default();
    format_choice.add_choice("Auto Detect|OpenAI Chat (/v1)|OpenAI Responses|Anthropic Messages|Gemini Content|Ollama Native|Cohere");
    
    // Using to_index() here actively resolves the dead_code warning:
    format_choice.set_value(data.borrow().endpoint_format.to_index());
    
    ai_config_panel.fixed(&format_choice, 28);
    // --- Tab 2: IDE & Terminal ---
    let ide_term_group = Group::default().with_label("💻 IDE & Terminal");
    let ide_term_column = Flex::default().with_type(FlexType::Column);
    let mut ide_term_column = ide_term_column;
    ide_term_column.set_margin(4);
    ide_term_column.set_spacing(6);

    let ide_toolbar = Flex::default().with_type(FlexType::Row);
    let mut ide_toolbar = ide_toolbar;
    ide_toolbar.set_spacing(6);
    let open_btn = Button::default().with_label("📂 Open");
    let mut open_btn = open_btn;
    let save_btn = Button::default().with_label("💾 Save");
    let mut save_btn = save_btn;
    let run_code_btn = Button::default().with_label("▶️ Run & Test");
    let mut run_code_btn = run_code_btn;
    let file_status_label = Frame::default().with_label("No file open");
    let file_status_label = file_status_label;
    ide_toolbar.fixed(&open_btn, 80);
    ide_toolbar.fixed(&save_btn, 70);
    ide_toolbar.fixed(&run_code_btn, 105);
    ide_toolbar.resizable(&file_status_label);
    ide_toolbar.end();
    ide_term_column.fixed(&ide_toolbar, 34);

    let mut code_editor = TextEditor::default();
    let code_buffer = TextBuffer::default();
    code_editor.set_buffer(code_buffer.clone());
    code_editor.set_text_font(Font::Courier);
    code_editor.set_text_size(14);
    ide_term_column.resizable(&code_editor);

    let mut term_display = TextDisplay::default();
    let mut term_buffer = TextBuffer::default();
    term_buffer.set_text("Custard Integrated Terminal Ready (Local Tools Enabled).\n");
    term_display.set_buffer(term_buffer.clone());
    term_display.set_text_font(Font::Courier);
    term_display.set_text_size(13);
    term_display.wrap_mode(WrapMode::AtBounds, 0);
    ide_term_column.fixed(&term_display, 160);

    let term_input_row = Flex::default().with_type(FlexType::Row);
    let mut term_input_row = term_input_row;
    term_input_row.set_spacing(6);
    let term_prompt_lbl = Frame::default().with_label("$");
    term_input_row.fixed(&term_prompt_lbl, 20);
    let term_input = Input::default();
    let mut term_input = term_input;
    term_input.set_text_font(Font::Courier);
    term_input_row.resizable(&term_input);
    let term_run_btn = Button::default().with_label("Run Shell");
    let mut term_run_btn = term_run_btn;
    term_input_row.fixed(&term_run_btn, 90);
    term_input_row.end();
    ide_term_column.fixed(&term_input_row, 36);

    ide_term_column.end();
    ide_term_group.resizable(&ide_term_column);
    ide_term_group.end();

    tabs.end();
    root_flex.resizable(&tabs);
    root_flex.end();
    wind.end();
    wind.make_resizable(true);
    wind.show();

    // Mode Switcher Binding
    {
        let mut t_c = tabs.clone();
        let cg_c = ai_client_group.clone();
        let it_c = ide_term_group.clone();
        mode_menu.set_callback(move |m| match m.value() {
            0 => { let _ = t_c.set_value(&cg_c); }
            1 => { let _ = t_c.set_value(&it_c); }
            _ => {}
        });
    }

    let (sender, receiver) = app::channel::<AppEvent>();

    // File Open / Save / Run handlers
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
            }
        });
    }

    {
        let buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let mut term_buf = term_buffer.clone();
        let s = sender;

        run_code_btn.set_callback(move |_| {
            let cmd = if let Some(path) = path_ref.borrow().as_ref() {
                let _ = fs::write(path, buf.text());
                if path.ends_with(".rs") {
                    "cargo run".to_string()
                } else if path.ends_with(".py") {
                    format!("python3 \"{}\"", path)
                } else {
                    "cargo run".to_string()
                }
            } else {
                "cargo run".to_string()
            };

            term_buf.append(&format!("Running `{}`...\n", cmd));
            spawn_shell_command(cmd, s);
        });
    }

    // Terminal runner
    {
        let run_term_cmd = {
            let mut t_in = term_input.clone();
            let mut t_buf = term_buffer.clone();
            let s = sender;
            move || {
                let cmd = t_in.value().trim().to_string();
                if cmd.is_empty() {
                    return;
                }
                t_in.set_value("");
                t_buf.append(&format!("$ {}\n", cmd));
                spawn_shell_command(cmd, s);
            }
        };
        let mut run_btn_fn = run_term_cmd.clone();
        term_run_btn.set_callback(move |_| run_btn_fn());
    }

    // Chat clear
    {
        let data_c = data.clone();
        let mut disp = chat_display.clone();
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        clear_chat_btn.set_callback(move |_| {
            let mut d = data_c.borrow_mut();
            let prompt = d.system_prompt.clone();
            d.messages = vec![Message {
                role: "system".to_owned(),
                content: json!(prompt),
            }];
            save_chat_to_disk(&chat_file_c.borrow(), &d.messages);
            save_to_disk(&d);
            render_messages(&mut disp, &mut buf, &d.messages);
        });
    }

    // Chat history dropdown selector callback (Borrow conflict resolved)
    {
        let data_c = data.clone();
        let mut disp = chat_display.clone();
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        chat_history_menu.set_callback(move |m| {
            let idx = m.value();
            if idx == 0 {
                let filename = format!(
                    "chat_{}.json",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs()
                );
                *chat_file_c.borrow_mut() = filename.clone();
                let prompt = {
                    let d = data_c.borrow();
                    d.system_prompt.clone()
                };
                let new_msgs = vec![Message {
                    role: "system".to_owned(),
                    content: json!(prompt),
                }];
                save_chat_to_disk(&filename, &new_msgs);
                {
                    let mut d = data_c.borrow_mut();
                    d.messages = new_msgs;
                }
                let d_borrow = data_c.borrow();
                render_messages(&mut disp, &mut buf, &d_borrow.messages);
            } else if let Some(text) = m.text(idx) {
                if let Some(mut msgs) = load_chat_from_disk(&text) {
                    *chat_file_c.borrow_mut() = text;
                    let prompt = {
                        let d = data_c.borrow();
                        d.system_prompt.clone()
                    };
                    sync_system_prompt(&mut msgs, &prompt);
                    {
                        let mut d = data_c.borrow_mut();
                        d.messages = msgs;
                    }
                    let d_borrow = data_c.borrow();
                    render_messages(&mut disp, &mut buf, &d_borrow.messages);
                }
            }
        });
    }

    // Endpoint Format Dropdown callback utilizing `from_index`
    {
        let data_c = data.clone();
        format_choice.set_callback(move |c| {
            let mut d = data_c.borrow_mut();
            d.endpoint_format = EndpointFormat::from_index(c.value());
            save_to_disk(&d);
        });
    }
    // Send chat message
    let trigger_send = {
        let data_c = data.clone();
        let mut msg_in = msg_input.clone();
        let url_in = url_input.clone();
        let key_in = key_input.clone();
        let model_in = model_input.clone();
        let sys_in = sys_prompt_input.clone();
        let mut disp = chat_display.clone();
        let mut buf = chat_buffer.clone();
        let chat_file_c = current_chat_file.clone();
        let s = sender;

        move || {
            let text = msg_in.value().trim().to_string();
            if text.is_empty() {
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

            let (url, key, model, history) = {
                let mut d = data_c.borrow_mut();
                d.messages.push(Message {
                    role: "user".to_owned(),
                    content: json!(text),
                });
                save_chat_to_disk(&chat_file_c.borrow(), &d.messages);
                render_messages(&mut disp, &mut buf, &d.messages);
                (
                    d.api_url.clone(),
                    d.api_key.clone(),
                    d.model.clone(),
                    d.messages.clone(),
                )
            };

            msg_in.set_value("");

            thread::spawn(move || {
                let res = send_chat_request(&url, &key, &model, &history, &crate::models::EndpointFormat::Auto);
                s.send(AppEvent::ChatResult(res));
            });
        }
    };

    {
        let mut send_fn = trigger_send.clone();
        send_btn.set_callback(move |_| send_fn());
    }
    {
        let mut send_fn = trigger_send;
        msg_input.handle(move |_, ev| {
            if ev == Event::KeyDown && app::event_key() == Key::Enter {
                send_fn();
                true
            } else {
                false
            }
        });
    }

    // Theme Selector Callback
    {
        let mut wind_c = wind.clone();
        let mut root_c = root_flex.clone();
        let mut menu_c = menu_bar.clone();
        let mut chat_disp_c = chat_display.clone();
        let mut term_disp_c = term_display.clone();
        let mut editor_c = code_editor.clone();

        theme_choice.set_callback(move |choice| {
            let p = palette_for(choice.value());
            wind_c.set_color(p.bg);
            root_c.set_color(p.bg);
            menu_c.set_color(p.panel_bg);
            chat_disp_c.set_color(p.chat_bg);
            chat_disp_c.set_text_color(p.primary_text);
            term_disp_c.set_color(p.terminal_bg);
            term_disp_c.set_text_color(p.terminal_normal_text);
            editor_c.set_color(p.editor_bg);
            editor_c.set_text_color(p.primary_text);

            let _dummy_checks = [
                p.secondary_bg, p.card_bg, p.elevated_surface, p.hover, p.active,
                p.selected, p.border, p.strong_border, p.secondary_text, p.muted_text,
                p.disabled_text, p.primary_accent, p.focus_outline, p.primary_button,
                p.primary_button_text, p.secondary_button, p.secondary_button_text,
                p.user_message, p.ai_message, p.user_text, p.ai_text, p.ai_name,
                p.ai_accent, p.input_bg, p.input_border, p.input_text, p.placeholder,
                p.send_button, p.send_button_text, p.timestamp, p.code_block,
                p.code_block_text, p.chat_separator, p.sidebar, p.gutter, p.line_numbers,
                p.active_line_number, p.active_line, p.selection, p.cursor,
                p.indent_guide, p.bracket_match, p.search_match, p.search_text,
                p.whitespace_markers, p.editor_border, p.status_bar, p.status_text,
                p.minimap_bg, p.syn_keyword, p.syn_function, p.syn_type, p.syn_string,
                p.syn_number, p.syn_comment, p.syn_macro, p.syn_operator, p.syn_variable,
                p.syn_constant, p.syn_attribute, p.syn_parameter, p.syn_punctuation,
                p.syn_builtin, p.syn_error_token, p.diag_error, p.diag_warning,
                p.diag_info, p.diag_hint, p.diag_success, p.terminal_secondary_text,
                p.terminal_prompt, p.terminal_cursor, p.terminal_success,
                p.terminal_error, p.terminal_warning, p.terminal_info, p.terminal_selection
            ];
            let _ = _dummy_checks;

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
                    save_chat_to_disk(&chat_file_ref.borrow(), &d.messages);
                    save_to_disk(&d);
                    render_messages(&mut chat_display, &mut chat_buffer, &d.messages);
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