// src/main.rs — Papirus
//
// Arhitektura:
//   * UI nit (Slint) drži samo prikaz: raspored strana, skrol, keš slika.
//   * Radnik (worker) nit poseduje PDFium i otvoreni dokument. Sve što je sporo
//     (otvaranje, renderovanje, pretraga, linkovi, selekcija teksta) ide tamo.
//   * Radnik vraća rezultate preko slint::invoke_from_event_loop.
slint::include_modules!();

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use pdfium_render::prelude::*;
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

mod annotations;
mod app;
mod document;
mod editor;
mod layout;
mod navigation;
mod preferences;
mod presentation;
mod printing;
mod renderer;
mod search;
mod selection;
mod session;
mod tabs;
mod thumbnails;
use document::worker;
use layout::*;
use navigation::open_uri;
use renderer::render_page;
use search::hit_rects;
use selection::*;
use session::*;
/// 100% zum = 96 dpi (kao SumatraPDF), PDF koordinate su u tačkama (1/72")
const PT_TO_PX: f32 = 96.0 / 72.0;
const GAP: f32 = 8.0; // razmak između strana
const MARGIN: f32 = 8.0; // margina oko strana
const SCROLLBAR: f32 = 18.0; // rezerva za skrolbar pri "fit" režimima
const MAX_TEX: f32 = 3200.0; // najveća širina renderovane slike (štedi memoriju)
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 4.0;
const MAX_RECENT: usize = 30;

// ───────────────────────────── zajedničko stanje ─────────────────────────────

/// Atomi koje dele UI i radnik (za odbacivanje zastarelih zahteva).
#[derive(Default)]
struct Shared {
    slide: AtomicU64,
    gen: AtomicU64, // generacija zuma/dokumenta; stari zahtevi za render se preskaču
    search: AtomicU64, // id trenutne pretrage
    doc: AtomicU64, // serijski broj dokumenta (linkovi i selekcija iz starog dokumenta se odbacuju)
    sel: AtomicU64, // id trenutne selekcije
    lo: AtomicUsize, // opseg strana koje još vredi renderovati
    hi: AtomicUsize,
    thumb_lo: AtomicUsize,
    thumb_end: AtomicUsize,
}

/// Tačka selekcije: mesto na strani (PDF tačke, y raste na gore) ili početak/kraj dokumenta.
#[derive(Clone, Copy, Debug)]
enum SelPt {
    Point { page: usize, x: f32, y: f32 },
    DocStart,
    DocEnd,
}

/// Šta se desi kad klikneš na link.
#[derive(Clone, Debug, PartialEq)]
enum LinkTarget {
    Page { page: usize, y: Option<f32> },
    Uri(String),
}

#[derive(Clone, Debug)]
struct LinkInfo {
    rect: [f32; 4], // [left, bottom, right, top] u PDF tačkama
    target: LinkTarget,
}

enum Cmd {
    Slide {
        page: usize,
        width: u32,
        rot: u8,
        id: u64,
        inverted: bool,
    },
    Open(PathBuf, Option<String>, u64, Option<Arc<[u8]>>),
    Edit(annotations::Edit, u64),
    ListNotes(u64),
    Thumbnail {
        page: usize,
        doc: u64,
    },
    Render {
        page: usize,
        px_w: u32,
        gen: u64,
        rot: u8,
        inverted: bool,
    },
    Search {
        query: String,
        id: u64,
    },
    Links {
        page: usize,
        doc: u64,
    },
    Select {
        a: SelPt,
        b: SelPt,
        id: u64,
        doc: u64,
    },
    SelectWord {
        page: usize,
        x: f32,
        y: f32,
        id: u64,
        doc: u64,
    },
}

struct TocEntry {
    title: String,
    page: usize,
    depth: usize,
}

/// Jedan pogodak pretrage: strana + pravougaonici [left, bottom, right, top] u PDF tačkama.
struct Hit {
    page: usize,
    rects: Vec<[f32; 4]>,
}

// ───────────────────────────────── UI strana ─────────────────────────────────

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// Izvrši `f` na UI niti (poziva se iz radnika).
fn post(f: impl FnOnce(&Rc<App>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let app = APP.with(|a| a.borrow().clone());
        if let Some(app) = app {
            f(&app);
        }
    });
}

