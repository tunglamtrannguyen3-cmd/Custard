use crate::api::send_chat_request;
use crate::color::palette_for;
use crate::models::{EndpointFormat, Message, SavedData};
use crate::storage::{
    load_chat_from_disk, load_from_disk, list_saved_chats, save_chat_to_disk, save_to_disk,
};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Event, Font, Key},
    frame::Frame,
    group::{Flex, Tabs},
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

    let mut root_flex = Flex::default_fill().row();
    root_flex.set_margin(6);
    root_flex.set_spacing(6);

    // 1. LEFT MENU BAR (Fixed 210px width)
    let mut menu_bar = Flex::default().column();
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

    let mut clear_chat_btn = Button::default().with_label("🗑️ Clear Chat");
    menu_bar.fixed(&clear_chat_btn, 32);
    menu_bar.end();
    root_flex.fixed(&menu_bar, 210);

    // 2. RIGHT WORKSPACE (Tabs container taking remaining space)
    let tabs = Tabs::default();

    // --- Tab 1: AI Client ---
    let mut ai_client_flex = Flex::default()
        .with_label("💬 AI Client")
        .with_type(FlexType::Row);
    ai_client_flex.set_spacing(6);

    let mut ai_config_panel = Flex::default().column();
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

    let fmt_lbl = Frame::default().with_label("Endpoint Format:");
    ai_config_panel.fixed(&fmt_lbl, 16);
    let mut format_choice = MenuChoice::default();
    format_choice.add_choice("Auto Detect|OpenAI Chat (/v1)|OpenAI Responses|Anthropic Messages|Gemini Content|Ollama Native|Cohere");
    format_choice.set_value(data.borrow().endpoint_format.to_index());
    ai_config_panel.fixed(&format_choice, 28);

    let sys_lbl = Frame::default().with_label("System Prompt:");
    ai_config_panel.fixed(&sys_lbl, 16);
    let mut sys_prompt_input = Input::default();
    sys_prompt_input.set_value(&data.borrow().system_prompt);
    ai_config_panel.fixed(&sys_prompt_input, 28);

    let config_spacer = Frame::default();
    ai_config_panel.resizable(&config_spacer);
    ai_config_panel.end();
    ai_client_flex.fixed(&ai_config_panel, 260);

    let mut chat_flex = Flex::default().column();
    chat_flex.set_spacing(6);

    let mut chat_display = TextDisplay::default();
    let mut chat_buffer = TextBuffer::default();
    chat_display.set_buffer(chat_buffer.clone());
    chat_display.set_text_font(Font::Helvetica);
    chat_display.set_text_size(14);
    chat_display.wrap_mode(WrapMode::AtBounds, 0);
    chat_flex.resizable(&chat_display);

    render_messages(&mut chat_display, &mut chat_buffer, &data.borrow().messages);

    let mut input_row = Flex::default().row();
    input_row.set_spacing(6);
    let mut msg_input = Input::default();
    input_row.resizable(&msg_input);
    let mut send_btn = Button::default().with_label("Send ⏎");
    input_row.fixed(&send_btn, 85);
    input_row.end();
    chat_flex.fixed(&input_row, 38);

    chat_flex.end();
    ai_client_flex.resizable(&chat_flex);
    ai_client_flex.end();

    // --- Tab 2: IDE & Terminal ---
    let mut ide_term_column = Flex::default()
        .with_label("💻 IDE & Terminal")
        .with_type(FlexType::Column);
    ide_term_column.set_margin(4);
    ide_term_column.set_spacing(6);

    let mut ide_toolbar = Flex::default().row();
    ide_toolbar.set_spacing(6);
    let open_btn = Button::default().with_label("📂 Open");
    let save_btn = Button::default().with_label("💾 Save");
    let mut run_code_btn = Button::default().with_label("▶️ Run & Test");
    let file_status_label = Frame::default().with_label("No file open");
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

    let mut term_input_row = Flex::default().row();
    term_input_row.set_spacing(6);
    let term_prompt_lbl = Frame::default().with_label("$");
    term_input_row.fixed(&term_prompt_lbl, 20);
    let mut term_input = Input::default();
    term_input.set_text_font(Font::Courier);
    term_input_row.resizable(&term_input);
    let mut term_run_btn = Button::default().with_label("Run Shell");
    term_input_row.fixed(&term_run_btn, 90);
    term_input_row.end();
    ide_term_column.fixed(&term_input_row, 36);

    ide_term_column.end();

    tabs.end();
    root_flex.resizable(&tabs);
    root_flex.end();
    wind.end();
    wind.make_resizable(true);
    wind.show();

    // Mode Switcher Binding
    {
        let mut t_c = tabs;
        let cg_c = ai_client_flex;
        let it_c = ide_term_column;
        mode_menu.set_callback(move |m| match m.value() {
            0 => { let _ = t_c.set_value(&cg_c); }
            1 => { let _ = t_c.set_value(&it_c); }
            _ => {}
        });
    }

    let (sender, receiver) = app::channel::<AppEvent>();

    // Endpoint Format selection callback
    {
        let data_c = data.clone();
        format_choice.set_callback(move |c| {
            let mut d = data_c.borrow_mut();
            d.endpoint_format = EndpointFormat::from_index(c.value());
            save_to_disk(&d);
        });
    }

    // --- File Open Handler ---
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

    // --- File Save Handler ---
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

    // --- Run & Test Handler ---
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
        let t_in = term_input.clone();
        let mut t_buf = term_buffer.clone();
        let s = sender;
        term_run_btn.set_callback(move |_| {
            let cmd = t_in.value().trim().to_string();
            if cmd.is_empty() {
                return;
            }
            let mut mut_t_in = t_in.clone();
            mut_t_in.set_value("");
            t_buf.append(&format!("$ {}\n", cmd));
            spawn_shell_command(cmd, s);
        });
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

    // Chat history selector callback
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

            let (url, key, model, history, format) = {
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
                    d.endpoint_format.clone(),
                )
            };

            msg_in.set_value("");

            thread::spawn(move || {
                let res = send_chat_request(&url, &key, &model, &history, &format);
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