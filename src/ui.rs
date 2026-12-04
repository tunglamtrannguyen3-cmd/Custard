// src/ui.rs
use crate::colors::palette_for;
use crate::engine::{
    find_functions_in_code, list_saved_chats, load_chat_from_disk, load_from_disk, run_git_command,
    save_chat_to_disk, save_to_disk, sync_system_prompt, AppEvent, EngineCommand, EngineHandle,
    Message, SavedData,
};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Event, Font, Key},
    frame::Frame,
    group::{Flex, Tabs},
    input::{Input, SecretInput},
    menu::Choice,
    prelude::*,
    text::{TextBuffer, TextDisplay, TextEditor, WrapMode},
    window::Window,
};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

const MENU_WIDTH: i32 = 220;
const SMALL_HEIGHT: i32 = 160;

fn render_chat(disp: &mut TextDisplay, buf: &mut TextBuffer, msgs: &[Message]) {
    let mut out = String::new();
    for m in msgs {
        let txt = match &m.content {
            Value::String(s) => s.clone(),
            Value::Array(arr) => arr
                .iter()
                .filter_map(|item| {
                    if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                        item.get("text")
                            .and_then(|text| text.as_str())
                            .map(str::to_owned)
                    } else if item.get("type").and_then(|t| t.as_str()) == Some("image_url") {
                        Some("[Attached Image/File]".to_owned())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if m.role == "system" && !txt.starts_with("⚠️") {
            continue;
        }
        let who = if m.role == "user" {
            "🧑 You"
        } else {
            "🍮 Custard"
        };
        out.push_str(&format!(
            "{}\n{}\n────────────────────\n\n",
            who,
            txt.trim()
        ));
    }
    buf.set_text(&out);
    disp.set_insert_position(buf.length());
    disp.show_insert_position();
}

pub fn run_app() {
    let in_flight = Rc::new(RefCell::new(false));
    let discard_next_chat_result = Rc::new(RefCell::new(false));

    let data = Rc::new(RefCell::new(load_from_disk()));
    let current_chat_file = Rc::new(RefCell::new("default_chat.json".to_owned()));
    if let Some(messages) = load_chat_from_disk("default_chat.json") {
        data.borrow_mut().messages = messages;
    } else {
        let prompt = data.borrow().system_prompt.clone();
        let messages = vec![Message {
            role: "system".to_owned(),
            content: json!(prompt),
        }];
        data.borrow_mut().messages = messages.clone();
        save_chat_to_disk("default_chat.json", &messages);
    }
    let open_path: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let doc_version = Rc::new(RefCell::new(1u32));

    let app = app::App::default().with_scheme(app::Scheme::Gtk);
    let mut wind = Window::default().with_size(1200, 760).with_label("Custard");

    let mut root = Flex::default_fill().row();
    root.set_margin(8);
    root.set_spacing(8);

    // =========================================================
    // LEFT MENU (Same width & structure in both modes)
    // =========================================================
    let mut menu = Flex::default().column();
    menu.set_margin(6);
    menu.set_spacing(6);

    let title = Frame::default()
        .with_label("🍮 Custard")
        .with_align(Align::Center | Align::Inside);
    menu.fixed(&title, 28);

    let mut switch = Choice::default();
    switch.add_choice("💬 AI Chat|💻 IDE");
    switch.set_value(0);
    menu.fixed(&switch, 30);

    // AI Menu: 4 Boxes (API Key, API URL, Models, System Prompt) + History
    let mut ai_menu = Flex::default().column();
    ai_menu.set_spacing(4);

    let l1 = Frame::default()
        .with_label("API Key:")
        .with_align(Align::Left | Align::Inside);
    ai_menu.fixed(&l1, 16);
    let mut key_in = SecretInput::default();
    key_in.set_value(&data.borrow().api_key);
    ai_menu.fixed(&key_in, 26);

    let l2 = Frame::default()
        .with_label("API URL:")
        .with_align(Align::Left | Align::Inside);
    ai_menu.fixed(&l2, 16);
    let mut url_in = Input::default();
    url_in.set_value(&data.borrow().api_url);
    ai_menu.fixed(&url_in, 26);

    let l3 = Frame::default()
        .with_label("Models:")
        .with_align(Align::Left | Align::Inside);
    ai_menu.fixed(&l3, 16);
    let mut model_in = Input::default();
    model_in.set_value(&data.borrow().model);
    ai_menu.fixed(&model_in, 26);

    let l4 = Frame::default()
        .with_label("System Prompt:")
        .with_align(Align::Left | Align::Inside);
    ai_menu.fixed(&l4, 16);
    let mut sys_in = Input::default();
    sys_in.set_value(&data.borrow().system_prompt);
    ai_menu.fixed(&sys_in, 26);

    let chat_hist_label = Frame::default()
        .with_label("Chat History:")
        .with_align(Align::Left | Align::Inside);
    ai_menu.fixed(&chat_hist_label, 16);
    let mut chat_history_menu = Choice::default();
    let refresh_chat_list = |menu: &mut Choice| {
        let mut choices = vec!["➕ New Chat".to_owned()];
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
    ai_menu.fixed(&chat_history_menu, 28);

    let mut clear_btn = Button::default().with_label("Clear Chat");
    ai_menu.fixed(&clear_btn, 28);
    ai_menu.end();
    menu.fixed(&ai_menu, 270);

    // IDE Menu: Compact Toolbox (Git, LSP, File, Music, Save, Functions, AI Chat)
    let mut ide_menu = Flex::default().column();
    ide_menu.set_spacing(6);

    let mut r1 = Flex::default().row();
    r1.set_spacing(6);
    let mut git_btn = Button::default().with_label("🐙 Git");
    let mut lsp_btn = Button::default().with_label("⚙️ LSP");
    r1.end();
    ide_menu.fixed(&r1, 30);

    let mut r2 = Flex::default().row();
    r2.set_spacing(6);
    let mut file_btn = Button::default().with_label("📂 File");
    let mut music_btn = Button::default().with_label("🎵 Music");
    r2.end();
    ide_menu.fixed(&r2, 30);

    let mut r3 = Flex::default().row();
    r3.set_spacing(6);
    let mut save_btn = Button::default().with_label("💾 Save");
    let mut find_fn_btn = Button::default().with_label("🔍 Functions");
    r3.end();
    ide_menu.fixed(&r3, 30);

    let mut ide_ai_btn = Button::default().with_label("🤖 Toggle AI Panel");
    ide_menu.fixed(&ide_ai_btn, 30);

    let mut status_lbl = Frame::default()
        .with_label("Ready")
        .with_align(Align::Left | Align::Inside | Align::Wrap);
    ide_menu.resizable(&status_lbl);
    ide_menu.end();
    ide_menu.hide();
    menu.fixed(&ide_menu, 270);

    let spacer = Frame::default();
    menu.resizable(&spacer);

    let mut theme_choice = Choice::default();
    theme_choice.add_choice("Serenity Light|Serenity Dark");
    theme_choice.set_value(0);
    menu.fixed(&theme_choice, 28);

    menu.end();
    root.fixed(&menu, MENU_WIDTH);

    // =========================================================
    // RIGHT AREA (Same Big Screen + Same Small Screen sizes)
    // =========================================================
    let mut right = Flex::default().column();
    right.set_spacing(8);

    // Top Big Screen (Identical size in both modes)
    let mut big = Flex::default().row();
    big.set_spacing(8);

    let mut chat_disp = TextDisplay::default();
    let mut chat_buf = TextBuffer::default();
    chat_disp.set_buffer(chat_buf.clone());
    chat_disp.set_text_font(Font::Helvetica);
    chat_disp.set_text_size(14);
    chat_disp.wrap_mode(WrapMode::AtBounds, 0);
    big.resizable(&chat_disp);

    // IDE Tabs (Editor, LSP, Functions, Git) — single clean owner for editor
    let mut ide_tabs = Tabs::default();

    let editor_group = Flex::default().with_label("📝 Editor").column();
    let mut editor = TextEditor::default();
    let mut code_buf = TextBuffer::default();
    editor.set_buffer(code_buf.clone());
    editor.set_text_font(Font::Courier);
    editor.set_text_size(14);
    editor_group.resizable(&editor);
    editor_group.end();

    let lsp_group = Flex::default().with_label("⚙️ LSP").column();
    let mut lsp_disp = TextDisplay::default();
    let mut lsp_buf = TextBuffer::default();
    lsp_buf.set_text("LSP Diagnostics & Language Server Output Ready...\n");
    lsp_disp.set_buffer(lsp_buf.clone());
    lsp_disp.set_text_font(Font::Courier);
    lsp_disp.set_text_size(13);
    lsp_group.resizable(&lsp_disp);
    lsp_group.end();

    let fn_group = Flex::default().with_label("🔍 Functions").column();
    let mut fn_disp = TextDisplay::default();
    let mut fn_buf = TextBuffer::default();
    fn_buf.set_text("Symbol Navigator / Function Outline View...\n");
    fn_disp.set_buffer(fn_buf.clone());
    fn_disp.set_text_font(Font::Courier);
    fn_disp.set_text_size(13);
    fn_group.resizable(&fn_disp);
    fn_group.end();

    let git_group = Flex::default().with_label("🐙 Git").column();
    let mut git_disp = TextDisplay::default();
    let mut git_buf = TextBuffer::default();
    git_buf.set_text("Git Status & Repository Summary...\n");
    git_disp.set_buffer(git_buf.clone());
    git_disp.set_text_font(Font::Courier);
    git_disp.set_text_size(13);
    git_group.resizable(&git_disp);
    git_group.end();

    ide_tabs.end();
    ide_tabs.hide();

    // Side-by-side AI Chat Panel inside IDE mode
    let mut ide_chat = TextDisplay::default();
    ide_chat.set_buffer(chat_buf.clone());
    ide_chat.set_text_font(Font::Helvetica);
    ide_chat.set_text_size(13);
    ide_chat.wrap_mode(WrapMode::AtBounds, 0);
    ide_chat.hide();

    render_chat(&mut chat_disp, &mut chat_buf, &data.borrow().messages);
    big.end();
    right.resizable(&big);

    // Bottom Small Screen (Fixed SMALL_HEIGHT in both modes)
    let mut small = Flex::default().column();

    // AI Mode Small Box: Prompt Input + Attach + Send
    let mut chat_box = Flex::default().column();
    chat_box.set_spacing(6);
    let mut msg_in = Input::default();
    chat_box.resizable(&msg_in);
    let mut send_row = Flex::default().row();
    let mut share_file_btn = Button::default().with_label("📎");
    send_row.fixed(&share_file_btn, 40);
    let send_spacer = Frame::default();
    send_row.resizable(&send_spacer);
    let mut send_btn = Button::default().with_label("Send ⏎");
    send_row.fixed(&send_btn, 95);
    send_row.end();
    chat_box.fixed(&send_row, 32);
    chat_box.end();
    small.fixed(&chat_box, SMALL_HEIGHT);

    // IDE Mode Small Box: Terminal + Run / Ask AI
    let mut term_box = Flex::default().column();
    term_box.set_spacing(4);

    let mut term_disp = TextDisplay::default();
    let mut term_buf = TextBuffer::default();
    term_buf.set_text("Terminal & LSP Ready.\n");
    term_disp.set_buffer(term_buf.clone());
    term_disp.set_text_font(Font::Courier);
    term_disp.set_text_size(13);
    term_disp.wrap_mode(WrapMode::AtBounds, 0);
    term_box.resizable(&term_disp);

    let mut term_row = Flex::default().row();
    term_row.set_spacing(6);
    let mut term_in = Input::default();
    term_in.set_text_font(Font::Courier);
    term_row.resizable(&term_in);
    let mut term_run = Button::default().with_label("Run");
    term_row.fixed(&term_run, 65);
    let mut ask_ai_btn = Button::default().with_label("🤖 Ask AI");
    term_row.fixed(&ask_ai_btn, 85);
    term_row.end();
    term_box.fixed(&term_row, 32);

    term_box.end();
    term_box.hide();
    small.fixed(&term_box, SMALL_HEIGHT);

    small.end();
    right.fixed(&small, SMALL_HEIGHT);
    right.end();

    root.resizable(&right);
    root.end();
    wind.end();
    wind.make_resizable(true);
    wind.show();

    let (tx, rx) = app::channel::<AppEvent>();
    let engine = EngineHandle::spawn(tx);

    {
        let mut msg = msg_in.clone();
        share_file_btn.set_callback(move |_| {
            if let Some(path) = dialog::file_chooser("Attach File", "*.*", "", true) {
                msg.set_value(&format!("[Attached: {}]", path));
            }
        });
    }

    // Sync editor changes to live LSP
    {
        let mut buf = code_buf.clone();
        let buf_for_cb = code_buf.clone();
        let op = open_path.clone();
        let ver = doc_version.clone();
        let eng = engine.clone();
        buf.add_modify_callback(move |_, inserted, deleted, _, _| {
            if inserted > 0 || deleted > 0 {
                if let Some(p) = op.borrow().as_ref() {
                    let mut v = ver.borrow_mut();
                    *v += 1;
                    eng.send(EngineCommand::LspChangeFile {
                        path: p.clone(),
                        version: *v,
                        text: buf_for_cb.text(),
                    });
                }
            }
        });
    }

    // Mode Switch (AI Chat <-> IDE) — Keeps identical panel dimensions
    {
        let ( m, mut am, mut im) = (menu.clone(), ai_menu.clone(), ide_menu.clone());
        let ( b, mut cd, mut it, mut ic) = (
            big.clone(),
            chat_disp.clone(),
            ide_tabs.clone(),
            ide_chat.clone(),
        );
        let ( s, mut cb, mut tb, mut w) = (
            small.clone(),
            chat_box.clone(),
            term_box.clone(),
            wind.clone(),
        );
        switch.set_callback(move |c| {
            if c.value() == 0 {
                am.show();
                im.hide();
                cd.show();
                it.hide();
                ic.hide();
                b.resizable(&cd);
                cb.show();
                tb.hide();
            } else {
                am.hide();
                im.show();
                cd.hide();
                it.show();
                b.resizable(&it);
                cb.hide();
                tb.show();
            }
            m.recalc();
            b.recalc();
            s.recalc();
            w.redraw();
        });
    }

    // Toggle AI Side Panel on IDE Side
    {
        let (mut b, it, mut ic, mut w) = (
            big.clone(),
            ide_tabs.clone(),
            ide_chat.clone(),
            wind.clone(),
        );
        ide_ai_btn.set_callback(move |_| {
            if ic.visible() {
                ic.hide();
            } else {
                ic.show();
                b.fixed(&ic, 380);
            }
            b.resizable(&it);
            b.recalc();
            w.redraw();
        });
    }

    // IDE Toolbox: Git, LSP, Functions, File, Save, Music
    {
        let mut tb = term_buf.clone();
        let mut st = status_lbl.clone();
        let mut gd = git_disp.clone();
        let mut gb = git_buf.clone();
        let mut tabs = ide_tabs.clone();
        let git_tab = git_group.clone();
        git_btn.set_callback(move |_| {
            let out = run_git_command(&["status", "-sb"]);
            let log = run_git_command(&["log", "-n", "5", "--oneline"]);
            let combined = format!("=== STATUS ===\n{}\n\n=== RECENT COMMITS ===\n{}", out.trim(), log.trim());
            tb.append(&format!("\n[Git]\n{}\n", out.trim()));
            gb.set_text(&combined);
            gd.set_insert_position(gb.length());
            gd.show_insert_position();
            let _ = tabs.set_value(&git_tab);
            st.set_label("Git: checked");
        });
    }
    {
        let eng = engine.clone();
        let mut st = status_lbl.clone();
        let mut tabs = ide_tabs.clone();
        let lsp_tab = lsp_group.clone();
        lsp_btn.set_callback(move |_| {
            let dir = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| ".".to_string());
            st.set_label("LSP: starting...");
            let _ = tabs.set_value(&lsp_tab);
            eng.send(EngineCommand::StartLsp { workspace_dir: dir });
        });
    }
    {
        let cb = code_buf.clone();
        let mut fd = fn_disp.clone();
        let mut fb = fn_buf.clone();
        let mut tabs = ide_tabs.clone();
        let fn_tab = fn_group.clone();
        find_fn_btn.set_callback(move |_| {
            let symbols = find_functions_in_code(&cb.text());
            fb.set_text(&symbols.join("\n"));
            fd.set_insert_position(fb.length());
            fd.show_insert_position();
            let _ = tabs.set_value(&fn_tab);
        });
    }
    {
        let (mut cb, op, ver, mut st, eng) = (
            code_buf.clone(),
            open_path.clone(),
            doc_version.clone(),
            status_lbl.clone(),
            engine.clone(),
        );
        let mut tabs = ide_tabs.clone();
        let ed_tab = editor_group.clone();
        file_btn.set_callback(move |_| {
            if let Some(p) = dialog::file_chooser("Open File", "*.*", "", true) {
                match fs::read_to_string(&p) {
                    Ok(txt) => {
                        cb.set_text(&txt);
                        *op.borrow_mut() = Some(p.clone());
                        *ver.borrow_mut() = 1;
                        st.set_label(&p);
                        let _ = tabs.set_value(&ed_tab);
                        eng.send(EngineCommand::LspOpenFile { path: p, text: txt });
                    }
                    Err(e) => {
                        let msg = format!("Failed to open {}: {}", p, e);
                        st.set_label(&msg);
                        dialog::alert_default(&msg);
                    }
                }
            }
        });
    }
    {
        let (cb, op, mut st) = (code_buf.clone(), open_path.clone(), status_lbl.clone());
        save_btn.set_callback(move |_| {
            let path = op.borrow().clone().or_else(|| {
                let p = dialog::file_chooser("Save As", "*.*", "", false)?;
                *op.borrow_mut() = Some(p.clone());
                Some(p)
            });
            if let Some(p) = path {
                match fs::write(&p, cb.text()) {
                    Ok(()) => st.set_label(&format!("Saved: {}", p)),
                    Err(e) => {
                        let msg = format!("Failed to save {}: {}", p, e);
                        st.set_label(&msg);
                        dialog::alert_default(&msg);
                    }
                }
            }
        });
    }
    {
        let (mut st, eng) = (status_lbl.clone(), engine.clone());
        music_btn.set_callback(move |_| {
            if let Some(p) = dialog::file_chooser("Play Music", "*.{mp3,wav,ogg,flac}", "", false) {
                st.set_label(&format!("🎵 {}", p));
                let cmd = if cfg!(target_os = "macos") {
                    format!("afplay \"{}\"", p)
                } else if cfg!(windows) {
                    format!("start \"\" \"{}\"", p)
                } else {
                    format!("ffplay -nodisp -autoexit \"{}\"", p)
                };
                eng.send(EngineCommand::RunShell(cmd));
            }
        });
    }

    // Shared AI Send Function
    let send_ai = {
        let (d, ki, ui, mi, si, chat_file, eng) = (
            data.clone(),
            key_in.clone(),
            url_in.clone(),
            model_in.clone(),
            sys_in.clone(),
            current_chat_file.clone(),
            engine.clone(),
        );
        let (inf, discard, mut sb, mut aib, mut st) = (
            in_flight.clone(),
            discard_next_chat_result.clone(),
            send_btn.clone(),
            ask_ai_btn.clone(),
            status_lbl.clone(),
        );
        let (mut cd, mut ic, mut cb) = (chat_disp.clone(), ide_chat.clone(), chat_buf.clone());

        move |prompt: String| {
            if prompt.trim().is_empty() {
                return;
            }
            if *inf.borrow() {
                st.set_label("Wait for current AI reply...");
                return;
            }
            *inf.borrow_mut() = true;
            *discard.borrow_mut() = false;
            sb.deactivate();
            aib.deactivate();

            let snapshot: SavedData = {
                let mut state = d.borrow_mut();
                state.api_key = ki.value();
                state.api_url = ui.value();
                state.model = mi.value();
                let sys_prompt = si.value();
                state.system_prompt = sys_prompt.clone();
                sync_system_prompt(&mut state.messages, &sys_prompt);
                state.messages.push(Message {
                    role: "user".into(),
                    content: json!(prompt.trim()),
                });
                save_chat_to_disk(&chat_file.borrow(), &state.messages);
                save_to_disk(&state);
                render_chat(&mut cd, &mut cb, &state.messages);
                render_chat(&mut ic, &mut cb, &state.messages);
                state.clone()
            };

            eng.send(EngineCommand::SendChat {
                url: snapshot.api_url,
                api_key: snapshot.api_key,
                model: snapshot.model,
                messages: snapshot.messages,
                format: snapshot.endpoint_format,
                enable_tools: snapshot.enable_local_tools,
            });
        }
    };

    // Send from AI Chat Input (Button + Enter)
    {
        let (mut inp, mut f) = (msg_in.clone(), send_ai.clone());
        send_btn.set_callback(move |_| {
            let t = inp.value();
            inp.set_value("");
            f(t);
        });
    }
    {
        let (mut inp, mut f) = (msg_in.clone(), send_ai.clone());
        msg_in.handle(move |_, ev| {
            if ev == Event::KeyDown && app::event_key() == Key::Enter {
                let t = inp.value();
                inp.set_value("");
                f(t);
                true
            } else {
                false
            }
        });
    }

    // Ask AI from IDE Side
    {
        let (mut ti, cb, mut b, mut ic, mut f, mut w) = (
            term_in.clone(),
            code_buf.clone(),
            big.clone(),
            ide_chat.clone(),
            send_ai,
            wind.clone(),
        );
        ask_ai_btn.set_callback(move |_| {
            if !ic.visible() {
                ic.show();
                b.fixed(&ic, 380);
                b.recalc();
                w.redraw();
            }
            let q = ti.value().trim().to_string();
            ti.set_value("");
            let code = cb.text();
            let prompt = if code.trim().is_empty() {
                q
            } else if q.is_empty() {
                format!("Review this code:\n```\n{}\n```", code)
            } else {
                format!("{}\n\nCode:\n```\n{}\n```", q, code)
            };
            f(prompt);
        });
    }

    // Run Shell Command from IDE Bottom Bar
    {
        let (mut ti, eng) = (term_in.clone(), engine);
        term_run.set_callback(move |_| {
            let c = ti.value().trim().to_string();
            if !c.is_empty() {
                ti.set_value("");
                eng.send(EngineCommand::RunShell(c));
            }
        });
    }

    // Clear Chat
    {
        let (d, inf, discard, chat_file, mut cd, mut ic, mut cb) = (
            data.clone(),
            in_flight.clone(),
            discard_next_chat_result.clone(),
            current_chat_file.clone(),
            chat_disp.clone(),
            ide_chat.clone(),
            chat_buf.clone(),
        );
        clear_btn.set_callback(move |_| {
            let mut state = d.borrow_mut();
            if *inf.borrow() {
                *discard.borrow_mut() = true;
            }
            let system_prompt = state.system_prompt.clone();
            state.messages.clear();
            state.messages.push(Message {
                role: "system".into(),
                content: json!(system_prompt),
            });
            save_chat_to_disk(&chat_file.borrow(), &state.messages);
            save_to_disk(&state);
            render_chat(&mut cd, &mut cb, &state.messages);
            render_chat(&mut ic, &mut cb, &state.messages);
        });
    }

    // Chat History
    {
        let (d, chat_file, mut menu, mut cd, mut ic, mut cb) = (
            data.clone(),
            current_chat_file.clone(),
            chat_history_menu.clone(),
            chat_disp.clone(),
            ide_chat.clone(),
            chat_buf.clone(),
        );
        menu.set_callback(move |choice| {
            let idx = choice.value();
            if idx == 0 {
                let filename = format!(
                    "chat_{}.json",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs()
                );
                let mut state = d.borrow_mut();
                let messages = vec![Message {
                    role: "system".to_owned(),
                    content: json!(state.system_prompt.clone()),
                }];
                state.messages = messages.clone();
                *chat_file.borrow_mut() = filename.clone();
                save_chat_to_disk(&filename, &messages);
                save_to_disk(&state);
                render_chat(&mut cd, &mut cb, &state.messages);
                render_chat(&mut ic, &mut cb, &state.messages);
            } else if let Some(filename) = choice.text(idx) {
                if let Some(messages) = load_chat_from_disk(&filename) {
                    let mut state = d.borrow_mut();
                    state.messages = messages.clone();
                    *chat_file.borrow_mut() = filename.clone();
                    save_to_disk(&state);
                    render_chat(&mut cd, &mut cb, &state.messages);
                    render_chat(&mut ic, &mut cb, &state.messages);
                }
            }

            let mut choices = vec!["➕ New Chat".to_owned()];
            for name in list_saved_chats() {
                if !choices.contains(&name) {
                    choices.push(name);
                }
            }
            choice.clear();
            choice.add_choice(&choices.join("|"));
            choice.set_value(idx);
        });
    }

    // Theme Selector using ThemePalette from colors.rs
    {
        let (mut w, mut r, mut m, mut cd, mut ic, mut ed, mut td, mut ld, mut fd, mut gd) = (
            wind.clone(),
            root.clone(),
            menu.clone(),
            chat_disp.clone(),
            ide_chat.clone(),
            editor.clone(),
            term_disp.clone(),
            lsp_disp.clone(),
            fn_disp.clone(),
            git_disp.clone(),
        );
        let (mut mi, mut ti, mut sb, mut trb, mut aib) = (
            msg_in.clone(),
            term_in.clone(),
            send_btn.clone(),
            term_run.clone(),
            ask_ai_btn.clone(),
        );
        theme_choice.set_callback(move |c| {
            let p = palette_for(c.value());
            w.set_color(p.bg);
            r.set_color(p.bg);
            m.set_color(p.panel_bg);

            cd.set_color(p.chat_bg);
            cd.set_text_color(p.primary_text);
            cd.set_selection_color(p.selection);

            ic.set_color(p.chat_bg);
            ic.set_text_color(p.primary_text);
            ic.set_selection_color(p.selection);

            ed.set_color(p.editor_bg);
            ed.set_text_color(p.primary_text);
            ed.set_selection_color(p.selection);

            ld.set_color(p.terminal_bg);
            ld.set_text_color(p.terminal_normal_text);
            ld.set_selection_color(p.terminal_selection);
            fd.set_color(p.terminal_bg);
            fd.set_text_color(p.terminal_normal_text);
            fd.set_selection_color(p.terminal_selection);
            gd.set_color(p.terminal_bg);
            gd.set_text_color(p.terminal_normal_text);
            gd.set_selection_color(p.terminal_selection);

            td.set_color(p.terminal_bg);
            td.set_text_color(p.terminal_normal_text);
            td.set_selection_color(p.terminal_selection);

            mi.set_color(p.input_bg);
            mi.set_text_color(p.input_text);
            ti.set_color(p.input_bg);
            ti.set_text_color(p.input_text);

            sb.set_color(p.send_button);
            sb.set_label_color(p.send_button_text);
            trb.set_color(p.primary_button);
            trb.set_label_color(p.primary_button_text);
            aib.set_color(p.secondary_button);
            aib.set_label_color(p.secondary_button_text);

            w.redraw();
        });
    }
    theme_choice.do_callback();

    // Main Event Loop
    while app.wait() {
        if let Some(ev) = rx.recv() {
            match ev {
                AppEvent::ChatResult(res) => {
                    let was_in_flight = std::mem::replace(&mut *in_flight.borrow_mut(), false);
                    send_btn.activate();
                    ask_ai_btn.activate();

                    if *discard_next_chat_result.borrow() {
                        *discard_next_chat_result.borrow_mut() = false;
                        continue;
                    }

                    if !was_in_flight {
                        continue;
                    }

                    let mut state = data.borrow_mut();
                    match res {
                        Ok(reply) => state.messages.push(Message {
                            role: "assistant".into(),
                            content: json!(reply),
                        }),
                        Err(err) => state.messages.push(Message {
                            role: "system".into(),
                            content: json!(format!("⚠️ {}", err)),
                        }),
                    }
                    save_chat_to_disk(&current_chat_file.borrow(), &state.messages);
                    save_to_disk(&state);
                    render_chat(&mut chat_disp, &mut chat_buf, &state.messages);
                    render_chat(&mut ide_chat, &mut chat_buf, &state.messages);
                }

                AppEvent::ToolActivity(msg) => {
                    status_lbl.set_label(&msg);
                    term_buf.append(&format!("{}\n", msg));
                }
                AppEvent::TerminalOutput(out) => {
                    term_buf.append(&format!("{}\n", out));
                    term_disp.set_insert_position(term_buf.length());
                    term_disp.show_insert_position();
                }
                AppEvent::LspStatus(msg) => {
                    status_lbl.set_label(&msg);
                    term_buf.append(&format!("[LSP] {}\n", msg));
                }
                AppEvent::LspDiagnostics { uri, diagnostics } => {
                    if !diagnostics.is_empty() {
                        term_buf.append(&format!("\n[LSP: {}]\n", uri));
                        lsp_buf.append(&format!("\n[LSP: {}]\n", uri));
                        for d in diagnostics {
                            term_buf.append(&format!("  Line {}: {}\n", d.line, d.message));
                            lsp_buf.append(&format!("  Line {}: {}\n", d.line, d.message));
                        }
                        lsp_disp.set_insert_position(lsp_buf.length());
                        lsp_disp.show_insert_position();
                    }
                }
                AppEvent::FileUpdatedByAi { path, content } => {
                    if open_path.borrow().as_deref() == Some(path.as_str()) {
                        code_buf.set_text(&content);
                    }
                }
            }
        }
    }
}