struct View {
    spread: Spread,
    xs: Vec<f32>, // x leve ivice svake strane u sadržaju (logički px)
    content_w: f32,
    raw: Vec<(f32, f32)>,   // izvorne dimenzije strana u tačkama (bez rotacije)
    rot: u8,                // rotacija prikaza u koracima od 90° udesno
    sizes: Vec<(f32, f32)>, // dimenzije strana kakve se vide (posle rotacije)
    tops: Vec<f32>,         // y gornje ivice svake strane (logički px)
    widths: Vec<f32>,
    heights: Vec<f32>,
    content_h: f32,
    fit: Fit,
    z: f32, // 1.0 = 100%
    view_w: f32,
    view_h: f32,
    retained: std::ops::Range<usize>,
    have: Vec<u32>, // širina (px) već renderovane slike, 0 = nema
    req: Vec<u32>,  // širina (px) zatražene slike, 0 = nema zahteva
    current: usize,
    // pretraga
    query: String,
    search_done: bool,
    hits: Vec<Hit>,
    hits_by_page: HashMap<usize, Vec<usize>>,
    hit_cur: usize,
    // linkovi
    links: Vec<Option<Vec<LinkInfo>>>, // None = još nije učitano
    links_req: Vec<bool>,
    press_link: Option<LinkTarget>,
    hover_link: bool,
    // selekcija
    sel_a: Option<SelPt>,
    sel_b: Option<SelPt>,
    dragging: bool,
    sel_rects: HashMap<usize, Vec<[f32; 4]>>,
    sel_text: String,
    // istorija skokova (Alt+←/→)
    back: Vec<(usize, f32)>,
    fwd: Vec<(usize, f32)>,
}

impl View {
    fn new() -> Self {
        Self {
            spread: Spread::Off,
            xs: vec![],
            content_w: 0.0,
            raw: vec![],
            rot: 0,
            sizes: vec![],
            tops: vec![],
            widths: vec![],
            heights: vec![],
            content_h: 0.0,
            fit: Fit::Width,
            z: 1.0,
            view_w: 800.0,
            view_h: 600.0,
            retained: 0..0,
            have: vec![],
            req: vec![],
            current: 0,
            query: String::new(),
            search_done: false,
            hits: vec![],
            hits_by_page: HashMap::new(),
            hit_cur: 0,
            links: vec![],
            links_req: vec![],
            press_link: None,
            hover_link: false,
            sel_a: None,
            sel_b: None,
            dragging: false,
            sel_rects: HashMap::new(),
            sel_text: String::new(),
            back: vec![],
            fwd: vec![],
        }
    }

    fn reset_document(&mut self) {
        let (w, h, sp) = (self.view_w, self.view_h, self.spread);
        *self = Self::new();
        self.view_w = w;
        self.view_h = h;
        self.spread = sp;
    }

    fn scale(&self) -> f32 {
        self.z * PT_TO_PX
    }

    fn recompute_sizes(&mut self) {
        let odd = self.rot % 2 == 1;
        self.sizes = self
            .raw
            .iter()
            .map(|&(w, h)| if odd { (h, w) } else { (w, h) })
            .collect();
    }
}

struct App {
    editor: editor::Editor,
    slide: std::cell::Cell<Option<presentation::Slide>>,
    results: Rc<VecModel<SearchRow>>,
    prefs: RefCell<preferences::Preferences>,
    watch: RefCell<preferences::Watch>,
    reload: std::cell::Cell<Option<(u8, bool, bool)>>,
    ui: slint::Weak<AppWindow>,
    tx: Sender<Cmd>,
    shared: Arc<Shared>,
    model: Rc<VecModel<PageItem>>,
    toc_model: Rc<VecModel<TocItem>>,
    recent_model: Rc<VecModel<RecentItem>>,
    tab_model: Rc<VecModel<TabItem>>,
    thumbs: Rc<VecModel<Image>>,
    thumb_range: RefCell<std::ops::Range<usize>>,
    closed: RefCell<Vec<PathBuf>>,
    tabs: RefCell<Vec<PathBuf>>,
    active: std::cell::Cell<usize>,
    pending_pw: RefCell<Option<PathBuf>>,
    recent_paths: RefCell<Vec<PathBuf>>,
    saved: RefCell<Vec<Saved>>,
    cur_path: RefCell<Option<PathBuf>>,
    restore: RefCell<Option<Saved>>,
    v: RefCell<View>,
}

