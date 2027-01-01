mod engine;
mod notes;
mod paste;
mod platform;

use engine::{Engine, Event};
use gtk::{gdk, gio, glib, pango, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use notes::Note;
use std::cell::{Cell, OnceCell, RefCell};
use std::{collections::VecDeque, fs, process::Child, rc::Rc, time::Duration};

const HELP: &str = "steno [command]

  (none)      open the window
  daemon      start in the background
  start       start dictating
  stop        stop, and paste the text into the focused app
  toggle      start or stop
  panel       show or hide the quick panel
  lang        switch between English and Tamil
  quit        stop Steno";

thread_local!(static UI: OnceCell<Rc<Ui>> = const { OnceCell::new() });

fn main() -> glib::ExitCode {
    if let Some(c) = std::env::args().nth(1).filter(|c| !["open", "daemon", "start", "stop", "toggle", "panel", "lang", "quit"].contains(&c.as_str())) {
        println!("{HELP}");
        return if c.ends_with("help") || c == "-h" { glib::ExitCode::SUCCESS } else { glib::ExitCode::from(2) };
    }
    let app = gtk::Application::builder().application_id("io.github.kannan983.Steno").flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    // A second `steno` only hands its command to the one already running.
    app.connect_startup(|app| {
        let ui = Ui::new(app);
        UI.with(|u| u.set(ui).ok());
    });
    app.connect_command_line(|app, line| {
        let args = line.arguments();
        let cmd = args.get(1).and_then(|a| a.to_str()).unwrap_or("open");
        UI.with(|u| {
            let ui = u.get().unwrap();
            match cmd {
                "open" => ui.open(),
                "daemon" => {}
                "start" => ui.start(true),
                "stop" => ui.stop(),
                "toggle" => if ui.rec.get().is_some() { ui.stop() } else { ui.start(true) },
                "panel" => ui.toggle_panel(),
                "lang" => ui.switch_lang(true),
                "quit" => app.quit(),
                _ => {}
            }
            glib::ExitCode::SUCCESS
        })
    });
    app.run()
}

struct Ui {
    _hold: gio::ApplicationHoldGuard,
    css: gtk::CssProvider,
    dark: Cell<bool>,
    dark_btn: gtk::Button,
    engine: Engine,
    notes: RefCell<Vec<Note>>,
    cur: Cell<Option<i64>>,     // the open note
    filling: Cell<bool>,        // widgets are being filled by the program, not the user
    lang: RefCell<String>,
    rec: Cell<Option<bool>>,    // recording; true: paste the result into the focused app
    ending: Cell<bool>,         // the key is up, the last words are being recognized
    day: RefCell<String>,       // the steno pad's page
    player: RefCell<Option<Child>>,
    levels: RefCell<VecDeque<f32>>,
    pill_gen: Cell<u32>,

    win: gtk::ApplicationWindow,
    title: gtk::Label,
    views: gtk::Stack,
    view_btn: [gtk::ToggleButton; 2],
    lang_btn: [gtk::ToggleButton; 2],
    record: [gtk::Button; 2],
    status: gtk::Label,
    search: gtk::SearchEntry,
    list: gtk::ListBox,
    text: gtk::TextView,
    tools: gtk::Box,
    play: gtk::Button,
    sheet: gtk::Box,
    prev: gtk::Button,
    next: gtk::Button,

    panel: gtk::Window,
    panel_search: gtk::SearchEntry,
    panel_list: gtk::ListBox,
    panel_lang: gtk::Label,

    pill: gtk::Window,
    pill_text: gtk::Label,
    pill_lang: gtk::Label,
    pill_dot: gtk::Box,
    wave: gtk::DrawingArea,
}

fn hbox(gap: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, gap) }
fn vbox(gap: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, gap) }
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).build();
    if !class.is_empty() { l.add_css_class(class) }
    l
}
fn button(text: &str, tip: &str) -> gtk::Button { gtk::Button::builder().label(text).tooltip_text(tip).valign(gtk::Align::Center).build() }
fn pair(a: (&str, &str), b: (&str, &str)) -> (gtk::Box, [gtk::ToggleButton; 2]) {
    let [x, y] = [a, b].map(|(t, tip)| gtk::ToggleButton::builder().label(t).tooltip_text(tip).valign(gtk::Align::Center).build());
    y.set_group(Some(&x));
    let bx = hbox(2);
    bx.append(&x);
    bx.append(&y);
    (bx, [x, y])
}
fn scroll(w: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().child(w).vexpand(true).hexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build()
}
fn one_line(text: &str) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { "(no text)".into() } else { t }
}
fn config(name: &str) -> std::path::PathBuf { glib::user_config_dir().join("steno").join(name) }
/// The desktop's own dark / light setting; the app follows it until the user picks one.
fn system_dark() -> bool {
    let ask = || {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let args = ("org.freedesktop.appearance", "color-scheme").to_variant();
        let r = bus.call_sync(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings", "Read",
            Some(&args), None, gio::DBusCallFlags::NONE, 1000, gio::Cancellable::NONE).ok()?;
        Some(r.child_value(0).as_variant()?.as_variant()?.get::<u32>()? == 1)
    };
    ask().unwrap_or_else(|| gtk::Settings::default().is_some_and(|s| s.is_gtk_application_prefer_dark_theme()))
}
fn model_dir() -> std::path::PathBuf {
    if let Some(d) = std::env::var_os("STENO_MODELS") { return d.into() }
    let user = glib::user_data_dir().join("steno/models");
    if user.exists() { user } else { "/usr/share/steno/models".into() }
}
impl Note {
    fn time(&self) -> glib::DateTime { glib::DateTime::from_unix_local(self.ms / 1000).unwrap() }
    fn day(&self) -> String { self.time().format("%Y-%m-%d").unwrap().into() }
}
fn today() -> String { glib::DateTime::now_local().unwrap().format("%Y-%m-%d").unwrap().into() }

