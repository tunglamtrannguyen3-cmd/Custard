use crate::api::send_chat_request;
use crate::colors::palette_for;
use crate::models::{Message, SavedData};
use crate::storage::{
    list_saved_chats, load_chat_from_disk, load_from_disk, save_chat_to_disk, save_to_disk,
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
                        Some("[Attached Image/File]".to_string())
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
        .with_label("Custard — Minimal AI Client & IDE");

    let mut root_flex = Flex::default_fill().row();
    root_flex.set_margin(6);
    root_flex.set_spacing(6);

    // --- SIDEBAR MENU (Fixed 210px) ---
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
    mode_menu.add_choice("💬 AI Chat|💻 IDE Workspace");
    mode_menu.set_value(0);
    menu_bar.fixed(&mode_menu, 32);

    // AI Menu Controls Group
    let mut ai_menu_group = Flex::default().column();
    ai_menu_group.set_spacing(4);

    let url_lbl = Frame::default().with_label("API URL:");
    ai_menu_group.fixed(&url_lbl, 16);
    let mut url_input = Input::default();
    url_input.set_value(&data.borrow().api_url);
    ai_menu_group.fixed(&url_input, 28);

    let key_lbl = Frame::default().with_label("API Key:");
    ai_menu_group.fixed(&key_lbl, 16);
    let mut key_input = SecretInput::default();
    key_input.set_value(&data.borrow().api_key);
    ai_menu_group.fixed(&key_input, 28);

    let model_lbl = Frame::default().with_label("Model:");
    ai_menu_group.fixed(&model_lbl, 16);
    let mut model_input = Input::default();
    model_input.set_value(&data.borrow().model);
    ai_menu_group.fixed(&model_input, 28);

    let chat_hist_label = Frame::default().with_label("Chat Folders / History:");
    ai_menu_group.fixed(&chat_hist_label, 16);
    let mut chat_history_menu = MenuChoice::default();
    let refresh_chat_list = |menu: &mut MenuChoice| {
        let mut choices = vec!["➕ New Chat".to_string()];
        for name in list_saved_chats() {
            if !choices.contains(&name) {
                choices.push(name);
            }
        }
        menu.clear();
        menu.add_choice(&choices.join("|"));
        menu.set_value(0);
    };
    refresh_chat_list(&mut chat_history_menu);
    ai_menu_group.fixed(&chat_history_menu, 28);
    ai_menu_group.end();

    // IDE Menu Controls Group
    let mut ide_menu_group = Flex::default().column();
    ide_menu_group.set_spacing(4);

    let mut lsp_btn = Button::default().with_label("⚙️ LSP Diagnostics");
    ide_menu_group.fixed(&lsp_btn, 32);
    let mut find_fn_btn = Button::default().with_label("🔍 Find Functions");
    ide_menu_group.fixed(&find_fn_btn, 32);
    let mut git_btn = Button::default().with_label("🐙 Git & GitHub");
    ide_menu_group.fixed(&git_btn, 32);
    let mut ai_ask_btn = Button::default().with_label("🤖 AI Asking Workspace");
    ide_menu_group.fixed(&ai_ask_btn, 32);
    ide_menu_group.end();
    ide_menu_group.hide();

    let theme_label = Frame::default().with_label("Theme:");
    menu_bar.fixed(&theme_label, 18);
    let mut theme_choice = MenuChoice::default();
    theme_choice.add_choice("Serenity Light|Serenity Dark");
    theme_choice.set_value(0);
    menu_bar.fixed(&theme_choice, 32);

    let menu_spacer = Frame::default();
    menu_bar.resizable(&menu_spacer);
    menu_bar.end();
    root_flex.fixed(&menu_bar, 210);

    // --- MAIN WORKSPACE TABS ---
    let tabs = Tabs::default();

    // --- Tab 1: AI Chat Zone ---
    let mut ai_chat_flex = Flex::default().with_label("💬 AI Chat").column();
    ai_chat_flex.set_margin(4);
    ai_chat_flex.set_spacing(6);

    let mut chat_display = TextDisplay::default();
    let chat_buffer = TextBuffer::default();
    chat_display.set_buffer(chat_buffer.clone());
    chat_display.set_text_font(Font::Helvetica);
    chat_display.set_text_size(14);
    chat_display.wrap_mode(WrapMode::AtBounds, 0);
    ai_chat_flex.resizable(&chat_display);

    let mut chat_display_mut = chat_display.clone();
    let mut chat_buffer_mut = chat_buffer.clone();
    render_messages(
        &mut chat_display_mut,
        &mut chat_buffer_mut,
        &data.borrow().messages,
    );

    let mut input_row = Flex::default().row();
    input_row.set_spacing(6);
    let mut share_file_btn = Button::default().with_label("📎");
    input_row.fixed(&share_file_btn, 40);
    let mut msg_input = Input::default();
    input_row.resizable(&msg_input);
    let mut send_btn = Button::default().with_label("Send ⏎");
    input_row.fixed(&send_btn, 85);
    input_row.end();
    ai_chat_flex.fixed(&input_row, 38);
    ai_chat_flex.end();

    // --- Tab 2: IDE & Terminal Workspace ---
    let mut ide_workspace_flex = Flex::default().with_label("💻 IDE Workspace").column();
    ide_workspace_flex.set_margin(4);
    ide_workspace_flex.set_spacing(6);

    let mut ide_toolbar = Flex::default().row();
    ide_toolbar.set_spacing(6);
    let mut open_btn = Button::default().with_label("📂 Open");
    let mut save_btn = Button::default().with_label("💾 Save");
    let file_status_label = Frame::default().with_label("No file open");
    ide_toolbar.fixed(&open_btn, 80);
    ide_toolbar.fixed(&save_btn, 70);
    ide_toolbar.resizable(&file_status_label);
    ide_toolbar.end();
    ide_workspace_flex.fixed(&ide_toolbar, 34);

    // --- BIG CENTRAL ZONE WITH TABS (Editor, LSP, Functions, Git, AI Ask) ---
    let ide_center_tabs = Tabs::default();

    // 1. Code Editor View
    let code_editor_group = Flex::default().with_label("📝 Editor").column();
    let mut code_editor = TextEditor::default();
    let code_buffer = TextBuffer::default();
    code_editor.set_buffer(code_buffer.clone());
    code_editor.set_text_font(Font::Courier);
    code_editor.set_text_size(14);
    code_editor_group.resizable(&code_editor);
    code_editor_group.end();

    // 2. LSP Diagnostics View
    let lsp_group = Flex::default().with_label("⚙️ LSP").column();
    let mut lsp_display = TextDisplay::default();
    let lsp_buffer = TextBuffer::default();
    lsp_display.set_buffer(lsp_buffer.clone());
    lsp_display.set_text_font(Font::Courier);
    lsp_display.set_text_size(13);
    let mut lsp_buf_mut = lsp_buffer.clone();
    lsp_buf_mut.set_text("LSP Diagnostics & Language Server Output Ready...\n");
    lsp_group.resizable(&lsp_display);
    lsp_group.end();

    // 3. Find Functions View
    let fn_group = Flex::default().with_label("🔍 Functions").column();
    let mut fn_display = TextDisplay::default();
    let fn_buffer = TextBuffer::default();
    fn_display.set_buffer(fn_buffer.clone());
    fn_display.set_text_font(Font::Courier);
    fn_display.set_text_size(13);
    let mut fn_buf_mut = fn_buffer.clone();
    fn_buf_mut.set_text("Symbol Navigator / Function Outline View...\n");
    fn_group.resizable(&fn_display);
    fn_group.end();

    // 4. Git & GitHub View
    let git_group = Flex::default().with_label("🐙 Git").column();
    let mut git_display = TextDisplay::default();
    let git_buffer = TextBuffer::default();
    git_display.set_buffer(git_buffer.clone());
    git_display.set_text_font(Font::Courier);
    git_display.set_text_size(13);
    let mut git_buf_mut = git_buffer.clone();
    git_buf_mut.set_text("Git Status & GitHub Actions Manager...\n");
    git_group.resizable(&git_display);
    git_group.end();

    // 5. AI Asking Workspace View
    let ai_ask_group = Flex::default().with_label("🤖 AI Ask").column();
    let mut ai_ask_display = TextDisplay::default();
    let ai_ask_buffer = TextBuffer::default();
    ai_ask_display.set_buffer(ai_ask_buffer.clone());
    ai_ask_display.set_text_font(Font::Helvetica);
    ai_ask_display.set_text_size(14);
    let mut ai_ask_buf_mut = ai_ask_buffer.clone();
    ai_ask_buf_mut.set_text("Ask AI directly about your open code workspace...\n");
    ai_ask_group.resizable(&ai_ask_display);
    ai_ask_group.end();

    ide_center_tabs.end();
    ide_workspace_flex.resizable(&ide_center_tabs);

    // Terminal Beneath
    let mut term_display = TextDisplay::default();
    let term_buffer = TextBuffer::default();
    let mut term_buf_mut = term_buffer.clone();
    term_buf_mut.set_text("Custard Integrated Terminal Ready.\n");
    term_display.set_buffer(term_buffer.clone());
    term_display.set_text_font(Font::Courier);
    term_display.set_text_size(13);
    term_display.wrap_mode(WrapMode::AtBounds, 0);
    ide_workspace_flex.fixed(&term_display, 160);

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
    ide_workspace_flex.fixed(&term_input_row, 36);

    ide_workspace_flex.end();

    tabs.end();
    root_flex.resizable(&tabs);
    root_flex.end();
    wind.end();
    wind.make_resizable(true);
    wind.show();

    // Mode Switcher Callback
    {
        let mut t_c = tabs;
        let ai_c = ai_chat_flex;
        let ide_c = ide_workspace_flex;
        let mut ai_grp = ai_menu_group;
        let mut ide_grp = ide_menu_group;

        mode_menu.set_callback(move |m| match m.value() {
            0 => {
                let _ = t_c.set_value(&ai_c);
                ai_grp.show();
                ide_grp.hide();
            }
            1 => {
                let _ = t_c.set_value(&ide_c);
                ai_grp.hide();
                ide_grp.show();
            }
            _ => {}
        });
    }

    // Wiring up IDE Sidebar Feature Buttons to the Central Tabs (Cloned to avoid move errors)
    {
        let mut tabs_c = ide_center_tabs.clone();
        let lsp_c = lsp_group.clone();
        lsp_btn.set_callback(move |_| {
            let _ = tabs_c.set_value(&lsp_c);
        });
    }
    {
        let mut tabs_c = ide_center_tabs.clone();
        let fn_c = fn_group.clone();
        find_fn_btn.set_callback(move |_| {
            let _ = tabs_c.set_value(&fn_c);
        });
    }
    {
        let mut tabs_c = ide_center_tabs.clone();
        let git_c = git_group.clone();
        git_btn.set_callback(move |_| {
            let _ = tabs_c.set_value(&git_c);
        });
    }
    {
        let mut tabs_c = ide_center_tabs.clone();
        let ai_c = ai_ask_group.clone();
        ai_ask_btn.set_callback(move |_| {
            let _ = tabs_c.set_value(&ai_c);
        });
    }

    let (sender, receiver) = app::channel::<AppEvent>();

    // File Sharing Button Handler
    {
        let msg_in = msg_input.clone();
        share_file_btn.set_callback(move |_| {
            if let Some(path) = dialog::file_chooser("Attach File", "*.*", "", true) {
                let mut msg_in_mut = msg_in.clone();
                msg_in_mut.set_value(&format!("[Attached: {}]", path));
            }
        });
    }

    // File Open Handler
    {
        let buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let status = file_status_label.clone();
        open_btn.set_callback(move |_| {
            if let Some(path) = dialog::file_chooser("Open Source File", "*.*", "", true) {
                if let Ok(content) = fs::read_to_string(&path) {
                    let mut buf_mut = buf.clone();
                    buf_mut.set_text(&content);
                    *path_ref.borrow_mut() = Some(path.clone());
                    let mut status_mut = status.clone();
                    status_mut.set_label(&format!("Editing: {}", path));
                }
            }
        });
    }

    // File Save Handler
    {
        let buf = code_buffer.clone();
        let path_ref = current_file_path.clone();
        let status = file_status_label.clone();
        save_btn.set_callback(move |_| {
            let path = if let Some(p) = path_ref.borrow().as_ref() {
                p.clone()
            } else {
                match dialog::file_chooser("Save File As", "*.*", "", false) {
                    Some(p) => {
                        *path_ref.borrow_mut() = Some(p.clone());
                        p
                    }
                    None => return,
                }
            };
            let _ = fs::write(&path, buf.text());
            let mut status_mut = status.clone();
            status_mut.set_label(&format!("Saved: {}", path));
        });
    }

    // Terminal runner
    {
        let t_in = term_input.clone();
        let t_buf = term_buffer.clone();
        let s = sender;
        term_run_btn.set_callback(move |_| {
            let cmd = t_in.value().trim().to_string();
            if !cmd.is_empty() {
                let mut mut_t_in = t_in.clone();
                mut_t_in.set_value("");
                let mut t_buf_mut = t_buf.clone();
                t_buf_mut.append(&format!("$ {}\n", cmd));
                spawn_shell_command(cmd, s);
            }
        });
    }

    // Chat History Selector Callback
    {
        let data_c = data.clone();
        let disp = chat_display.clone();
        let buf = chat_buffer.clone();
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
                let new_msgs = vec![Message {
                    role: "system".to_owned(),
                    content: json!("You are a helpful assistant."),
                }];
                save_chat_to_disk(&filename, &new_msgs);
                data_c.borrow_mut().messages = new_msgs;
                let mut disp_mut = disp.clone();
                let mut buf_mut = buf.clone();
                render_messages(&mut disp_mut, &mut buf_mut, &data_c.borrow().messages);
            } else if let Some(text) = m.text(idx) {
                if let Some(msgs) = load_chat_from_disk(&text) {
                    *chat_file_c.borrow_mut() = text;
                    data_c.borrow_mut().messages = msgs;
                    let mut disp_mut = disp.clone();
                    let mut buf_mut = buf.clone();
                    render_messages(&mut disp_mut, &mut buf_mut, &data_c.borrow().messages);
                }
            }
        });
    }

    // Send Chat Message
    let trigger_send = {
        let data_c = data.clone();
        let msg_in = msg_input.clone();
        let url_in = url_input.clone();
        let key_in = key_input.clone();
        let model_in = model_input.clone();
        let disp = chat_display.clone();
        let buf = chat_buffer.clone();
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
            }

            let (url, key, model, history, format) = {
                let mut d = data_c.borrow_mut();
                d.messages.push(Message {
                    role: "user".to_owned(),
                    content: json!(text),
                });
                save_chat_to_disk(&chat_file_c.borrow(), &d.messages);
                let mut disp_mut = disp.clone();
                let mut buf_mut = buf.clone();
                render_messages(&mut disp_mut, &mut buf_mut, &d.messages);
                (
                    d.api_url.clone(),
                    d.api_key.clone(),
                    d.model.clone(),
                    d.messages.clone(),
                    d.endpoint_format.clone(),
                )
            };

            let mut msg_in_mut = msg_in.clone();
            msg_in_mut.set_value("");
            thread::spawn(move || {
                let res = send_chat_request(&url, &key, &model, &history, &format);
                s.send(AppEvent::ChatResult(res));
            });
        }
    };

    {
        let send_fn = trigger_send.clone();
        send_btn.set_callback(move |_| send_fn());
    }
    {
        let send_fn = trigger_send;
        msg_input.handle(move |_, ev| {
            if ev == Event::KeyDown && app::event_key() == Key::Enter {
                let fn_mut = send_fn.clone();
                fn_mut();
                true
            } else {
                false
            }
        });
    }

    // Theme Selector Callback
    {
        let wind_c = wind.clone();
        let root_c = root_flex.clone();
        let menu_c = menu_bar.clone();
        let chat_disp_c = chat_display.clone();
        let term_disp_c = term_display.clone();
        let editor_c = code_editor.clone();

        theme_choice.set_callback(move |choice| {
            let p = palette_for(choice.value());
            let mut w = wind_c.clone();
            let mut r = root_c.clone();
            let mut mb = menu_c.clone();
            let mut cd = chat_disp_c.clone();
            let mut td = term_disp_c.clone();
            let mut ed = editor_c.clone();

            w.set_color(p.bg);
            r.set_color(p.bg);
            mb.set_color(p.panel_bg);
            cd.set_color(p.chat_bg);
            cd.set_text_color(p.primary_text);
            td.set_color(p.terminal_bg);
            td.set_text_color(p.terminal_normal_text);
            ed.set_color(p.editor_bg);
            ed.set_text_color(p.primary_text);
            w.redraw();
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
                        Ok(reply) => d.messages.push(Message {
                            role: "assistant".to_owned(),
                            content: json!(reply),
                        }),
                        Err(err) => d.messages.push(Message {
                            role: "system".to_owned(),
                            content: json!(format!("⚠️ {}", err)),
                        }),
                    }
                    save_chat_to_disk(&chat_file_ref.borrow(), &d.messages);
                    save_to_disk(&d);
                    let mut chat_disp_mut = chat_display.clone();
                    let mut chat_buf_mut = chat_buffer.clone();
                    render_messages(&mut chat_disp_mut, &mut chat_buf_mut, &d.messages);
                }
                AppEvent::TerminalOutput(output) => {
                    let mut term_buf_mut = term_buffer.clone();
                    term_buf_mut.append(&format!("{}\n", output));
                    let len = term_buf_mut.length();
                    let mut term_disp_mut = term_display.clone();
                    term_disp_mut.set_insert_position(len);
                    term_disp_mut.show_insert_position();
                }
            }
        }
    }
}