// ─────────────────────────────────── main ───────────────────────────────────

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = AppWindow::new()?;

    let shared = Arc::new(Shared::default());
    let (tx, rx) = channel();
    let model = Rc::new(VecModel::<PageItem>::default());
    let toc_model = Rc::new(VecModel::<TocItem>::default());
    let recent_model = Rc::new(VecModel::<RecentItem>::default());
    let tab_model = Rc::new(VecModel::<TabItem>::default());
    ui.set_tabs(ModelRc::from(tab_model.clone()));
    ui.set_pages(ModelRc::from(model.clone()));
    ui.set_toc(ModelRc::from(toc_model.clone()));
    ui.set_recent(ModelRc::from(recent_model.clone()));

    let thumbs = Rc::new(VecModel::<Image>::default());
    ui.set_thumbnails(ModelRc::from(thumbs.clone()));
    let results = Rc::new(VecModel::<SearchRow>::default());
    ui.set_results(ModelRc::from(results.clone()));
    let app = Rc::new(App {
        editor: editor::Editor::default(),
        slide: std::cell::Cell::new(None),
        results,
        prefs: RefCell::new(preferences::Preferences::load()),
        watch: RefCell::default(),
        reload: std::cell::Cell::new(None),
        thumbs,
        thumb_range: RefCell::new(0..0),
        closed: RefCell::new(vec![]),
        ui: ui.as_weak(),
        tx,
        shared: shared.clone(),
        model,
        toc_model,
        recent_model,
        tab_model,
        tabs: RefCell::new(vec![]),
        active: std::cell::Cell::new(0),
        pending_pw: RefCell::new(None),
        recent_paths: RefCell::new(vec![]),
        saved: RefCell::new(load_saved()),
        cur_path: RefCell::new(None),
        restore: RefCell::new(None),
        v: RefCell::new(View::new()),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    app.init_preferences(&ui);
    app.refresh_recent();

    {
        let shared = shared.clone();
        std::thread::spawn(move || worker(rx, shared));
    }

    ui.on_thumbnail_window(|offset, height| post(move |app| app.thumbnails(offset, height)));
    use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
    ui.window().on_winit_window_event(|_, event| {
        if let winit::event::WindowEvent::DroppedFile(path) = event {
            let path = path.clone();
            post(move |app| app.drop_pdf(path));
        }
        EventResult::Propagate
    });
    ui.on_note_action({
        let app = app.clone();
        move |action, page, index, text| {
            app.note_action(action.as_str(), page, index, text.to_string())
        }
    });
    ui.on_command({
        let app = app.clone();
        move |c| app.command(c.as_str())
    });
    ui.on_goto_page({
        let app = app.clone();
        move |s| {
            if let Ok(n) = s.trim().parse::<usize>() {
                app.goto_page(n.saturating_sub(1));
            }
        }
    });
    ui.on_search_submit({
        let app = app.clone();
        move |q| app.search_submit(q.to_string())
    });
    ui.on_toc_clicked({
        let app = app.clone();
        move |p| app.jump_to(p.max(0) as usize, None)
    });
    ui.on_view_resized({
        let app = app.clone();
        move |w, h| app.on_resized(w, h)
    });
    ui.on_scrolled({
        let app = app.clone();
        move || app.refresh()
    });
    ui.on_recent_clicked({
        let app = app.clone();
        move |i| app.open_recent(i.max(0) as usize)
    });
    ui.on_print_submit({
        let app = app.clone();
        move |p, r, c, d, f| app.print_submit(p.to_string(), r.to_string(), c, d, f)
    });
    ui.on_print_cancel({
        let app = app.clone();
        move || {
            if let Some(ui) = app.ui.upgrade() {
                ui.set_print_open(false);
            }
        }
    });
    ui.on_tab_moved({
        let app = app.clone();
        move |from, to| app.move_tab(from as usize, to as usize)
    });
    ui.on_result_clicked({
        let app = app.clone();
        move |index| app.select_hit(index as usize)
    });
    ui.on_tab_clicked({
        let app = app.clone();
        move |i| app.switch_to(i.max(0) as usize)
    });
    ui.on_tab_closed({
        let app = app.clone();
        move |i| app.close_tab(i.max(0) as usize)
    });
    ui.on_password_submitted({
        let app = app.clone();
        move |pw| app.submit_password(pw.to_string())
    });
    ui.on_zoom_wheel({
        let app = app.clone();
        move |d| app.zoom_step((d * 0.0035).exp())
    });
    ui.on_view_double_click({
        let app = app.clone();
        move |x, y, w| app.on_double_click(x, y, w)
    });
    ui.on_view_pointer({
        let app = app.clone();
        move |k, x, y, w| app.on_pointer(k, x, y, w)
    });

    // Sačuvaj poziciju pri zatvaranju i povremeno (ako se računar ugasi naglo).
    ui.window().on_close_requested({
        let app = app.clone();
        move || {
            if !app.editor.confirm_exit() {
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            app.remember_current();
            app.save_preferences();
            slint::CloseRequestResponse::HideWindow
        }
    });
    let save_timer = slint::Timer::default();
    save_timer.start(slint::TimerMode::Repeated, Duration::from_secs(10), {
        let app = app.clone();
        move || app.remember_current()
    });

    let poll = slint::Timer::default();
    poll.start(slint::TimerMode::Repeated, Duration::from_secs(1), {
        let app = app.clone();
        move || app.check_file()
    });
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        app.restore_tabs();
    } else {
        for arg in args {
            app.open_tab(PathBuf::from(arg));
        }
    }

    ui.run()?;
    app.remember_current();
    Ok(())
}

#[cfg(test)]
mod ui_tests;