impl Ui {
    fn new(app: &gtk::Application) -> Rc<Ui> {
        let css = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(&gdk::Display::default().unwrap(), &css, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);

        // ---- header ----
        let title = label("Steno", "title");
        let (view_box, view_btn) = pair(("Notebook", "Ctrl+1"), ("Steno pad", "Ctrl+2"));
        let (lang_box, lang_btn) = pair(("English", "Ctrl+L"), ("தமிழ்", "Ctrl+L"));
        let record = [(); 2].map(|_| { let b = button("Record", "Ctrl+R"); b.add_css_class("record"); b });
        let bar = gtk::HeaderBar::builder().title_widget(&title).build();
        bar.pack_start(&view_box);
        let dark_btn = button("", "Ctrl+D");
        bar.pack_end(&record[0]);
        bar.pack_end(&lang_box);
        bar.pack_end(&dark_btn);

        // ---- notebook ----
        let search = gtk::SearchEntry::builder().placeholder_text("Search").tooltip_text("Ctrl+F").build();
        let list = gtk::ListBox::new();
        let side = vbox(0);
        side.add_css_class("side");
        side.set_width_request(270);
        side.append(&search);
        let sc = scroll(&list);
        sc.set_hexpand(false);
        side.append(&sc);
        let text = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).left_margin(30).right_margin(30).top_margin(14).bottom_margin(14).pixels_inside_wrap(6).build();
        text.add_css_class("note");
        let play = button("Play", "Ctrl+P");
        let copy = button("Copy", "Ctrl+Shift+C");
        let del = button("Delete", "Ctrl+Delete");
        let tools = hbox(10);
        for (w, m) in [(tools.upcast_ref::<gtk::Widget>(), 12)] { w.set_margin_start(30); w.set_margin_end(30); w.set_margin_top(m); w.set_margin_bottom(m) }
        tools.append(&play);
        let gap = hbox(0);
        gap.set_hexpand(true);
        tools.append(&gap);
        tools.append(&copy);
        tools.append(&del);
        let main = vbox(0);
        main.append(&scroll(&text));
        main.append(&tools);
        let notebook = hbox(0);
        notebook.append(&side);
        notebook.append(&main);

        // ---- steno pad ----
        let sheet = vbox(0);
        sheet.add_css_class("sheet");
        let foot = hbox(12);
        foot.add_css_class("foot");
        let (prev, next) = (button("‹ Previous", "Alt+Left"), button("Next ›", "Alt+Right"));
        let hint = label("or hold the shortcut in any app", "dim");
        hint.set_hexpand(true);
        foot.append(&record[1]);
        foot.append(&hint);
        foot.append(&prev);
        foot.append(&next);
        let pad = vbox(0);
        pad.append(&scroll(&sheet));
        pad.append(&foot);

        let views = gtk::Stack::new();
        views.add_named(&notebook, Some("notebook"));
        views.add_named(&pad, Some("pad"));
        let status = label("", "status");
        status.add_css_class("dim");
        status.set_wrap(true);
        status.set_visible(false);
        let body = vbox(0);
        body.append(&views);
        body.append(&status);
        let win = gtk::ApplicationWindow::builder().application(app).title("Steno").default_width(980).default_height(600).child(&body).hide_on_close(true).build();
        win.set_titlebar(Some(&bar));
        win.add_css_class("steno");

        // ---- quick panel ----
        let panel_search = gtk::SearchEntry::builder().placeholder_text("Search what you said").build();
        let panel_list = gtk::ListBox::new();
        let sc = scroll(&panel_list);
        sc.set_min_content_height(300);
        let panel_lang = label("", "dim");
        let keys = label("Enter: paste    Ctrl+C: copy    Ctrl+Delete: delete    Esc: close", "dim");
        keys.set_hexpand(true);
        let foot = hbox(12);
        foot.add_css_class("foot");
        foot.append(&keys);
        foot.append(&panel_lang);
        let bx = vbox(0);
        bx.add_css_class("box");
        bx.set_overflow(gtk::Overflow::Hidden);
        bx.append(&panel_search);
        bx.append(&sc);
        bx.append(&foot);
        let panel = gtk::Window::builder().application(app).title("Steno quick panel").default_width(600).decorated(false).resizable(false).hide_on_close(true).child(&bx).build();
        bx.set_width_request(600);
        panel.add_css_class("panel");

        // ---- pill ----
        let pill_dot = hbox(0);
        pill_dot.add_css_class("dot");
        pill_dot.set_valign(gtk::Align::Center);
        let wave = gtk::DrawingArea::builder().content_width(48).content_height(22).build();
        let pill_text = gtk::Label::builder().ellipsize(pango::EllipsizeMode::Start).max_width_chars(48).single_line_mode(true).build();
        let pill_lang = label("", "lang");
        let bx = hbox(12);
        bx.add_css_class("box");
        bx.append(&pill_dot);
        bx.append(&wave);
        bx.append(&pill_text);
        bx.append(&pill_lang);
        let pill = gtk::Window::builder().application(app).title("Steno pill").decorated(false).resizable(false).child(&bx).build();
        pill.add_css_class("pill");
        if gtk4_layer_shell::is_supported() {
            for (w, name, mode) in [(&panel, "steno-panel", KeyboardMode::Exclusive), (&pill, "steno-pill", KeyboardMode::None)] {
                w.init_layer_shell();
                w.set_layer(Layer::Overlay);
                w.set_namespace(Some(name));
                w.set_keyboard_mode(mode);
            }
            pill.set_anchor(Edge::Bottom, true);
            pill.set_margin(Edge::Bottom, 48);
        }

        // ---- state ----
        let lang = fs::read_to_string(config("lang")).ok().filter(|l| l == "ta").unwrap_or("en".into());
        notes::set_dir(glib::user_data_dir().join("steno/notes"));
        let engine = Engine::new(model_dir(), |ev| glib::MainContext::default().invoke(move || UI.with(|u| if let Some(ui) = u.get() { ui.on_engine(ev) })));
        engine.load(&lang);
        let ui = Rc::new(Ui {
            _hold: app.hold(), css, dark: Cell::new(false), dark_btn, engine, notes: RefCell::new(notes::load()), cur: Cell::new(None), filling: Cell::new(false), lang: RefCell::new(lang),
            rec: Cell::new(None), ending: Cell::new(false), day: RefCell::new(today()), player: RefCell::new(None),
            levels: RefCell::new(VecDeque::from([0.0; 8])), pill_gen: Cell::new(0),
            win, title, views, view_btn, lang_btn, record, status, search, list, text, tools, play, sheet, prev, next,
            panel, panel_search, panel_list, panel_lang, pill, pill_text, pill_lang, pill_dot, wave,
        });
        ui.connect(&copy, &del);
        ui.show_lang();
        ui.set_dark(fs::read_to_string(config("theme")).map_or_else(|_| system_dark(), |t| t == "dark"));
        ui.set_view(fs::read_to_string(config("view")).is_ok_and(|v| v == "pad"));
        ui.refresh();
        ui.select(ui.notes.borrow().first().map(|n| n.ms));
        ui
    }

    fn connect(self: &Rc<Ui>, copy: &gtk::Button, del: &gtk::Button) {
        macro_rules! on { ($w:expr, $sig:ident, |$u:ident| $b:expr) => {{ let $u = Rc::downgrade(self); $w.$sig(move |_| if let Some($u) = $u.upgrade() { $b; }) }} }
        for b in &self.record { on!(b, connect_clicked, |u| u.record_clicked()); }
        on!(self.view_btn[1], connect_toggled, |u| if !u.filling.get() { u.set_view(u.view_btn[1].is_active()) });
        on!(self.lang_btn[1], connect_toggled, |u| if !u.filling.get() { u.switch_lang(false) });
        on!(self.dark_btn, connect_clicked, |u| u.switch_dark());
        on!(self.search, connect_search_changed, |u| u.fill_list());
        on!(copy, connect_clicked, |u| u.copy_note());
        on!(del, connect_clicked, |u| if let Some(ms) = u.cur.get() { u.delete(ms) });
        on!(self.play, connect_clicked, |u| u.toggle_play());
        on!(self.prev, connect_clicked, |u| u.turn(-1));
        on!(self.next, connect_clicked, |u| u.turn(1));
        on!(self.text.buffer(), connect_changed, |u| u.edited());
        on!(self.panel_search, connect_search_changed, |u| u.fill_panel());
        on!(self.panel_search, connect_activate, |u| u.panel_paste());
        on!(self.panel_search, connect_stop_search, |u| u.panel.set_visible(false));
        let u = Rc::downgrade(self);
        self.list.connect_row_selected(move |_, row| if let (Some(u), Some(r)) = (u.upgrade(), row) { if !u.filling.get() { u.select(r.widget_name().parse().ok()) } });
        let u = Rc::downgrade(self);
        self.panel_list.connect_row_activated(move |_, _| if let Some(u) = u.upgrade() { u.panel_paste() });
        let u = Rc::downgrade(self);
        self.wave.set_draw_func(move |_, c, _, h| if let Some(u) = u.upgrade() {
            c.set_source_rgb(0.56, 0.83, 0.71);
            for (i, l) in u.levels.borrow().iter().enumerate() {
                let bar = 4.0 + (h as f64 - 4.0) * (*l as f64).sqrt().min(1.0);
                c.rectangle(i as f64 * 6.0, (h as f64 - bar) / 2.0, 3.0, bar);
            }
            let _ = c.fill();
        });

        // shortcuts
        type Act = fn(&Rc<Ui>);
        let win: [(&str, Act); 14] = [
            ("<Ctrl>d", |u| u.switch_dark()),
            ("<Ctrl>1", |u| u.set_view(false)), ("<Ctrl>2", |u| u.set_view(true)), ("<Ctrl>3", |u| u.toggle_panel()),
            ("<Ctrl>r", |u| u.record_clicked()), ("<Ctrl>l", |u| u.switch_lang(false)),
            ("<Ctrl>f", |u| { u.set_view(false); u.search.grab_focus(); }), ("<Ctrl>p", |u| u.toggle_play()),
            ("<Ctrl><Shift>c", |u| u.copy_note()), ("<Ctrl>Delete", |u| if let Some(ms) = u.cur.get() { u.delete(ms) }),
            ("<Alt>Left", |u| u.turn(-1)), ("<Alt>Right", |u| u.turn(1)),
            ("<Ctrl>w", |u| u.win.close()), ("<Ctrl>q", |u| u.win.close()),
        ];
        let panel: [(&str, Act); 6] = [
            ("Down", |u| u.panel_move(1)), ("Up", |u| u.panel_move(-1)), ("Tab", |u| u.switch_lang(false)), ("Escape", |u| u.panel.set_visible(false)),
            ("<Ctrl>c", |u| if let Some(n) = u.panel_note() { u.panel.set_visible(false); if let Err(e) = paste::copy(&n.text) { u.say(&e) } }),
            ("<Ctrl>Delete", |u| if let Some(n) = u.panel_note() { u.delete(n.ms); u.fill_panel() }),
        ];
        for (w, keys) in [(self.win.upcast_ref::<gtk::Window>(), &win[..]), (&self.panel, &panel[..])] {
            let c = gtk::ShortcutController::new();
            c.set_propagation_phase(gtk::PropagationPhase::Capture);
            for &(k, f) in keys {
                let u = Rc::downgrade(self);
                c.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(k), Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(u) = u.upgrade() { f(&u) }
                    glib::Propagation::Stop
                }))));
            }
            w.add_controller(c);
        }
    }

    // ---- dictation ----
    fn record_clicked(self: &Rc<Ui>) {
        if self.rec.get().is_some() { self.stop() } else { self.start(false) }
    }
    fn start(&self, paste: bool) {
        if self.rec.get().is_some() { return }
        self.rec.set(Some(paste));
        self.ending.set(false);
        self.stop_play();
        let words = fs::read_to_string(config("words.txt")).unwrap_or_default();
        self.engine.start(&self.lang.borrow(), words.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect());
        self.levels.replace(VecDeque::from([0.0; 8]));
        self.pill("Listening", true);
        for b in &self.record { b.set_label("Stop"); b.add_css_class("on") }
    }
    fn stop(&self) {
        if self.rec.get().is_none() || self.ending.replace(true) { return }
        self.engine.stop();
        for b in &self.record { b.set_sensitive(false) }
    }
    fn on_engine(self: &Rc<Ui>, ev: Event) {
        match ev {
            Event::Live { text, level } => {
                let mut l = self.levels.borrow_mut();
                l.pop_front();
                l.push_back(level);
                drop(l);
                self.wave.queue_draw();
                if !text.is_empty() { self.pill_text.set_text(&text.replace('\n', " ")) }
            }
            Event::Done { text, audio } => {
                let paste = self.recorded();
                let n = match notes::from_recording(glib::real_time() / 1000, &self.lang.borrow(), text.clone(), &audio) {
                    Ok(n) => n,
                    Err(why) => return self.say(why),
                };
                let saved = n.save_audio(&audio).and_then(|_| n.save());
                let ms = n.ms;
                self.notes.borrow_mut().insert(0, n);
                self.day.replace(today());
                self.refresh();
                self.select(Some(ms));
                if text.is_empty() { self.say("No words recognized. The recording is saved."); return }
                // Steno's own window is focused: the note is already there.
                if paste && !self.win.is_active() {
                    match paste::copy(&text) {
                        Err(e) => return self.say(&e),
                        Ok(()) if !paste::press() => return self.say("Copied. Press Ctrl+V to paste."),
                        Ok(()) => {}
                    }
                }
                match saved {
                    Err(e) => self.say(&format!("Could not save the note: {e}")),
                    Ok(()) => self.pill.set_visible(false),
                }
            }
            Event::Error(e) => { self.recorded(); self.say(&e) }
        }
    }
    fn recorded(&self) -> bool {
        for b in &self.record { b.set_label("Record"); b.remove_css_class("on"); b.set_sensitive(true) }
        self.ending.set(false);
        self.rec.take().unwrap_or(false)
    }
    fn pill(&self, text: &str, live: bool) {
        self.pill_gen.set(self.pill_gen.get() + 1);
        self.pill_text.set_text(text);
        self.pill_lang.set_text(if *self.lang.borrow() == "ta" { "தமிழ்" } else { "EN" });
        self.pill_dot.set_visible(live);
        self.wave.set_visible(live);
        // As a normal window the pill would take the focus away from the app that gets the text.
        if gtk4_layer_shell::is_supported() { self.pill.set_visible(true) }
    }
    /// A short message in the pill and in the window.
    fn say(self: &Rc<Ui>, text: &str) {
        self.pill(text, false);
        self.status.set_text(text);
        self.status.set_visible(true);
        let (u, g) = (self.clone(), self.pill_gen.get());
        glib::timeout_add_local_once(Duration::from_secs(3), move || if u.pill_gen.get() == g { u.pill.set_visible(false); u.status.set_visible(false) });
    }

    // ---- language, view ----
    fn switch_lang(self: &Rc<Ui>, tell: bool) {
        if self.rec.get().is_some() { return self.show_lang() }
        let l = if *self.lang.borrow() == "en" { "ta" } else { "en" };
        self.lang.replace(l.into());
        self.engine.load(l);
        self.remember("lang", l);
        self.show_lang();
        if tell { self.say(if l == "ta" { "Tamil + English" } else { "English" }) }
    }
    fn switch_dark(&self) {
        self.set_dark(!self.dark.get());
        self.remember("theme", if self.dark.get() { "dark" } else { "light" });
    }
    fn set_dark(&self, dark: bool) {
        self.dark.set(dark);
        let colors = if dark { include_str!("dark.css") } else { include_str!("light.css") };
        self.css.load_from_string(&format!("{colors}{}", include_str!("style.css")));
        if let Some(s) = gtk::Settings::default() { s.set_gtk_application_prefer_dark_theme(dark) }
        self.dark_btn.set_label(if dark { "Light" } else { "Dark" });
    }
    fn show_lang(&self) {
        let ta = *self.lang.borrow() == "ta";
        self.filling.set(true);
        self.lang_btn[ta as usize].set_active(true);
        self.filling.set(false);
        self.panel_lang.set_text(if ta { "தமிழ் (Tab: English)" } else { "English (Tab: தமிழ்)" });
    }
    fn set_view(&self, pad: bool) {
        self.filling.set(true);
        self.view_btn[pad as usize].set_active(true);
        self.filling.set(false);
        self.views.set_visible_child_name(if pad { "pad" } else { "notebook" });
        if pad { self.win.add_css_class("pad") } else { self.win.remove_css_class("pad") }
        self.record[0].set_visible(!pad);
        self.remember("view", if pad { "pad" } else { "notebook" });
        self.show_title();
    }
    fn show_title(&self) {
        let pad = self.view_btn[1].is_active();
        let day = glib::DateTime::from_iso8601(&format!("{}T12:00:00", self.day.borrow()), Some(&glib::TimeZone::local()));
        self.title.set_text(&if pad { day.unwrap().format("%A, %-d %B").unwrap() } else { "Steno".into() });
    }
    fn remember(&self, name: &str, value: &str) {
        let p = config(name);
        if let Err(e) = fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&p, value)) { eprintln!("{}: {e}", p.display()) }
    }
    fn open(&self) {
        if self.rec.get().is_none() { self.day.replace(today()); self.fill_pad() }
        self.win.present();
    }

    // ---- notes ----
    fn refresh(self: &Rc<Ui>) { self.fill_list(); self.fill_pad() }
    fn matching(&self, q: &str) -> Vec<Note> { notes::search(&self.notes.borrow(), q) }
    fn fill_list(&self) {
        self.filling.set(true);
        self.list.remove_all();
        for n in self.matching(&self.search.text()) {
            let bx = vbox(0);
            let t = label(&one_line(&n.text), "");
            t.set_ellipsize(pango::EllipsizeMode::End);
            bx.append(&t);
            bx.append(&label(&n.time().format(if n.day() == today() { "%H:%M" } else { "%-d %b, %H:%M" }).unwrap(), "dim"));
            let row = gtk::ListBoxRow::builder().child(&bx).name(n.ms.to_string()).build();
            self.list.append(&row);
            if self.cur.get() == Some(n.ms) { self.list.select_row(Some(&row)) }
        }
        let none = if self.search.text().is_empty() { "No notes yet" } else { "No matching notes" };
        self.list.set_placeholder(Some(&label(none, "dim")));
        self.filling.set(false);
    }
    fn select(&self, ms: Option<i64>) {
        self.stop_play();
        self.cur.set(ms);
        let n = ms.and_then(|ms| self.notes.borrow().iter().find(|n| n.ms == ms).cloned());
        self.filling.set(true);
        self.text.buffer().set_text(n.as_ref().map_or("", |n| &n.text));
        self.text.set_editable(n.is_some());
        self.text.set_cursor_visible(n.is_some());
        self.tools.set_visible(n.is_some());
        let name = ms.map(|m| m.to_string()).unwrap_or_default();
        let mut i = 0;
        while let Some(r) = self.list.row_at_index(i) {
            if r.widget_name() == name.as_str() { self.list.select_row(Some(&r)) }
            i += 1;
        }
        self.filling.set(false);
        self.show_play();
    }
    fn edited(self: &Rc<Ui>) {
        if self.filling.get() { return }
        let b = self.text.buffer();
        let text = b.text(&b.start_iter(), &b.end_iter(), true).to_string();
        let Some(ms) = self.cur.get() else { return };
        let mut all = self.notes.borrow_mut();
        let Some(n) = all.iter_mut().find(|n| n.ms == ms) else { return };
        n.text = text;
        let saved = n.save();
        drop(all);
        if let Err(e) = saved { self.say(&format!("Could not save the note: {e}")) }
        self.refresh();
    }
    fn copy_note(self: &Rc<Ui>) {
        let n = self.cur.get().and_then(|ms| self.notes.borrow().iter().find(|n| n.ms == ms).cloned());
        if let Some(n) = n { self.say(&paste::copy(&n.text).err().unwrap_or("Copied".into())) }
    }
    fn delete(self: &Rc<Ui>, ms: i64) {
        let Some(n) = self.notes.borrow().iter().find(|n| n.ms == ms).cloned() else { return };
        if let Err(e) = n.trash() { return self.say(&format!("Could not delete: {e}")) }
        self.notes.borrow_mut().retain(|n| n.ms != ms);
        if self.cur.get() == Some(ms) { self.select(self.notes.borrow().first().map(|n| n.ms)) }
        self.refresh();
        self.say("Moved to the trash");
    }
    fn toggle_play(self: &Rc<Ui>) {
        if self.stop_play() { return }
        let Some(n) = self.cur.get().and_then(|ms| self.notes.borrow().iter().find(|n| n.ms == ms).cloned()) else { return };
        match std::process::Command::new("paplay").arg(n.wav()).spawn() {
            Err(e) => return self.say(&format!("Cannot run paplay (pulseaudio-utils): {e}")),
            Ok(c) => { self.player.replace(Some(c)); }
        }
        self.play.set_label("Stop playing");
        let u = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(200), move || {
            let Some(u) = u.upgrade() else { return glib::ControlFlow::Break };
            let over = u.player.borrow_mut().as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None)));
            if over { u.player.take(); u.show_play(); return glib::ControlFlow::Break }
            glib::ControlFlow::Continue
        });
    }
    fn stop_play(&self) -> bool {
        let Some(mut c) = self.player.take() else { return false };
        let _ = c.kill();
        let _ = c.wait();
        self.show_play();
        true
    }
    fn show_play(&self) {
        let s = self.cur.get().and_then(|ms| self.notes.borrow().iter().find(|n| n.ms == ms).map(Note::seconds)).unwrap_or(0);
        self.play.set_label(&format!("▶ Play {}:{:02}", s / 60, s % 60));
    }

    // ---- steno pad ----
    fn days(&self) -> Vec<String> {  // oldest first, today always there
        let mut d: Vec<String> = self.notes.borrow().iter().map(Note::day).chain([today()]).collect();
        d.sort();
        d.dedup();
        d
    }
    fn turn(self: &Rc<Ui>, by: isize) {
        let days = self.days();
        let i = days.iter().position(|d| *d == *self.day.borrow()).unwrap_or(days.len() - 1) as isize + by;
        if let Some(d) = usize::try_from(i).ok().and_then(|i| days.get(i)) { self.day.replace(d.clone()); self.fill_pad() }
    }
    fn fill_pad(&self) {
        while let Some(c) = self.sheet.first_child() { self.sheet.remove(&c) }
        let day = self.day.borrow().clone();
        let line = |grow: bool| { let l = hbox(0); l.add_css_class("margin"); l.set_vexpand(grow); l };
        for n in self.notes.borrow().iter().rev().filter(|n| n.day() == day) {
            let row = hbox(0);
            let time = label(&n.time().format("%H:%M").unwrap(), "time");
            time.set_valign(gtk::Align::Start);
            time.set_margin_start(24);
            time.set_width_request(104);
            let t = label(if n.text.is_empty() { "(no text)" } else { &n.text }, "");
            let ruled = pango::AttrList::new();
            ruled.insert(pango::AttrInt::new_line_height_absolute(32 * pango::SCALE));
            time.set_attributes(Some(&ruled));
            t.set_attributes(Some(&ruled));
            t.set_wrap(true);
            t.set_wrap_mode(pango::WrapMode::WordChar);
            t.set_hexpand(true);
            t.set_margin_start(18);
            t.set_margin_end(28);
            let bx = hbox(0);
            bx.add_css_class("entry");
            bx.append(&t);
            row.append(&time);
            row.append(&line(false));
            row.append(&bx);
            row.set_tooltip_text(Some("Click to edit"));
            let click = gtk::GestureClick::new();
            let ms = n.ms;
            click.connect_released(move |_, _, _, _| UI.with(|u| if let Some(u) = u.get() { u.search.set_text(""); u.set_view(false); u.select(Some(ms)); }));
            row.add_controller(click);
            // A rule under every line of text: lines that mix Tamil and English are a little taller than others.
            let rules = gtk::DrawingArea::new();
            rules.add_css_class("rules");
            rules.set_draw_func(move |a, c, w, h| {
                let k = a.color();
                c.set_source_rgb(k.red() as f64, k.green() as f64, k.blue() as f64);
                let mut lines = t.layout().iter();
                loop {
                    let (_, end) = lines.line_yrange();
                    c.rectangle(0.0, (end / pango::SCALE) as f64 - 1.0, w as f64, 1.0);
                    if !lines.next_line() { break }
                }
                c.rectangle(0.0, h as f64 - 1.0, w as f64, 1.0);
                let _ = c.fill();
            });
            rules.set_can_target(false);
            let over = gtk::Overlay::builder().child(&row).build();
            over.add_overlay(&rules);
            self.sheet.append(&over);
        }
        let rest = hbox(0);
        let l = line(true);
        l.set_margin_start(128);
        rest.append(&l);
        rest.set_vexpand(true);
        rest.add_css_class("blank");
        self.sheet.append(&rest);
        if let Some(sc) = self.sheet.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() {
            glib::idle_add_local_once(move || sc.vadjustment().set_value(f64::MAX)); // the newest entry is at the end
        }
        let days = self.days();
        self.prev.set_sensitive(days.first() != Some(&day));
        self.next.set_sensitive(days.last() != Some(&day));
        self.show_title();
    }

    // ---- quick panel ----
    fn toggle_panel(&self) {
        if self.panel.is_visible() { return self.panel.set_visible(false) }
        self.panel_search.set_text("");
        self.fill_panel();
        self.panel.present();
        self.panel_search.grab_focus();
    }
    fn fill_panel(&self) {
        self.panel_list.remove_all();
        for n in self.matching(&self.panel_search.text()).into_iter().take(50) {
            let bx = hbox(14);
            let t = label(&one_line(&n.text), "");
            t.set_ellipsize(pango::EllipsizeMode::End);
            t.set_hexpand(true);
            bx.append(&t);
            bx.append(&label(&n.time().format(if n.day() == today() { "%H:%M" } else { "%-d %b" }).unwrap(), "dim"));
            self.panel_list.append(&gtk::ListBoxRow::builder().child(&bx).name(n.ms.to_string()).focusable(false).build());
        }
        let none = label(if self.panel_search.text().is_empty() { "No notes yet" } else { "No matching notes" }, "dim");
        none.set_margin_start(20);
        none.set_margin_top(14);
        self.panel_list.set_placeholder(Some(&none));
        self.panel_list.select_row(self.panel_list.row_at_index(0).as_ref());
    }
    fn panel_move(&self, by: i32) {
        let i = self.panel_list.selected_row().map_or(0, |r| r.index() + by);
        if let Some(r) = self.panel_list.row_at_index(i) {
            self.panel_list.select_row(Some(&r));
            if let (Some(b), Some(sc)) = (r.compute_bounds(&self.panel_list), self.panel_list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>()) {
                sc.vadjustment().clamp_page(b.y() as f64, (b.y() + b.height()) as f64);
            }
        }
    }
    fn panel_note(&self) -> Option<Note> {
        let ms: i64 = self.panel_list.selected_row()?.widget_name().parse().ok()?;
        self.notes.borrow().iter().find(|n| n.ms == ms).cloned()
    }
    fn panel_paste(self: &Rc<Ui>) {
        let Some(n) = self.panel_note() else { return };
        self.panel.set_visible(false);
        if let Err(e) = paste::copy(&n.text) { return self.say(&e) }
        let u = self.clone();
        // the focus first has to go back to the app under the panel
        glib::timeout_add_local_once(Duration::from_millis(200), move || if !paste::press() { u.say("Copied. Press Ctrl+V to paste.") });
    }
}
