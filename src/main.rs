#![windows_subsystem = "windows"]
mod ai;
mod capture;
mod drive;
mod github;
mod glass;
mod hw;
mod install;
mod source;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui,
};
use source::{Item, Settings, Source};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex}, thread};

// Fixed window size (the glass window has no frame to drag-resize).
const W: f32 = 980.0;
const H: f32 = 680.0;
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
/// Sidebar tab in the folders/files list that shows the repository connections.
const PROJECTS_TAB: &str = "projects/files";

// Shortest time the loading screen stays visible, in seconds
const SPLASH_SECONDS: f64 = 1.6;
// Extra darkening over the glass so text stays readable on bright desktops (0-255)
const TINT: u8 = 92;

// Palette: Apple's system colours on glass. Surfaces are translucent white / black,
// labels follow the three-level hierarchy (primary / secondary / tertiary).
const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(64, 156, 255);
const INK: Color32 = Color32::from_rgb(245, 245, 247);
const SOFT: Color32 = Color32::from_rgb(212, 214, 226);
const MUTED: Color32 = Color32::from_rgb(148, 154, 174);
const GOOD: Color32 = Color32::from_rgb(48, 209, 88);
const WARN: Color32 = Color32::from_rgb(255, 214, 10);
const BAD: Color32 = Color32::from_rgb(255, 69, 58);
const DANGER: Color32 = Color32::from_rgb(255, 69, 58);
// Grouped-background fills, as in Settings: 10% white for cards, 16% for controls.
const CARD_FILL: u8 = 12;
const FIELD_FILL: u8 = 16;

fn w(a: u8) -> Color32 { Color32::from_white_alpha(a) }
fn k(a: u8) -> Color32 { Color32::from_black_alpha(a) }
fn alpha(a: f32) -> Color32 { w((255.0 * a.clamp(0.0, 1.0)) as u8) }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// Blends two colours in sRGB space, for iOS-style tracks and knobs.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let (a, b, t) = (a.to_array(), b.to_array(), t.clamp(0.0, 1.0));
    let c = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(c(0), c(1), c(2), c(3))
}
fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect { Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)) }
fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    rect(lerp(a.min.x, b.min.x, t), lerp(a.min.y, b.min.y, t), lerp(a.max.x, b.max.x, t), lerp(a.max.y, b.max.y, t))
}
fn ease_out(x: f32) -> f32 { 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3) }
fn ease_out_back(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.70158 * t * t * t + 1.70158 * t * t
}
fn font(size: f32, bold: bool) -> FontId {
    FontId::new(size, if bold { FontFamily::Name("head".into()) } else { FontFamily::Proportional })
}
fn head(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("head".into()))
}
fn text_at(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, size: f32, bold: bool, color: Color32) {
    ui.painter().text(pos, anchor, text, font(size, bold), color);
}

// ---------------------------------------------------------------- state shared with worker threads

#[derive(Default)]
struct State {
    items: Vec<Item>,
    folders: Vec<String>,
    /// Every file and folder of the connected repository (for the Projects / Files browser).
    tree: Vec<source::TreeEntry>,
    /// Current folder path in the Projects / Files browser ("" = repository root).
    browse: String,
    message: String,
    failed: bool,
    /// Why the latest connection attempt failed while a library was already loaded. The loaded
    /// installers stay on screen; this is only shown as an error banner.
    connect_error: String,
    /// Settings of a connection that just succeeded, picked up by the UI thread to switch the
    /// active library (see `App::finish_load`).
    applied: Option<Settings>,
    /// A file download in the Projects / Files browser: last status line and whether it failed.
    dl_note: String,
    dl_failed: bool,
    /// Real app icons extracted from the installers: item id -> (width, height, RGBA pixels).
    icons: HashMap<String, (usize, usize, Vec<u8>)>,
    /// Items whose installer had no usable icon (they keep the letter tile).
    icon_failed: HashSet<String>,
    icon_busy: bool,
    busy: bool,
    loading: bool,
    loaded: bool,
    total: usize,
    done: usize,
    finished: bool,
    cancelled: bool,
    hw: Option<hw::Hardware>,
    cancel_install: Arc<Mutex<bool>>,
    /// Whether the current (or last) install runs the Projects / Files installers instead of
    /// the library list.
    install_in_files: bool,
    /// Items installed by "Install everything" from Projects / Files, with live statuses.
    browser_install_items: Vec<Item>,
}

/// Projects / Files has its own connection and browsing state, separate from the installers
/// library: connecting a repository there never hides or replaces the installers list.
#[derive(Default)]
struct FileBrowser {
    /// Settings of the last successful connection (used for downloads).
    applied: Option<Settings>,
    /// A connection that just succeeded; picked up by the UI thread to save it.
    connected: Option<Settings>,
    /// Every file and folder of the connected repository.
    tree: Vec<source::TreeEntry>,
    /// Installers found in the connected repository (for "Install everything").
    items: Vec<Item>,
    /// Current folder path ("" = repository root).
    browse: String,
    loading: bool,
    loaded: bool,
    failed: bool,
    message: String,
    /// Why the latest connection attempt failed; the last good tree stays browsable.
    connect_error: String,
    /// A file download: last status line and whether it failed.
    dl_note: String,
    dl_failed: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Page { Library, Settings }

struct App {
    settings: Settings, // what the Settings page is editing
    active: Settings,   // what the library was loaded from
    /// Projects / Files connection and browsing state (independent from `active`).
    files: Arc<Mutex<FileBrowser>>,
    goal: String,
    state: Arc<Mutex<State>>,
    confirm: bool,
    tab: String,
    page: Page,
    search: String,
    splash_from: Option<f64>,
    /// Whether the running load shows the full splash screen (only when nothing is loaded yet).
    splash_load: bool,

    // layout zoom so the fixed 980 x 680 design fits smaller or scaled screens
    fitted: bool,
    fullscreen: bool,

    // look and animation
    logo: egui::TextureHandle,
    /// Real installer icons, ready as GPU textures (item id -> texture).
    icons: HashMap<String, egui::TextureHandle>,
    glass: glass::Glass,
    window: Option<isize>,           // native handle, for turning liquid glass on later
    liquid_on: bool,                 // liquid glass currently applied (from Settings)
    capture: Option<capture::Capture>,
    seen: [i32; 4],
    // sidebar lens (spring)
    lens_y: f32,
    lens_v: f32,
    lens_ready: bool,
    // source switch lens (spring)
    seg_x: f32,
    seg_v: f32,
    seg_ready: bool,
    // page change (fade + staggered rows)
    page_key: String,
    switch_at: f64,
    // install card
    card_open: bool,
    /// Two-step confirmation for "Install everything" in Projects / Files.
    confirm_all: bool,
    morph: f32,
    morph_v: f32,
    shown: f32,
    rate: f32,
    last_mb: f32,
    step_prev: String,
    step_cur: String,
    step_at: f64,
}

/// A flat, quiet dark backdrop for the glass (no gradients or glow blobs).
fn backdrop() -> (i32, i32, Vec<u8>) {
    // 2x2 is enough for a solid colour: the texture is stretched over the window.
    let px = vec![22u8, 22, 24, 255].repeat(4);
    (2, 2, px)
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let img = image::load_from_memory(bytes).expect("image").to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let smooth = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    ctx.load_texture(name, color, smooth)
}

// ---------------------------------------------------------------- worker threads

impl App {
    /// Connects to the repository picked in Settings / Projects and loads its installers.
    /// When a library is already loaded it stays on screen untouched during the attempt and is
    /// only replaced once the new repository answers; a failed attempt just shows the error.
    fn load(&mut self, ctx: &egui::Context) {
        let settings = self.settings.clone();
        let (state, ctx) = (self.state.clone(), ctx.clone());
        self.confirm = false;
        let had_library = self.state.lock().unwrap().loaded;
        // A different repository that turns out to have no installers (or no files at all) must
        // not replace the installers that are already loaded.
        let switching = had_library && (settings.source != self.active.source
            || settings.slot() != self.active.slot()
            || !settings.repo().eq_ignore_ascii_case(&self.active.repo()));
        let attempt_name = repo_name(&settings);
        let active_name = repo_name(&self.active);
        if had_library {
            // Keep the current tab and list while the new repository is fetched; no splash.
            self.splash_load = false;
        } else {
            self.active = settings.clone();
            self.tab.clear();
            self.page = Page::Library;
            self.splash_from = None;
            self.splash_load = true;
        }
        {
            let mut s = state.lock().unwrap();
            s.busy = true;
            s.loading = true;
            s.connect_error.clear();
            if !had_library { s.loaded = false; s.message.clear(); s.failed = false; }
        }
        thread::spawn(move || {
            let result = settings.list();
            let mut s = state.lock().unwrap();
            s.loading = false;
            s.busy = false;
            match result {
                Ok(mut listing) => {
                    if switching && listing.items.is_empty() {
                        // Nothing to install in the other repository: keep the current installers
                        // (and the saved settings) and explain what was wrong with the new one.
                        s.connect_error = if listing.tree.is_empty() && listing.folders.is_empty() {
                            format!("{attempt_name} is an empty repository: it has no files or folders yet. Still showing your installers from {active_name}.")
                        } else {
                            format!("{attempt_name} has no .exe, .msi, .msix or .zip installers. Still showing your installers from {active_name}.")
                        };
                    } else {
                        let saved = settings.save();
                        // Drivers first, then by folder name, then by file name
                        listing.items.sort_by_key(|i| (!i.category.eq_ignore_ascii_case("drivers"), i.category.to_lowercase(), i.name.to_lowercase()));
                        let empty = listing.items.is_empty();
                        let no_files = listing.tree.is_empty() && listing.folders.is_empty();
                        s.loaded = true;
                        s.folders = listing.folders;
                        s.tree = listing.tree;
                        s.browse.clear();
                        s.dl_note.clear();
                        s.dl_failed = false;
                        s.failed = empty;
                        s.message = match (empty, saved) {
                            (true, _) if no_files => "Connected, but this repository is empty: it has no files or folders yet (no commits). Add files or folders on GitHub, then reload.".into(),
                            (true, _) => "Connected, but no .exe, .msi, .msix or .zip installers were found.".into(),
                            (false, Err(e)) => format!("Loaded, but settings were not saved: {e}"),
                            (false, Ok(())) => String::new(),
                        };
                        s.items = listing.items;
                        s.connect_error.clear();
                        s.applied = Some(settings);
                    }
                }
                Err(e) if had_library => {
                    // Keep the installers that are already loaded; just report the failure.
                    s.connect_error = format!("Could not connect: {e}");
                }
                Err(e) => {
                    s.failed = true;
                    s.items.clear();
                    s.folders.clear();
                    s.tree.clear();
                    s.browse.clear();
                    s.message = format!("Could not connect: {e}");
                }
            }
            ctx.request_repaint();
        });
    }

    /// Picks up the result of a connection attempt started by `load`. On success the library
    /// switches to the repository that answered and lands on Everything. On failure, if a
    /// library was already loaded, the repository switch is put back so the loaded installers,
    /// the sidebar card and Settings keep describing the working repository.
    fn finish_load(&mut self) {
        let applied = self.state.lock().unwrap().applied.take();
        if let Some(applied) = applied {
            self.active = applied;
            // Projects / Files keeps its own connection even if it changed while loading.
            self.active.files_source = self.settings.files_source;
            self.active.files_repo = self.settings.files_repo.clone();
            self.state.lock().unwrap().icon_failed.clear();
            self.tab.clear();
            self.page = Page::Library;
            self.confirm = false;
            return;
        }
        let failed_attempt = !self.state.lock().unwrap().connect_error.is_empty();
        if failed_attempt && (self.settings.repo_slot != self.active.repo_slot || self.settings.source != self.active.source) {
            self.settings.repo_slot = self.active.repo_slot;
            self.settings.source = self.active.source;
        }
    }

    /// Connects Projects / Files to its own source (your repository or Google Drive) and loads
    /// its files and folders. The installers library is never touched: a failed or empty
    /// connection keeps the last good tree, and the installers stay on screen.
    fn load_files(&mut self, ctx: &egui::Context) {
        let settings = self.settings.files_settings();
        let (files, ctx) = (self.files.clone(), ctx.clone());
        {
            let mut f = files.lock().unwrap();
            f.loading = true;
            f.connect_error.clear();
        }
        ctx.request_repaint();
        thread::spawn(move || {
            let result = settings.list();
            let mut f = files.lock().unwrap();
            f.loading = false;
            match result {
                Ok(listing) => {
                    let empty = listing.tree.is_empty() && listing.folders.is_empty();
                    f.loaded = true;
                    f.failed = listing.items.is_empty();
                    f.tree = listing.tree;
                    f.items = listing.items;
                    f.browse.clear();
                    f.dl_note.clear();
                    f.dl_failed = false;
                    f.message = if empty {
                        "Connected, but this repository is empty: it has no files or folders yet (no commits). Add files or folders on GitHub, then connect again.".into()
                    } else if f.items.is_empty() {
                        "Connected, but no .exe, .msi, .msix or .zip installers were found. You can still browse and download its files.".into()
                    } else { String::new() };
                    f.connect_error.clear();
                    f.connected = Some(settings);
                }
                Err(e) => { f.connect_error = format!("Could not connect: {e}"); }
            }
            drop(f);
            ctx.request_repaint();
        });
    }

    /// Saves the Projects / Files connection that just succeeded. Only its own fields are
    /// stored, so the installers source and repository stay exactly as they were.
    fn finish_files(&mut self) {
        let connected = self.files.lock().unwrap().connected.take();
        if let Some(c) = connected {
            if c.source == Source::Drive {
                self.settings.files_source = Source::Drive;
            } else {
                self.settings.files_source = Source::GitHub;
                self.settings.files_repo = c.repo.clone();
            }
            // Keep the library snapshot in sync so opening Settings keeps these fields.
            self.active.files_source = self.settings.files_source;
            self.active.files_repo = self.settings.files_repo.clone();
            let _ = self.settings.save();
        }
    }

    /// Switches the GitHub repository tab from the sidebar toggle. Connects right away when the
    /// chosen repository is known; otherwise clears the list and lands on the installers page,
    /// which then asks to connect a repository ("Another") or shows the built-in one ("Same").
    fn select_slot(&mut self, ctx: &egui::Context, slot: source::RepoSlot) {
        self.settings.repo_slot = slot;
        self.settings.source = match slot {
            source::RepoSlot::Same => Source::Default,
            source::RepoSlot::Another => Source::GitHub,
        };
        if self.settings.ready() {
            // The switch is saved by load() once the chosen repository answers; a failed
            // attempt leaves the loaded library and the saved configuration as they were.
            self.load(ctx);
        } else {
            let _ = self.settings.save();
            self.active = self.settings.clone();
            self.tab.clear();
            self.page = Page::Library;
            self.confirm = false;
            let mut s = self.state.lock().unwrap();
            s.items.clear();
            s.folders.clear();
            s.tree.clear();
            s.browse.clear();
            s.loaded = false;
            s.message.clear();
            s.failed = false;
            s.connect_error.clear();
            s.finished = false;
            s.busy = false;
            s.loading = false;
            drop(s);
            ctx.request_repaint();
        }
    }

    /// Installs every selected item. With `zip_bundle` (the "Install everything" action) every
    /// downloaded installer is also packed into one ZIP saved in Downloads. Installs started
    /// from Projects / Files work on the browser's own items and settings; the library list
    /// and its selection are never touched.
    fn install(&self, ctx: &egui::Context, zip_bundle: bool) {
        let state = self.state.clone();
        let from_files = state.lock().unwrap().install_in_files;
        let settings = if from_files {
            self.files.lock().unwrap().applied.clone().unwrap_or_else(|| self.settings.files_settings())
        } else {
            self.active.clone()
        };
        let ctx = ctx.clone();
        {
            let mut s = state.lock().unwrap();
            s.busy = true;
            s.finished = false;
            s.cancelled = false;
            s.total = 0;
            s.done = 0;
        }
        thread::spawn(move || {
            let queue: Vec<(usize, Item)> = {
                let s = state.lock().unwrap();
                let list: &[Item] = if from_files { &s.browser_install_items } else { &s.items };
                list.iter().cloned().enumerate().filter(|(_, i)| i.on).collect()
            };
            {
                let mut s = state.lock().unwrap();
                s.total = queue.len();
                s.done = 0;
                s.failed = false;
                for (n, _) in &queue {
                    if from_files { s.browser_install_items[*n].status.clear(); } else { s.items[*n].status.clear(); }
                }
                *s.cancel_install.lock().unwrap() = false;
                s.message = if settings.restore_point { "Creating a restore point".into() } else { "Starting".into() };
            }
            ctx.request_repaint();
            let note = match install::restore_point(settings.restore_point) {
                Ok(()) => String::new(),
                Err(e) => format!("No restore point created ({e})"),
            };
            state.lock().unwrap().message = if note.is_empty() { "Installing...".into() } else { format!("Installing... {note}") };
            ctx.request_repaint();

            // "Install everything" packs all downloaded installers into one ZIP in Downloads.
            let mut bundle = if zip_bundle {
                match source::create_bundle(&settings) {
                    Ok(b) => Some(b),
                    Err(e) => { state.lock().unwrap().message = format!("Could not create the ZIP in Downloads ({e}); installing without it."); None }
                }
            } else { None };
            let mut zip_failed: Option<String> = None;

            for (n, item) in queue {
                // Check for cancellation
                if *state.lock().unwrap().cancel_install.lock().unwrap() {
                    let mut s = state.lock().unwrap();
                    s.message = "Installation cancelled by user.".into();
                    s.failed = true;
                    break;
                }
                let set = |text: String| {
                    let mut s = state.lock().unwrap();
                    if from_files { s.browser_install_items[n].status = text; } else { s.items[n].status = text; }
                    drop(s);
                    ctx.request_repaint();
                };
                let result = source::download(&settings, &item, |p| set(format!("Downloading {p}%")))
                    .and_then(|path| {
                        if let Some((archive, _)) = bundle.as_mut() {
                            if let Err(e) = source::add_to_bundle(archive, &path, &item.name) {
                                zip_failed = Some(e.to_string());
                            }
                        }
                        set("Installing".into());
                        install::run(&path)
                    });
                set(result.unwrap_or_else(|e| format!("Failed: {e}")));
                state.lock().unwrap().done += 1;
                ctx.request_repaint();
            }
            let mut zipped: Option<String> = None;
            if let Some((archive, path)) = bundle.take() {
                match archive.finish() {
                    Ok(_) => zipped = Some(path.display().to_string()),
                    Err(e) => zip_failed = Some(e.to_string()),
                }
            }
            let mut s = state.lock().unwrap();
            let cancelled = *s.cancel_install.lock().unwrap();
            s.cancelled = cancelled;
            s.finished = true;
            s.busy = false;
            if !cancelled {
                s.message = match (&zipped, &zip_failed) {
                    (Some(p), _) => format!("All done. All installers packed into {p}"),
                    (None, Some(e)) => format!("All done, but the ZIP could not be finished: {e}"),
                    (None, None) if note.is_empty() => "All done.".into(),
                    (None, None) => format!("All done. {note}"),
                };
            }
            ctx.request_repaint();
        });
    }

    /// "Install everything" in Projects / Files: selects every installer of the Projects / Files
    /// repository, bundles them into one ZIP in Downloads while downloading, and installs them
    /// all. The installers library list is left untouched.
    fn install_everything(&self, ctx: &egui::Context) {
        let mut items = self.files.lock().unwrap().items.clone();
        if items.is_empty() { return; }
        for item in items.iter_mut() { item.on = true; item.status.clear(); }
        {
            let mut s = self.state.lock().unwrap();
            s.install_in_files = true;
            s.browser_install_items = items;
        }
        self.install(ctx, true);
    }

    /// Turns fetched installer icons into GPU textures and starts one background worker that
    /// extracts the real app icons of the listed installers (from their PE resources, fetched
    /// with byte ranges). Installers without a usable icon keep their letter tile.
    fn sync_icons(&mut self, ctx: &egui::Context, s: &mut State) {
        for (id, (w, h, rgba)) in &s.icons {
            if self.icons.contains_key(id) || *w == 0 || *h == 0 || rgba.len() != w * h * 4 { continue; }
            let img = egui::ColorImage::from_rgba_unmultiplied([*w, *h], rgba);
            let tex = ctx.load_texture(format!("app-icon:{id}"), img, egui::TextureOptions::LINEAR);
            self.icons.insert(id.clone(), tex);
        }
        if s.icon_busy || self.active.slot().is_none() { return; }
        let repo = self.active.repo();
        if repo.trim().is_empty() { return; }
        let queue: Vec<(String, String)> = s.items.iter()
            .filter(|i| !i.path.is_empty() && !self.icons.contains_key(&i.id)
                && !s.icons.contains_key(&i.id) && !s.icon_failed.contains(&i.id))
            .map(|i| (i.id.clone(), i.path.clone())).collect();
        if queue.is_empty() { return; }
        s.icon_busy = true;
        let (state, ctx, token) = (self.state.clone(), ctx.clone(), self.active.token.trim().to_string());
        thread::spawn(move || {
            for (id, path) in queue {
                let got = github::icon(&repo, &token, &path).and_then(|bytes| decode_icon(&bytes));
                let mut s = state.lock().unwrap();
                match got {
                    Ok(icon) => { s.icons.insert(id, icon); }
                    Err(_) => { s.icon_failed.insert(id); }
                }
                drop(s);
                ctx.request_repaint();
            }
            state.lock().unwrap().icon_busy = false;
            ctx.request_repaint();
        });
    }

    fn detect(&self, ctx: &egui::Context) {
        let (state, ctx) = (self.state.clone(), ctx.clone());
        thread::spawn(move || {
            let profile = hw::detect();
            state.lock().unwrap().hw = Some(profile);
            ctx.request_repaint();
        });
    }

    fn smart_pick(&self, ctx: &egui::Context) {
        let (provider, llm, goal) = (self.active.ai_provider, self.active.llm.trim().to_string(), self.goal.trim().to_string());
        let (state, ctx) = (self.state.clone(), ctx.clone());
        let (profile, items) = {
            let mut s = state.lock().unwrap();
            let Some(profile) = s.hw.clone() else { return };
            s.busy = true;
            s.failed = false;
            s.message = "Smart Pick is choosing for this PC...".into();
            (profile, s.items.clone())
        };
        thread::spawn(move || {
            let goal = if goal.is_empty() { "general use".to_string() } else { goal };
            let result = ai::pick(provider, &llm, &profile, &goal, &items);
            let mut guard = state.lock().unwrap();
            let s = &mut *guard;
            s.message = match result {
                Ok(pick) => {
                    let chosen: HashSet<&String> = pick.selected_item_ids.iter().collect();
                    for item in s.items.iter_mut() {
                        item.on = chosen.contains(&item.id);
                        item.reason = pick.item_reasons.get(&item.id).cloned().unwrap_or_default();
                    }
                    format!("Smart Pick selected {} of {} items.", chosen.len(), s.items.len())
                }
                Err(e) => { s.failed = true; format!("Smart Pick failed: {e}") }
            };
            s.busy = false;
            ctx.request_repaint();
        });
    }

    fn drag_window(&mut self, ctx: &egui::Context, started: bool, held: bool) {
        if let Some(c) = self.capture.as_mut() {
            c.drag(started, held);
        } else if started {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }

    /// The monitor size in points at its native scale (egui reports it at the current zoom).
    fn monitor_points(&self, ctx: &egui::Context) -> egui::Vec2 {
        let zoom = ctx.zoom_factor().max(0.05);
        ctx.input(|i| i.viewport().monitor_size).map(|m| m * zoom)
            .unwrap_or_else(|| ctx.screen_rect().size() * zoom)
    }

    /// Floating window again: scaled down if the monitor is smaller than the 980x680 design, then centered.
    fn fit_window(&mut self, ctx: &egui::Context) {
        let m = self.monitor_points(ctx);
        let fit = ((m.x - 24.0) / W).min((m.y - 72.0) / H).clamp(0.5, 1.0);
        // Viewport commands are applied with this pass's pixels-per-point while a new zoom only
        // starts on the next pass, so convert the target physical size through the current zoom.
        let old = ctx.zoom_factor().max(0.05);
        ctx.set_zoom_factor(fit);
        let size = vec2(W * fit / old, H * fit / old);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        let visible = m / old; // the monitor in this pass's points
        let at = ((visible - size) * 0.5).max(vec2(0.0, 0.0));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(at.x, at.y)));
    }

    /// Fullscreen fills the monitor and scales the design up; leaving it returns to the fitted window.
    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if self.fullscreen == on { return; }
        self.fullscreen = on;
        self.fitted = true;
        if on {
            // Scale the design up so it fills the monitor (zoom over the native scale).
            let m = self.monitor_points(ctx);
            let zoom = (m.x / W).min(m.y / H);
            ctx.set_zoom_factor(zoom.clamp(0.5, 4.0));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            self.fit_window(ctx);
        }
    }
}

// ---------------------------------------------------------------- install progress

struct Prog {
    frac: f32,
    done_mb: f32,
    total_mb: f32,
    /// (name, still downloading)
    current: Option<(String, bool)>,
    ok: usize,
    failed: usize,
}

fn progress(s: &State) -> Prog {
    let (mut total, mut dl, mut weighted) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut ok, mut failed) = (0, 0);
    let mut current = None;
    let items: &[Item] = if s.install_in_files { &s.browser_install_items } else { &s.items };
    for it in items.iter().filter(|i| i.on) {
        let size = it.size as f64;
        total += size;
        let st = it.status.as_str();
        let name = it.name.rsplit_once('.').map_or(it.name.as_str(), |(n, _)| n).to_string();
        if let Some(p) = st.strip_prefix("Downloading ").and_then(|p| p.trim_end_matches('%').parse::<f64>().ok()) {
            dl += size * p / 100.0;
            weighted += size * p / 100.0 * 0.85;
            current = Some((name, true));
        } else if st == "Installing" {
            dl += size;
            weighted += size * 0.92;
            current = Some((name, false));
        } else if !st.is_empty() {
            dl += size;
            weighted += size;
            if st.starts_with("Failed") { failed += 1 } else { ok += 1 }
        }
    }
    let frac = if total > 0.0 { (weighted / total) as f32 }
        else if s.total > 0 { s.done as f32 / s.total as f32 } else { 0.0 };
    Prog { frac: frac.clamp(0.0, 1.0), done_mb: (dl / 1_048_576.0) as f32, total_mb: (total / 1_048_576.0) as f32, current, ok, failed }
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.to_string() } else { format!("{}…", text.chars().take(max - 1).collect::<String>()) }
}

// ---------------------------------------------------------------- small widgets

/// A glass pill with a label. `tint` turns it into a prominent, filled button (accent / danger);
/// it shrinks a little when pressed. Without a tint it is a translucent secondary button.
fn pill(ui: &mut Ui, g: &glass::Glass, size: egui::Vec2, id: &str, text: &str, fs: f32, bold: bool,
        tint: Option<Color32>, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    pill_in(ui, g, r, &resp, id, text, fs, bold, tint, enabled);
    resp
}

fn pill_in(ui: &Ui, g: &glass::Glass, r: Rect, resp: &egui::Response, id: &str, text: &str, fs: f32, bold: bool,
           tint: Option<Color32>, enabled: bool) {
    let ctx = ui.ctx();
    let press = ctx.animate_bool_with_time(egui::Id::new(id).with("p"), enabled && resp.is_pointer_button_down_on(), 0.08);
    let hover = ctx.animate_bool_with_time(egui::Id::new(id).with("h"), enabled && resp.hovered(), 0.12);
    let rr = Rect::from_center_size(r.center(), r.size() * (1.0 - 0.035 * press));
    let radius = rr.height() / 2.0;
    let mut style = glass::BUTTON;
    style.opacity = if enabled { 1.0 } else { 0.55 };
    g.paint(ui.painter(), rr, radius, 0.0, style);
    match tint {
        Some(t) => {
            // Prominent button: solid system colour, white label, brighter on hover.
            let base = mix(t, Color32::WHITE, hover * 0.10);
            let fill = if enabled { base } else { t.gamma_multiply(0.30) };
            ui.painter().rect_filled(rr.shrink(1.0), radius, fill);
            // soft top highlight, like a glossy capsule
            ui.painter().rect_stroke(rr.shrink(1.0), radius, Stroke::new(1.0_f32, w((26.0 + 22.0 * hover) as u8)));
            let a = if enabled { 1.0 } else { 0.55 };
            text_at(ui, rr.center(), Align2::CENTER_CENTER, text, fs, bold, Color32::WHITE.gamma_multiply(a));
        }
        None => {
            ui.painter().rect_filled(rr.shrink(1.0), radius, w(lerp(20.0, 34.0, hover) as u8));
            let a = if enabled { lerp(0.9, 1.0, hover) } else { 0.4 };
            text_at(ui, rr.center(), Align2::CENTER_CENTER, text, fs, bold, alpha(a));
        }
    }
}

/// Tiny vector glyphs, drawn in the spirit of SF Symbols.
#[derive(Clone, Copy, PartialEq)]
enum Glyph { Grid, Folder, File, Chip, Gear, Search, Sparkle, Check, Minus, Close, Expand, Repo }

fn glyph(p: &egui::Painter, r: Rect, kind: Glyph, color: Color32) {
    use std::f32::consts::TAU;
    let c = r.center();
    let s = r.width().min(r.height()) * 0.5;
    let stroke = Stroke::new(1.6_f32, color);
    let line = |a: Pos2, b: Pos2| p.line_segment([a, b], stroke);
    match kind {
        Glyph::Grid => {
            let g = s * 0.62;
            let d = s * 0.20;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let at = c + vec2(dx, dy) * ((g + d) * 0.5);
                p.rect_stroke(Rect::from_center_size(at, vec2(g, g)), 1.6, stroke);
            }
        }
        Glyph::Folder => {
            let (w, h) = (s * 1.5, s * 1.16);
            let (l, t, rr, b) = (c.x - w / 2.0, c.y - h / 2.0 + 1.0, c.x + w / 2.0, c.y + h / 2.0 + 1.0);
            let tab = l + w * 0.40;
            p.add(Shape::closed_line(vec![
                pos2(l, b), pos2(l, t + 2.2), pos2(l + 2.2, t), pos2(tab, t),
                pos2(tab + 2.6, t + 2.6), pos2(rr, t + 2.6), pos2(rr, b - 2.2), pos2(rr - 2.2, b),
                pos2(l + 2.2, b),
            ], stroke));
        }
        Glyph::Chip => {
            let body = Rect::from_center_size(c, vec2(s * 1.16, s * 1.16));
            p.rect_stroke(body, 2.6, stroke);
            p.rect_stroke(body.shrink(s * 0.36), 1.4, stroke);
            for i in [-1.0, 0.0, 1.0] {
                let y = c.y + i * s * 0.30;
                line(pos2(body.left() - s * 0.24, y), pos2(body.left(), y));
                line(pos2(body.right(), y), pos2(body.right() + s * 0.24, y));
            }
        }
        Glyph::Gear => {
            p.circle_stroke(c, s * 0.44, stroke);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let (sn, cs) = a.sin_cos();
                line(c + vec2(cs, sn) * (s * 0.60), c + vec2(cs, sn) * (s * 0.88));
            }
            p.circle_stroke(c, s * 0.15, stroke);
        }
        Glyph::Search => {
            let at = c + vec2(-s * 0.12, -s * 0.12);
            p.circle_stroke(at, s * 0.52, stroke);
            line(at + vec2(s * 0.40, s * 0.40), at + vec2(s * 0.85, s * 0.85));
        }
        Glyph::Sparkle => {
            let mut pts = Vec::with_capacity(8);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0 - TAU / 4.0;
                let rad = if i % 2 == 0 { s * 0.95 } else { s * 0.26 };
                let (sn, cs) = a.sin_cos();
                pts.push(c + vec2(cs, sn) * rad);
            }
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Glyph::Check => {
            line(c + vec2(-s * 0.62, 0.0), c + vec2(-s * 0.18, s * 0.46));
            line(c + vec2(-s * 0.18, s * 0.46), c + vec2(s * 0.68, -s * 0.44));
        }
        Glyph::Minus => { line(c - vec2(s * 0.6, 0.0), c + vec2(s * 0.6, 0.0)); }
        Glyph::Close => {
            let d = s * 0.46;
            line(c - vec2(d, d), c + vec2(d, d));
            line(c + vec2(d, -d), c + vec2(-d, d));
        }
        Glyph::Expand => {
            // four corner brackets, the fullscreen symbol
            let (a, l) = (s * 0.66, s * 0.40);
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = c + vec2(sx * a, sy * a);
                line(corner, corner - vec2(sx * l, 0.0));
                line(corner, corner - vec2(0.0, sy * l));
            }
        }
        Glyph::File => {
            // a document: rounded page with a folded top-right corner and one text line
            let page = Rect::from_center_size(c, vec2(s * 1.1, s * 1.4));
            let cut = s * 0.36;
            let pts = vec![
                pos2(page.left(), page.top()), pos2(page.right() - cut, page.top()),
                pos2(page.right(), page.top() + cut), pos2(page.right(), page.bottom()),
                pos2(page.left(), page.bottom()),
            ];
            p.add(Shape::closed_line(pts, stroke));
            line(pos2(page.right() - cut, page.top()), pos2(page.right() - cut, page.top() + cut));
            line(pos2(page.right() - cut, page.top() + cut), pos2(page.right(), page.top() + cut));
            line(pos2(page.left() + s * 0.24, c.y + s * 0.16), pos2(page.right() - s * 0.24, c.y + s * 0.16));
        }
        Glyph::Repo => {
            // a repository: a rounded box with a small branch inside
            let body = Rect::from_center_size(c, vec2(s * 1.34, s * 1.34));
            p.rect_stroke(body, 3.0, stroke);
            let x = c.x - s * 0.34;
            let (a, b) = (c.y - s * 0.36, c.y + s * 0.36);
            p.circle_stroke(pos2(x, a), s * 0.13, stroke);
            p.circle_stroke(pos2(x, b), s * 0.13, stroke);
            line(pos2(x, a + s * 0.13), pos2(x, b - s * 0.13));
            let r = pos2(c.x + s * 0.34, a);
            p.circle_stroke(r, s * 0.13, stroke);
            p.add(Shape::line(vec![pos2(x + s * 0.13, a), pos2(r.x - s * 0.13, a), pos2(r.x, a + s * 0.13)], stroke));
        }
    }
}

/// An iOS switch: a rounded track that fills with the accent colour and a white knob that slides.
fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 28.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() { *on = !*on; }
    let t = ui.ctx().animate_bool_with_time(resp.id.with("knob"), *on, 0.16);
    let radius = r.height() / 2.0;
    let track = mix(Color32::from_rgb(66, 66, 72), ACCENT, t);
    let p = ui.painter();
    p.rect_filled(r, radius, track.gamma_multiply(if *on { 1.0 } else { 0.9 }));
    p.rect_stroke(r, radius, Stroke::new(1.0_f32, w(14)));
    let x = lerp(r.left() + radius, r.right() - radius, t);
    let knob = pos2(x, r.center().y);
    p.circle_filled(knob + vec2(0.0, 1.0), radius - 3.0, k(60));
    p.circle_filled(knob, radius - 3.0, Color32::from_rgb(252, 252, 255));
    resp
}

/// A settings row: title and note on the left, an iOS switch on the right.
fn toggle_row(ui: &mut Ui, title: &str, note: &str, value: &mut bool) {
    ui.horizontal(|ui| {
        let room = (ui.available_width() - 66.0).max(120.0);
        ui.allocate_ui_with_layout(vec2(room, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_max_width(room);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(13.5).color(INK));
            ui.add(egui::Label::new(RichText::new(note).size(11.5).color(MUTED)).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { toggle(ui, value); });
    });
}

fn brand(ui: &mut Ui, logo: &egui::TextureHandle, at: Pos2) {
    ui.painter().image(logo.id(), Rect::from_center_size(at + vec2(20.0, 0.0), vec2(40.0, 40.0)),
        rect(0.0, 0.0, 1.0, 1.0), Color32::WHITE);
    text_at(ui, at + vec2(48.0, -8.5), Align2::LEFT_CENTER, "All in One", 17.0, true, INK);
    text_at(ui, at + vec2(48.0, 10.5), Align2::LEFT_CENTER, "PC setup", 11.5, false, MUTED);
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(11.0).color(MUTED).strong());
    ui.add_space(4.0);
}

/// Friendly name of the repository (or source) a settings snapshot points at: "owner/name",
/// the address typed, or "Google Drive".
fn repo_name(s: &Settings) -> String {
    match s.slot() {
        None => "Google Drive".into(),
        Some(_) => {
            let repo = s.repo();
            github::parse(&repo).map(|r| format!("{}/{}", r.owner, r.name)).unwrap_or_else(|| {
                if repo.trim().is_empty() { "this repository".into() } else { repo.trim().to_string() }
            })
        }
    }
}

/// Human-readable file size for the Projects / Files browser.
fn fmt_size(b: u64) -> String {
    if b >= 1 << 30 { format!("{:.2} GB", b as f64 / (1u64 << 30) as f64) }
    else if b >= 1 << 20 { format!("{:.1} MB", b as f64 / (1u64 << 20) as f64) }
    else if b >= 1 << 10 { format!("{:.0} KB", b as f64 / 1024.0) }
    else { format!("{b} B") }
}

/// Saves a downloaded repository file into the user's Downloads folder, with a unique name.
fn save_download(name: &str, bytes: &[u8]) -> source::Res<std::path::PathBuf> {
    use std::path::Path;
    let dir = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Downloads");
    std::fs::create_dir_all(&dir)?;
    let safe = name.replace(['/', '\\'], "_");
    let stem = Path::new(&safe).file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
    let ext = Path::new(&safe).extension().and_then(|s| s.to_str()).map(|e| e.to_string());
    let mut path = dir.join(&safe);
    let mut n = 1;
    while path.exists() {
        let file = match &ext { Some(e) => format!("{stem} ({n}).{e}"), None => format!("{stem} ({n})") };
        path = dir.join(file);
        n += 1;
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Copies a file already downloaded by the source (GitHub API or Drive) to Downloads.
fn save_temp_to_downloads(src: &std::path::Path, name: &str) -> source::Res<std::path::PathBuf> {
    save_download(name, &std::fs::read(src)?)
}

/// One row in the Projects / Files browser. Folders are clickable to open them; files show a
/// Download button. Returns (folder opened, download clicked).
fn tree_row(ui: &mut Ui, name: &str, right: &str, dir: bool, tip: &str) -> (bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0),
                                              if dir { Sense::click() } else { Sense::hover() });
    let resp = if dir { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(tip) };
    let hv = ui.ctx().animate_bool_with_time(resp.id.with("hv"), dir && resp.hovered(), 0.10);
    let p = ui.painter();
    if hv > 0.0 { p.rect_filled(rect, 9.0, w((12.0 * hv) as u8)); }
    let icon = Rect::from_center_size(rect.left_center() + vec2(16.0, 0.0), vec2(16.0, 16.0));
    glyph(p, icon, if dir { Glyph::Folder } else { Glyph::File }, if dir { SOFT } else { MUTED });
    p.text(rect.left_center() + vec2(34.0, 0.0), Align2::LEFT_CENTER, name, font(13.0, false),
           if dir { INK } else { SOFT });
    // Files get a Download pill on the right; folders keep their item count.
    let mut download = false;
    if !dir {
        let btn = Rect::from_center_size(rect.right_center() - vec2(56.0, 0.0), vec2(88.0, 24.0));
        let b = ui.interact(btn, resp.id.with("dl"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let bhv = ui.ctx().animate_bool_with_time(b.id.with("hv"), b.hovered(), 0.10);
        if bhv > 0.0 { p.rect_filled(btn, 8.0, w((24.0 * bhv) as u8)); }
        p.text(btn.center(), Align2::CENTER_CENTER, "Download", font(11.0, true), if b.hovered() { INK } else { SOFT });
        download = b.clicked();
    }
    if !right.is_empty() {
        let x = if dir { rect.right() - 8.0 } else { rect.right() - 108.0 };
        p.text(pos2(x, rect.center().y), Align2::RIGHT_CENTER, right, font(11.5, false), MUTED);
    }
    (dir && resp.clicked(), download)
}

/// One sidebar row, with an SF-style glyph. The glass lens behind the active row is drawn by the caller.
fn nav_row(ui: &mut Ui, text: &str, count: Option<usize>, active: bool, kind: Glyph) -> (bool, Rect) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hv = ui.ctx().animate_bool_with_time(resp.id.with("hv"), resp.hovered() && !active, 0.12);
    let p = ui.painter();
    if hv > 0.0 { p.rect_filled(rect, 11.0, w((12.0 * hv) as u8)); }
    let icon = Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), vec2(18.0, 18.0));
    glyph(p, icon, kind, if active { INK } else { MUTED });
    let color = if active { INK } else { SOFT };
    p.text(rect.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, text, font(14.0, active), color);
    if let Some(c) = count {
        let text = c.to_string();
        let galley = p.layout_no_wrap(text, font(12.0, false), if active { INK } else { MUTED });
        let pill = Rect::from_center_size(rect.right_center() - vec2(10.0 + galley.size().x / 2.0 + 5.0, 0.0),
                                          vec2(galley.size().x + 14.0, 20.0));
        p.rect_filled(pill, 10.0, if active { w(46) } else { w(14) });
        p.galley(pill.center() - galley.size() / 2.0, galley, if active { INK } else { MUTED });
    }
    (resp.clicked(), rect)
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, secret: bool) {
    ui.label(RichText::new(label).size(12.5).color(MUTED));
    ui.add(egui::TextEdit::singleline(value).hint_text(RichText::new(hint).color(MUTED)).password(secret)
        .margin(Margin { left: 12.0, right: 12.0, top: 9.0, bottom: 9.0 }).desired_width(f32::INFINITY));
    ui.add_space(12.0);
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none().fill(w(CARD_FILL)).stroke(Stroke::new(1.0_f32, w(10)))
        .rounding(18.0).inner_margin(20.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

fn chip(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::none().fill(w(12)).stroke(Stroke::new(1.0_f32, w(10))).rounding(20.0)
        .inner_margin(vec2(11.0, 4.0)).show(ui, |ui| {
        ui.label(RichText::new(text).size(12.0).color(color));
    });
}

fn banner(ui: &mut Ui, text: &str, failed: bool, busy: bool) {
    let tint = if failed { BAD } else if busy { ACCENT_LIGHT } else { GOOD };
    egui::Frame::none().fill(tint.gamma_multiply(0.14)).stroke(Stroke::new(1.0_f32, tint.gamma_multiply(0.18)))
        .rounding(12.0).inner_margin(vec2(14.0, 10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if busy { ui.add(egui::Spinner::new().size(14.0).color(tint)); }
            else {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, tint);
            }
            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(INK)).wrap());
        });
    });
    ui.add_space(12.0);
}

fn decode_icon(bytes: &[u8]) -> source::Res<(usize, usize, Vec<u8>)> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico)?.to_rgba8();
    Ok((img.width() as usize, img.height() as usize, img.into_raw()))
}

/// One installer row. `fade` is its opacity while the page animates in. `icon` is the installer's
/// real app icon once extracted (otherwise a letter tile is drawn).
fn row(ui: &mut Ui, item: &mut Item, busy: bool, fade: f32, sep: bool, icon: Option<&egui::TextureHandle>) -> bool {
    let id = ui.id().with(("card", &item.id));
    let bg = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::none().inner_margin(Margin::symmetric(12.0, 9.0)).show(ui, |ui| {
        ui.set_opacity(fade);
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (name, ext) = item.name.rsplit_once('.').unwrap_or((&item.name, ""));
            let driver = ext.eq_ignore_ascii_case("zip") || item.category.eq_ignore_ascii_case("drivers");
            let (icon_rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            let tint = if driver { Color32::from_rgb(90, 200, 250) } else { Color32::from_rgb(94, 92, 230) };
            let p = ui.painter();
            if let Some(tex) = icon {
                // Real app icon, like the app's own tile in Windows.
                p.rect_filled(icon_rect, 9.0, w(14));
                p.image(tex.id(), icon_rect.shrink(2.0), rect(0.0, 0.0, 1.0, 1.0),
                    Color32::WHITE.gamma_multiply(0.98 * fade));
            } else {
                // App-icon tile: a solid system colour with a soft inner rim.
                p.rect_filled(icon_rect, 9.0, tint);
                p.rect_stroke(icon_rect, 9.0, Stroke::new(1.0_f32, w(56)));
                let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                p.text(icon_rect.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, letter, font(16.5, true),
                    Color32::WHITE.gamma_multiply(0.96));
            }

            ui.add_space(8.0);
            ui.allocate_ui(vec2((ui.available_width() - 200.0).max(100.0), 36.0), |ui| ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(RichText::new(name).size(14.5).color(INK)).truncate());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let kind = if driver { "Driver" } else { "App" };
                    ui.label(RichText::new(format!("{kind}  ·  {}  ·  {:.1} MB", ext.to_uppercase(), item.size as f64 / 1_048_576.0))
                        .size(11.5).color(MUTED));
                    if !item.reason.is_empty() {
                        egui::Frame::none().fill(ACCENT.gamma_multiply(0.20)).rounding(6.0)
                            .inner_margin(vec2(6.0, 1.0)).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(&item.reason).size(10.5)
                                    .color(Color32::from_rgb(170, 205, 255))).truncate());
                            });
                    }
                });
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Selection ring: an empty circle that fills with the accent and pops a tick in.
                let (mark, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                let t = ui.ctx().animate_bool_with_time(id.with("chk"), item.on, 0.22);
                let (c, p) = (mark.center(), ui.painter());
                p.circle_stroke(c, 10.0, Stroke::new(1.4_f32, w((70.0 * fade) as u8)));
                if t > 0.0 {
                    p.circle_filled(c, 10.0 * ease_out_back(t), ACCENT.gamma_multiply(fade));
                    glyph(p, Rect::from_center_size(c, vec2(13.0, 13.0)), Glyph::Check,
                        alpha(t * fade).gamma_multiply(0.98));
                }
                ui.add_space(12.0);
                let percent = item.status.strip_prefix("Downloading ")
                    .and_then(|p| p.trim_end_matches('%').parse::<f32>().ok());
                if let Some(pc) = percent {
                    ui.label(RichText::new(format!("{pc:.0}%")).size(11.5).color(SOFT));
                    let (bar, _) = ui.allocate_exact_size(vec2(120.0, 5.0), Sense::hover());
                    ui.painter().rect_filled(bar, 2.5, w(40));
                    let mut f = bar;
                    f.set_width(bar.width() * (pc / 100.0).clamp(0.0, 1.0));
                    ui.painter().rect_filled(f, 2.5, ACCENT_LIGHT);
                } else if !item.status.is_empty() {
                    let color = match item.status.as_str() {
                        "Installed" | "Nothing to update" => GOOD,
                        "Installing" | "Opened" => ACCENT_LIGHT,
                        "Restart needed" => WARN,
                        _ => BAD,
                    };
                    egui::Frame::none().fill(color.gamma_multiply(0.16)).rounding(8.0)
                        .inner_margin(vec2(8.0, 2.0)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&item.status).size(11.5).color(color)).truncate())
                            .on_hover_text(&item.status);
                    });
                }
            });
        });
    }).response;
    let resp = ui.interact(inner.rect, id, Sense::click());
    let hovered = resp.hovered() && !busy;
    let hv = ui.ctx().animate_bool_with_time(id.with("hv"), hovered, 0.12);
    let fill = if item.on { ACCENT.gamma_multiply(0.16 + 0.07 * hv) } else { w((10.0 + 10.0 * hv) as u8) };
    ui.painter().set(bg, Shape::rect_filled(inner.rect, 12.0, fill.gamma_multiply(fade)));
    if sep {
        ui.painter().line_segment([pos2(inner.rect.left() + 56.0, inner.rect.bottom() + 1.0),
                                   pos2(inner.rect.right() - 6.0, inner.rect.bottom() + 1.0)],
            Stroke::new(1.0_f32, w((10.0 * fade) as u8)));
    }
    if !busy && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        item.on = !item.on;
        return true;
    }
    false
}

// ---------------------------------------------------------------- loading screen

fn splash(ui: &mut Ui, logo: &egui::TextureHandle, t: f32, title: &str) {
    let center = ui.max_rect().center() - vec2(0.0, 30.0);
    let p = ui.painter();

    // The logo pops in with a little overshoot, then floats
    let pop = ease_out_back(t / 0.7);
    let size = 104.0 * lerp(0.55, 1.0, pop);
    let bob = (t * 2.2).sin() * 3.0;
    let c = center + vec2(0.0, bob);

    // Soft pulsing glow under it
    let pulse = 0.6 + 0.4 * (t * 2.4).sin();
    for r in (1..=7).rev() {
        p.circle_filled(c + vec2(0.0, 6.0), size / 2.0 + r as f32 * 11.0,
            ACCENT.gamma_multiply(0.010 * (8 - r) as f32 * pulse * ease_out(t / 0.5)));
    }
    p.image(logo.id(), Rect::from_center_size(c, vec2(size, size)), rect(0.0, 0.0, 1.0, 1.0), alpha(ease_out(t / 0.3)));

    // Loading dots
    for i in 0..3 {
        let wave = ((t * 7.0 - i as f32 * 0.8).sin() + 1.0) / 2.0;
        let pos = center + vec2((i as f32 - 1.0) * 18.0, 92.0);
        p.circle_filled(pos, 3.0 + wave * 2.5, w((70.0 + wave * 185.0) as u8));
    }

    let rise = (1.0 - ease_out((t - 0.2) / 0.5)) * 10.0;
    let a = ease_out((t - 0.2) / 0.5);
    p.text(center + vec2(0.0, 132.0 + rise), Align2::CENTER_CENTER, title, font(22.0, true), alpha(a));

    let tips = [
        "Drivers are installed first.",
        "Click a card to select or skip it.",
        "Keep your Wi-Fi driver on the USB stick.",
        "Folders in the repository become categories.",
    ];
    let cycle = t / 3.0;
    let tip = tips[cycle as usize % tips.len()];
    let f = cycle.fract() * 3.0; // seconds into this tip
    let ta = (f / 0.4).min(1.0).min(((3.0 - f) / 0.4).clamp(0.0, 1.0)) * a;
    p.text(center + vec2(0.0, 162.0), Align2::CENTER_CENTER, tip, font(13.0, false), alpha(0.55 * ta));
}

// ---------------------------------------------------------------- pages

impl App {
    /// iOS-style glass switch for the source: the lens lifts when touched, follows the finger,
    /// stretches with speed and springs into place.
    fn source_switch(&mut self, ui: &mut Ui, enabled: bool) {
        let g = self.glass;
        let width = ui.available_width().min(560.0);
        let (area, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
        let seg_w = area.width() / 3.0;
        let slot = |i: usize| area.left() + seg_w * (i as f32 + 0.5);
        let cur = match self.settings.slot() { Some(source::RepoSlot::Same) => 0, Some(source::RepoSlot::Another) => 1, None => 2 };

        g.paint(ui.painter(), area, 22.0, 0.0, glass::TRACK);
        let resp = ui.interact(area, ui.id().with("srcswitch"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let held = enabled && resp.is_pointer_button_down_on();
        let mut target = slot(cur);
        if let Some(p) = resp.interact_pointer_pos().filter(|_| enabled) {
            let i = (((p.x - area.left()) / seg_w).max(0.0) as usize).min(2);
            match i {
                0 => { self.settings.source = Source::Default; self.settings.repo_slot = source::RepoSlot::Same; }
                1 => { self.settings.source = Source::GitHub; self.settings.repo_slot = source::RepoSlot::Another; }
                _ => self.settings.source = Source::Drive,
            }
            target = if held { p.x.clamp(slot(0), slot(2)) } else { slot(i) };
        }
        if !self.seg_ready { self.seg_x = target; self.seg_ready = true; }
        // Underdamped spring, so it overshoots a little and settles.
        let dt = ui.input(|i| i.stable_dt).min(1.0 / 30.0);
        self.seg_v += (1300.0 * (target - self.seg_x) - 58.0 * self.seg_v) * dt;
        self.seg_x += self.seg_v * dt;

        let moving = self.seg_v.abs() > 90.0 || (target - self.seg_x).abs() > 6.0;
        let lift = ui.ctx().animate_bool_with_time(egui::Id::new("seglift"), held || moving, 0.09);
        let stretch = (self.seg_v.abs() * 0.022).min(26.0);
        let size = vec2(seg_w - 8.0 + stretch + lift * 12.0, 36.0 + lift * 8.0 - stretch * 0.2);
        let lens = Rect::from_center_size(pos2(self.seg_x, area.center().y), size);
        let mix = |a: f32, b: f32| a + (b - a) * lift;
        let style = glass::Style {
            blur: mix(4.0, 0.3), gain: mix(0.8, 1.0), lift: mix(0.16, 0.03), shade: mix(0.25, 0.5),
            zoom: mix(0.95, 0.78), bevel: mix(18.0, 30.0), bend: mix(30.0, 70.0), opacity: 1.0,
        };
        g.paint(ui.painter(), lens, size.y / 2.0, lift * 0.3, style);
        ui.painter().rect_filled(lens.shrink(1.0), size.y / 2.0, ACCENT.gamma_multiply(0.22 * (1.0 - lift)));

        for (i, name) in ["Same repo", "Another repo", "Google Drive"].iter().enumerate() {
            let under = (1.0 - (self.seg_x - slot(i)).abs() / 120.0).clamp(0.0, 1.0);
            let a = (0.66 + 0.34 * under) * if enabled { 1.0 } else { 0.5 };
            text_at(ui, pos2(slot(i), area.center().y), Align2::CENTER_CENTER, name, 13.5 + 1.5 * lift * under, under > 0.5, alpha(a));
        }
    }

    /// Repository + token fields and the Connect button for the "Another repo" tab.
    fn repo_fields(&mut self, ui: &mut Ui, busy: bool, load: &mut bool) {
        let g = self.glass;
        field(ui, "Repository", &mut self.settings.repo, "owner/name or https://github.com/owner/name", false);
        field(ui, "Access token (optional)", &mut self.settings.token, "Only needed if the repository is private", true);
        let can = !busy && github::parse(self.settings.repo.trim()).is_some();
        let why = if busy { "Please wait" } else { "Enter a repository as owner/name or its github.com link" };
        ui.horizontal(|ui| {
            let r = pill(ui, &g, vec2(140.0, 38.0), "connectrepo", "Connect", 13.5, true, Some(ACCENT), can);
            if !can { r.on_hover_text(why); } else if r.clicked() {
                self.settings.repo_slot = source::RepoSlot::Another;
                self.settings.source = Source::GitHub;
                *load = true;
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Saved and used every time the app starts").size(11.5).color(MUTED));
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Tip: you can also preset this repository as \"another\" in repos.json next to the app.").size(11.5).color(MUTED));
    }

    /// Projects / Files connection fields: its own source (your repository or Google Drive) and
    /// the Connect button. Independent from the installers source: connecting here never hides
    /// or replaces the installers list, and the built-in default repo is never used.
    fn files_fields(&mut self, ui: &mut Ui, busy: bool, load_files: &mut bool) {
        let g = self.glass;
        let drive = self.settings.files_source == Source::Drive;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let r = pill(ui, &g, vec2(156.0, 32.0), "filessrcgh", "Your repository", 12.5, !drive,
                (!drive).then_some(ACCENT), !busy);
            if r.clicked() { self.settings.files_source = Source::GitHub; }
            let r = pill(ui, &g, vec2(140.0, 32.0), "filessrcdrv", "Google Drive", 12.5, drive,
                drive.then_some(ACCENT), !busy);
            if r.clicked() { self.settings.files_source = Source::Drive; }
        });
        ui.add_space(12.0);
        let drive = self.settings.files_source == Source::Drive;
        let (can, why) = if busy {
            (false, "Please wait")
        } else if drive {
            let ok = !self.settings.link.trim().is_empty() && !self.settings.key.trim().is_empty();
            (ok, "Add the Drive folder link and API key first")
        } else {
            let ok = github::parse(self.settings.files_repo.trim()).is_some();
            (ok, "Enter a repository as owner/name or its github.com link")
        };
        if drive {
            field(ui, "Folder link", &mut self.settings.link, "https://drive.google.com/drive/folders/...", false);
            field(ui, "Google API key", &mut self.settings.key, "", true);
        } else {
            field(ui, "Repository", &mut self.settings.files_repo, "owner/name or https://github.com/owner/name", false);
            field(ui, "Access token (optional)", &mut self.settings.token, "Only needed if the repository is private", true);
        }
        ui.horizontal(|ui| {
            let r = pill(ui, &g, vec2(140.0, 38.0), "connectfiles", "Connect", 13.5, true, Some(ACCENT), can);
            if !can { r.on_hover_text(why); } else if r.clicked() { *load_files = true; }
            ui.add_space(6.0);
            ui.label(RichText::new("Saved and restored every time the app starts").size(11.5).color(MUTED));
        });
    }

    /// The "projects/files" page: browse the folders and files of the Projects / Files
    /// connection, connect or change it, and install everything in it. It has its own source and
    /// repository; connecting here never replaces the installers list, and the built-in default
    /// ("Same") repo is never shown or used here.
    fn projects_page(&mut self, ui: &mut Ui, f: &mut FileBrowser, busy: bool, load_files: &mut bool, install_all: &mut bool) {
        let g = self.glass;
        ui.label(head("Projects / Files", 28.0).color(INK));
        ui.add_space(5.0);
        ui.label(RichText::new("Browse the folders and files of your own repository or Google Drive, connect or change it below, or install everything in it. Your installers list is never changed from here.").size(13.0).color(MUTED));
        if f.connect_error.is_empty() && f.message.is_empty() {
            ui.add_space(10.0);
        } else {
            ui.add_space(8.0);
            if !f.connect_error.is_empty() { banner(ui, &f.connect_error, true, false); }
            if !f.message.is_empty() { banner(ui, &f.message, f.failed, false); }
        }
        egui::ScrollArea::vertical().id_salt("projectspage").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let col = ui.available_width().min(640.0);
            ui.allocate_ui_with_layout(vec2(col, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(col);
                // ---- Files & folders of the Projects / Files connection
                let applied = f.applied.clone().unwrap_or_else(|| self.settings.files_settings());
                let shown = repo_name(&applied);
                let dl_settings = applied.clone();
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(head("Files & folders", 17.0).color(INK));
                        if !shown.is_empty() && f.loaded {
                            ui.label(RichText::new(format!("· {shown}")).size(12.5).color(MUTED));
                        }
                        if !f.items.is_empty() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (label, width) = if self.confirm_all { ("Confirm install everything", 216.0) } else { ("Install everything", 178.0) };
                                let r = pill(ui, &g, vec2(width, 30.0), "installeverything", label, 12.5, true, Some(ACCENT), !busy)
                                    .on_hover_text("Downloads all installers of this repository into one ZIP in Downloads, then installs them all. Your installers list stays as it is. Click again to confirm.");
                                if r.clicked() {
                                    if self.confirm_all { *install_all = true; self.confirm_all = false; } else { self.confirm_all = true; }
                                }
                            });
                        }
                    });
                    ui.add_space(8.0);
                    if f.loading {
                        ui.label(RichText::new("Loading files and folders...").size(12.5).color(MUTED));
                        return;
                    }
                    if f.tree.is_empty() {
                        let note = if !f.loaded {
                            if applied.repo().trim().is_empty() && applied.slot().is_some() {
                                "Enter your repository below and connect to see its files and folders here.".to_string()
                            } else {
                                format!("Connect to {shown} to browse its files and folders here.")
                            }
                        } else {
                            "This repository is empty: it has no files or folders yet. Add files or folders on GitHub, then connect again.".to_string()
                        };
                        ui.label(RichText::new(note).size(12.5).color(MUTED));
                        return;
                    }

                    // Breadcrumb: project / folder / subfolder (click a part to go back)
                    let browse = f.browse.clone();
                    let segs: Vec<&str> = browse.split('/').filter(|x| !x.is_empty()).collect();
                    let root = if segs.is_empty() { shown.clone() } else { format!("{shown} · root") };
                    let mut target: Option<String> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        let w = (root.chars().count() as f32 * 6.6 + 28.0).min(280.0);
                        let b = pill(ui, &g, vec2(w, 28.0), "crumbroot", &root, 12.0, segs.is_empty(), Some(ACCENT), true);
                        if b.clicked() && !segs.is_empty() { target = Some(String::new()); }
                        let mut acc = String::new();
                        for (i, seg) in segs.iter().enumerate() {
                            ui.label(RichText::new("/").size(12.0).color(MUTED));
                            if !acc.is_empty() { acc.push('/'); }
                            acc.push_str(seg);
                            let last = i + 1 == segs.len();
                            let w = (seg.chars().count() as f32 * 6.6 + 28.0).min(240.0);
                            let id = ["crumbseg0", "crumbseg1", "crumbseg2", "crumbseg3", "crumbseg4", "crumbseg5"]
                                .get(i).copied().unwrap_or("crumbseg5");
                            let b = pill(ui, &g, vec2(w, 28.0), id, seg, 12.0, last, Some(ACCENT), !last);
                            if b.clicked() && !last { target = Some(acc.clone()); }
                        }
                    });
                    if let Some(t) = target { f.browse = t; }
                    let browse = f.browse.clone();
                    ui.add_space(6.0);

                    // Children of the current folder: folders first, then files.
                    let prefix = if browse.is_empty() { String::new() } else { format!("{browse}/") };
                    let mut kids: Vec<source::TreeEntry> = f.tree.iter().filter_map(|e| {
                        let rest = e.path.strip_prefix(&prefix)?;
                        (!rest.is_empty() && !rest.contains('/')).then(|| e.clone())
                    }).collect();
                    kids.sort_by(|a, b| {
                        let an = a.path.rsplit('/').next().unwrap_or("").to_lowercase();
                        let bn = b.path.rsplit('/').next().unwrap_or("").to_lowercase();
                        (!a.dir, an).cmp(&(!b.dir, bn))
                    });
                    if kids.is_empty() {
                        ui.label(RichText::new("This folder is empty.").size(12.5).color(MUTED));
                        return;
                    }
                    let mut open: Option<String> = None;
                    let mut download: Option<String> = None;
                    for e in &kids {
                        let name = e.path.rsplit('/').next().unwrap_or(&e.path);
                        if e.dir {
                            let sub = format!("{}/", e.path);
                            let n = f.tree.iter().filter(|c| {
                                c.path.strip_prefix(&sub).map(|r| !r.is_empty() && !r.contains('/')).unwrap_or(false)
                            }).count();
                            let right = format!("{n} item{}", if n == 1 { "" } else { "s" });
                            if tree_row(ui, name, &right, true, "").0 { open = Some(e.path.clone()); }
                        } else {
                            let right = if github::is_installer(name) {
                                format!("{} · installer", fmt_size(e.size))
                            } else {
                                fmt_size(e.size)
                            };
                            if tree_row(ui, name, &right, false, &e.path).1 { download = Some(e.path.clone()); }
                        }
                    }
                    if let Some(p) = open { f.browse = p; }
                    if let Some(path) = download {
                        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                        f.dl_note = format!("Downloading {name}...");
                        f.dl_failed = false;
                        let (files, ctx) = (self.files.clone(), ui.ctx().clone());
                        let settings = dl_settings.clone();
                        // Installers download through the source (GitHub API or Drive); other
                        // repository files come straight from GitHub.
                        let item = f.items.iter().find(|i| {
                            (!i.path.is_empty() && i.path == path)
                                || (i.path.is_empty() && i.name == name
                                    && (browse.is_empty() || i.category.eq_ignore_ascii_case(browse.split('/').next().unwrap_or(""))))
                        }).cloned();
                        thread::spawn(move || {
                            let result = match item {
                                Some(item) => source::download(&settings, &item, |_| {})
                                    .and_then(|tmp| save_temp_to_downloads(&tmp, &name)),
                                None => github::download(&settings.repo(), settings.token.trim(), &path)
                                    .and_then(|bytes| save_download(&name, &bytes)),
                            };
                            let mut f = files.lock().unwrap();
                            match result {
                                Ok(p) => { f.dl_note = format!("Downloaded {name} to {}", p.display()); f.dl_failed = false; }
                                Err(e) => { f.dl_note = format!("Could not download {name}: {e}"); f.dl_failed = true; }
                            }
                            drop(f);
                            ctx.request_repaint();
                        });
                    }
                    if !f.dl_note.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new(&f.dl_note).size(12.0).color(if f.dl_failed { BAD } else { GOOD }));
                    }
                });

                ui.add_space(10.0);
                card(ui, |ui| {
                    ui.label(head("Your repository", 17.0).color(INK));
                    ui.add_space(4.0);
                    let shown_repo = if self.settings.files_repo.trim().is_empty() { self.settings.repo.trim() } else { self.settings.files_repo.trim() };
                    let note = if self.settings.files_source == Source::Drive {
                        "Projects / Files browses your Google Drive folder. It has its own connection and never changes your installers list.".to_string()
                    } else if !shown_repo.is_empty() {
                        let shown = github::parse(shown_repo).map(|r| format!("{}/{}", r.owner, r.name)).unwrap_or_else(|| shown_repo.trim().to_string());
                        format!("Repository: {shown}. Connect to browse it and save it for Projects / Files. The built-in default repo is never used here, and your installers list stays as it is.")
                    } else {
                        "Connect any GitHub repository of your own. It is saved for Projects / Files and restored every time the app starts. The built-in default repo is never used here.".into()
                    };
                    ui.label(RichText::new(note).size(12.5).color(MUTED));
                    ui.add_space(10.0);
                    self.files_fields(ui, busy, load_files);
                });
                ui.add_space(10.0);
            });
        });
    }

    /// "Another repo" with nothing to list: connect a repository, or explain that the connected one
    /// is empty or has no installers. Returns the tab to switch to when the user asks for the other repo.
    fn connect_card(&mut self, ui: &mut Ui, loaded: bool, repo_empty: bool, busy: bool, load: &mut bool) -> Option<source::RepoSlot> {
        let g = self.glass;
        let connected = !self.settings.repo().trim().is_empty();
        let mut switch = None;
        ui.add_space(8.0);
        let col = ui.available_width().min(580.0);
        ui.allocate_ui_with_layout(vec2(col, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(col);
            card(ui, |ui| {
                if connected && loaded {
                    let title = if repo_empty { "This repository is empty" } else { "This repository has no installers" };
                    ui.label(head(title, 17.0).color(INK));
                    ui.add_space(4.0);
                    let repo = github::parse(&self.settings.repo()).map(|r| format!("{}/{}", r.owner, r.name))
                        .unwrap_or_else(|| self.settings.repo().trim().to_string());
                    let note = if repo_empty {
                        format!("{repo} is connected, but it has no files or folders yet (the repository has no commits). Add files or folders on GitHub, then connect again below, or switch to the Same repo.")
                    } else {
                        format!("{repo} is connected, but it has no .exe, .msi, .msix or .zip files yet. Connect a different repository below, or switch to the Same repo.")
                    };
                    ui.label(RichText::new(note).size(12.5).color(MUTED));
                    ui.add_space(10.0);
                    self.repo_fields(ui, busy, load);
                } else if connected {
                    ui.label(head("Load installers from another repo", 17.0).color(INK));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Another repo is ready. Connect to load its installers, or enter a different repository.").size(12.5).color(MUTED));
                    ui.add_space(10.0);
                    self.repo_fields(ui, busy, load);
                } else {
                    ui.label(head("Connect another GitHub repository", 17.0).color(INK));
                    ui.add_space(4.0);
                    ui.label(RichText::new("No repository is connected as Another repo yet. Enter a repository as owner/name or paste its github.com link, then connect.").size(12.5).color(MUTED));
                    ui.add_space(10.0);
                    self.repo_fields(ui, busy, load);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let r = pill(ui, &g, vec2(150.0, 36.0), "usesame", "Switch to Same repo", 13.0, false, None, !busy);
                    if r.clicked() { switch = Some(source::RepoSlot::Same); }
                });
            });
        });
        switch
    }

    /// "Same repo" with nothing to list: explain, reload, or connect another repository.
    fn same_empty_card(&mut self, ui: &mut Ui, loaded: bool, repo_empty: bool, busy: bool, load: &mut bool) -> Option<source::RepoSlot> {
        let g = self.glass;
        let mut switch = None;
        ui.add_space(8.0);
        let col = ui.available_width().min(580.0);
        ui.allocate_ui_with_layout(vec2(col, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(col);
            card(ui, |ui| {
                let title = if !loaded { "Load installers from the Same repo" }
                    else if repo_empty { "This repository is empty" }
                    else { "This repository has no installers" };
                ui.label(head(title, 17.0).color(INK));
                ui.add_space(4.0);
                let repo = github::parse(&self.settings.repo()).map(|r| format!("github.com/{}/{}", r.owner, r.name))
                    .unwrap_or_else(|| "The same repository".into());
                let note = if !loaded {
                    format!("{repo} is the same repository. Load its installers, or connect another repository.")
                } else if repo_empty {
                    format!("{repo} is connected, but it has no files or folders yet (the repository has no commits). Add files or folders on GitHub, then reload. You can also set \"same\" in repos.json next to the app.")
                } else {
                    format!("{repo} is connected, but it has no .exe, .msi, .msix or .zip files yet. Connect another repository, or set \"same\" in repos.json next to the app.")
                };
                ui.label(RichText::new(note).size(12.5).color(MUTED));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if !loaded {
                        // Nothing is loaded yet: loading the Same repo is the main action.
                        if pill(ui, &g, vec2(150.0, 38.0), "loadsame", "Load installers", 13.5, true, Some(ACCENT), !busy).clicked() { *load = true; }
                        ui.add_space(8.0);
                        let r = pill(ui, &g, vec2(180.0, 38.0), "connectother", "Connect another repo", 13.5, false, None, !busy);
                        if r.clicked() { switch = Some(source::RepoSlot::Another); }
                    } else {
                        let r = pill(ui, &g, vec2(170.0, 38.0), "connectother", "Connect another repo", 13.5, true, Some(ACCENT), !busy);
                        if r.clicked() { switch = Some(source::RepoSlot::Another); }
                        ui.add_space(8.0);
                        if pill(ui, &g, vec2(120.0, 38.0), "reloadsame", "Reload", 13.5, false, None, !busy).clicked() { *load = true; }
                    }
                });
            });
        });
        switch
    }

    /// A folder tab that exists in the repository but has no installers: say so, offer another repo.
    fn folder_empty_card(&mut self, ui: &mut Ui, tab: &str) -> Option<source::RepoSlot> {
        let g = self.glass;
        let mut switch = None;
        ui.add_space(8.0);
        let col = ui.available_width().min(580.0);
        ui.allocate_ui_with_layout(vec2(col, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(col);
            card(ui, |ui| {
                ui.label(head("No installers in this folder", 17.0).color(INK));
                ui.add_space(4.0);
                let repo = github::parse(&self.settings.repo()).map(|r| format!("{}/{}", r.owner, r.name))
                    .unwrap_or_else(|| self.settings.repo().trim().to_string());
                ui.label(RichText::new(format!("\"{tab}\" is a folder in {repo}, but it has no .exe, .msi, .msix or .zip files. Connect another repository to see more folders.")).size(12.5).color(MUTED));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let other = match self.settings.slot() {
                        Some(source::RepoSlot::Another) => source::RepoSlot::Same,
                        _ => source::RepoSlot::Another,
                    };
                    let r = pill(ui, &g, vec2(170.0, 38.0), "connectother2", "Connect another repo", 13.5, true, Some(ACCENT), true);
                    if r.clicked() { switch = Some(other); }
                    ui.add_space(8.0);
                    if pill(ui, &g, vec2(140.0, 38.0), "allevery", "Show everything", 13.0, false, None, true).clicked() {
                        self.tab.clear();
                    }
                });
            });
        });
        switch
    }

    /// Google Drive is active but has nothing to list.
    fn drive_empty_card(&mut self, ui: &mut Ui, busy: bool) {
        let g = self.glass;
        ui.add_space(8.0);
        let col = ui.available_width().min(580.0);
        ui.allocate_ui_with_layout(vec2(col, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(col);
            card(ui, |ui| {
                ui.label(head("Connect Google Drive in Settings", 17.0).color(INK));
                ui.add_space(4.0);
                ui.label(RichText::new("Google Drive is the active source. Add the folder link and API key in Settings, or pick a GitHub tab in the sidebar.").size(12.5).color(MUTED));
                ui.add_space(10.0);
                if pill(ui, &g, vec2(140.0, 38.0), "opengs", "Open Settings", 13.5, true, Some(ACCENT), !busy).clicked() {
                    self.page = Page::Settings;
                }
            });
        });
    }

    fn settings_page(&mut self, ui: &mut Ui, s: &State, load: &mut bool, load_files: &mut bool) {
        let busy = s.busy;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let room = ui.available_width();
            let col = (room - 12.0).min(720.0);
            if room > col + 48.0 {
                // Wide window (fullscreen): keep the settings column centered instead of hugging the sidebar.
                let pad = ((room - col - 12.0) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(pad);
                    ui.allocate_ui_with_layout(vec2(col + 12.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        self.settings_body(ui, s, load, load_files, busy);
                    });
                });
            } else {
                self.settings_body(ui, s, load, load_files, busy);
            }
        });
    }

    fn settings_body(&mut self, ui: &mut Ui, s: &State, load: &mut bool, load_files: &mut bool, busy: bool) {
            ui.set_max_width((ui.available_width() - 12.0).min(720.0));
            ui.label(head("Settings", 28.0).color(INK));
            ui.add_space(2.0);
            ui.label(RichText::new("Choose where your installers come from, and where Projects / Files connects.").size(13.0).color(MUTED));
            ui.add_space(18.0);
            if !s.connect_error.is_empty() { banner(ui, &s.connect_error, true, busy); }
            if !s.message.is_empty() { banner(ui, &s.message, s.failed, busy); }

            ui.add_enabled_ui(!busy, |ui| {
                card(ui, |ui| {
                    ui.label(head("Installers source", 16.0).color(INK));
                    ui.label(RichText::new("Where the installers list comes from. Your choice is saved and restored every time the app starts.").size(12.5).color(MUTED));
                    ui.add_space(12.0);
                    self.source_switch(ui, !busy);
                    ui.add_space(16.0);
                    match self.settings.slot() {
                        Some(source::RepoSlot::Same) => {
                            let repo = github::parse(&self.settings.repo())
                                .map(|r| format!("github.com/{}/{}", r.owner, r.name));
                            match repo {
                                Some(r) => {
                                    ui.label(RichText::new("Installers come from the same repository").size(12.5).color(MUTED));
                                    ui.add_space(2.0);
                                    ui.label(RichText::new(r).size(14.5).color(INK).strong());
                                }
                                None => {
                                    ui.label(RichText::new("No same repository is set.").size(13.0).color(WARN));
                                    ui.label(RichText::new("Set \"same\" in repos.json next to the app, or choose Another repo.").size(12.5).color(MUTED));
                                }
                            }
                            ui.add_space(14.0);
                            field(ui, "Access token (optional)", &mut self.settings.token, "Only needed if the repository is private", true);
                            ui.label(RichText::new("Set the address as \"same\" in repos.json next to the app.").size(11.5).color(MUTED));
                        }
                        Some(source::RepoSlot::Another) => {
                            ui.label(RichText::new("Installers come from another GitHub repository that you connect.").size(12.5).color(MUTED));
                            ui.add_space(10.0);
                            field(ui, "Repository", &mut self.settings.repo, "owner/name or https://github.com/owner/name", false);
                            field(ui, "Access token (optional)", &mut self.settings.token, "Only needed for private repositories", true);
                            ui.label(RichText::new("Top-level folders become categories. Assets of the latest release show under Releases.")
                                .size(11.5).color(MUTED));
                            ui.add_space(6.0);
                            ui.label(RichText::new("You can also preset it as \"another\" in repos.json next to the app.")
                                .size(11.5).color(MUTED));
                        }
                        None => {
                            field(ui, "Folder link", &mut self.settings.link, "https://drive.google.com/drive/folders/...", false);
                            field(ui, "Google API key", &mut self.settings.key, "", true);
                        }
                    }
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Projects / Files source", 16.0).color(INK));
                    ui.label(RichText::new("Projects / Files has its own connection, separate from the installers. Choose your own repository or Google Drive for it. Connecting there never hides or replaces your installers, and the built-in default repo is never used.").size(12.5).color(MUTED));
                    ui.add_space(12.0);
                    let files_busy = busy || self.files.lock().unwrap().loading;
                    self.files_fields(ui, files_busy, load_files);
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Smart Pick", 16.0).color(INK));
                    ui.label(RichText::new("Optional. Lets AI pre-select what fits this PC.").size(12.5).color(MUTED));
                    ui.add_space(12.0);

                    ui.label(RichText::new("AI Provider").size(12.5).color(MUTED));
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for provider in ai::AIProvider::all() {
                            if ui.selectable_label(self.settings.ai_provider == provider, provider.name()).clicked() {
                                self.settings.ai_provider = provider;
                            }
                        }
                    });
                    ui.add_space(10.0);

                    field(ui, "API Key", &mut self.settings.llm, "Enter your AI API key", true);
                    ui.label(RichText::new("Smart Pick sends only your hardware profile, your goal and the item names and folders.")
                        .size(11.5).color(MUTED));
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Appearance", 16.0).color(INK));
                    ui.add_space(12.0);
                    toggle_row(ui, "Liquid glass background",
                        "Refract the desktop behind the window for a frosted glass look. Off uses the built-in dark backdrop.",
                        &mut self.settings.liquid_glass);
                    // A visual setting: apply and remember it right away, no reload needed.
                    if self.settings.liquid_glass != self.active.liquid_glass {
                        self.active.liquid_glass = self.settings.liquid_glass;
                        let _ = self.settings.save();
                    }
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Installation Options", 16.0).color(INK));
                    ui.add_space(12.0);

                    toggle_row(ui, "Create restore point before installation",
                        "Windows may limit restore points to once per 24 hours. Requires administrator rights.",
                        &mut self.settings.restore_point);
                    ui.add_space(10.0);
                    ui.add(egui::Label::new(RichText::new("Both connections are saved and restored every time the app starts: the installers list reconnects to the source it last used, and Projects / Files reconnects to its own repository or Google Drive. The built-in default repo is never used in Projects / Files.").size(11.5).color(MUTED)).wrap());
                });
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    let g = self.glass;
                    let ready = self.settings.ready();
                    let text = if s.items.is_empty() { "Connect" } else { "Save and reload" };
                    if pill(ui, &g, vec2(160.0, 42.0), "connect", text, 14.0, true, Some(ACCENT), ready).clicked() { *load = true; }
                    ui.add_space(8.0);
                    if pill(ui, &g, vec2(150.0, 42.0), "back", "Back to library", 14.0, false, None, true).clicked() {
                        self.page = Page::Library;
                    }
                });
                ui.add_space(20.0);
            });
    }

    /// Bottom bar, the install button that grows into the progress card, and the card itself.
    fn overlay(&mut self, ctx: &egui::Context, s: &mut State, count: usize, mb: u64, show_bar: bool, start: &mut bool) {
        let now = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let g = self.glass;
        let busy = s.busy;

        // ---- the morph: a spring between the bar (0) and the installing card (1)
        let target = if self.card_open { 1.0 } else { 0.0 };
        let sdt = dt.min(1.0 / 30.0);
        self.morph_v += (260.0 * (target - self.morph) - 21.0 * self.morph_v) * sdt;
        self.morph += self.morph_v * sdt;
        let m = self.morph.clamp(-0.03, 1.12);
        let c = m.clamp(0.0, 1.0);
        let sa = (1.0 - c * 1.8).clamp(0.0, 1.0); // bar opacity
        let ca = ((c - 0.55) / 0.45).clamp(0.0, 1.0); // card content opacity

        let prog = if self.card_open || c > 0.01 { Some(progress(s)) } else { None };
        let vfrac = if s.finished && !s.cancelled { 1.0 } else { prog.as_ref().map_or(0.0, |p| p.frac) };
        self.shown += (vfrac - self.shown) * (1.0 - (-10.0 * dt).exp());
        if !self.card_open && c < 0.01 { self.shown = 0.0; self.rate = 0.0; self.last_mb = 0.0; }
        if let Some(p) = &prog {
            if busy {
                let inst = ((p.done_mb - self.last_mb).max(0.0)) / dt;
                self.rate += (inst - self.rate) * (1.0 - (-3.0 * dt).exp());
            }
            self.last_mb = p.done_mb;
        }

        // The layout stretches with the window, so the bottom bar hugs the real bottom-right corner
        // and the card sits in the middle of the screen (also when fullscreen).
        let screen = ctx.screen_rect();
        let (sw, sh) = (screen.width(), screen.height());
        let bar = rect(244.0, sh - 86.0, sw - 28.0, sh - 22.0);
        let base = rect(bar.right() - 232.0, bar.top() + 11.0, bar.right() - 14.0, bar.bottom() - 11.0);
        let big = Rect::from_center_size(pos2(sw / 2.0, sh / 2.0 + 14.0), vec2(540.0, 340.0));
        let corner = if self.fullscreen { 0.0 } else { 34.0 };

        egui::Area::new(egui::Id::new("overlay")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
            // Keep the area itself tiny: the Area's own invisible widget covers its whole rect in
            // the foreground layer, so a full-window area (or a hover-sensing widget spanning the
            // window) would catch every click meant for the pages below. Everything here is painted
            // at absolute coordinates and the buttons register their own rects.
            ui.set_min_size(vec2(1.0, 1.0));
            let full = Rect::from_min_size(Pos2::ZERO, vec2(sw, sh));

            // dim the app behind the card and keep clicks from reaching it
            if c > 0.01 {
                ui.painter().rect_filled(full, corner, k((120.0 * c) as u8));
                if m > 0.05 { ui.interact(full, egui::Id::new("swallow"), Sense::click()); }
            }

            // ---- bar
            if show_bar && sa > 0.01 {
                let mut style = glass::TRACK;
                style.opacity = sa;
                g.paint(ui.painter(), bar, 32.0, 0.0, style);
                ui.painter().rect_filled(bar.shrink(1.0), 32.0, k((80.0 * sa) as u8));
                ui.painter().rect_stroke(bar.shrink(1.0), 32.0, Stroke::new(1.0_f32, w((16.0 * sa) as u8)));
                let rise = (1.0 - sa) * 8.0;
                text_at(ui, pos2(bar.left() + 26.0, bar.center().y - 11.0 + rise), Align2::LEFT_CENTER,
                    &format!("{count} selected"), 17.0, true, alpha(sa));
                text_at(ui, pos2(bar.left() + 26.0, bar.center().y + 11.0 + rise), Align2::LEFT_CENTER,
                    &format!("{mb} MB to download"), 12.0, false, alpha(0.55 * sa));
            }

            // ---- main button, which grows into the installing card
            let can_click = show_bar && !self.card_open && m < 0.2;
            let enabled = !busy && count > 0;
            let resp = if can_click {
                Some(ui.interact(base, egui::Id::new("install"), if enabled { Sense::click() } else { Sense::hover() }))
            } else { None };
            let hovered = enabled && resp.as_ref().map_or(false, |r| r.hovered());
            let down = enabled && resp.as_ref().map_or(false, |r| r.is_pointer_button_down_on());
            let press = ctx.animate_bool_with_time(egui::Id::new("installpress"), down, 0.08);
            let hover = ctx.animate_bool_with_time(egui::Id::new("installhover"), hovered, 0.12);
            if show_bar || c > 0.01 {
                let mut card_r = lerp_rect(base, big, m);
                card_r = Rect::from_center_size(card_r.center(), card_r.size() * (1.0 - 0.035 * press));
                let radius = lerp(22.0, 30.0, c).min(card_r.height() / 2.0);
                g.paint(ui.painter(), card_r, radius, 0.0, glass::BUTTON);
                let tint = if self.confirm { DANGER } else { ACCENT };
                // a soft bloom under the prominent button
                if enabled && c < 0.4 {
                    for i in 1..=3 {
                        ui.painter().rect_filled(card_r.expand(i as f32 * 2.5), radius + i as f32 * 2.5,
                            tint.gamma_multiply(0.055 * hover * (1.0 - c)));
                    }
                }
                // solid accent that dissolves into the dark card while it grows
                let fill = mix(tint, Color32::WHITE, hover * 0.10);
                ui.painter().rect_filled(card_r.shrink(1.0), radius, k((160.0 * c) as u8));
                ui.painter().rect_filled(card_r.shrink(1.0), radius,
                    fill.gamma_multiply((1.0 - c).clamp(0.0, 1.0) * if enabled || c > 0.5 { 1.0 } else { 0.3 }));
                ui.painter().rect_stroke(card_r.shrink(1.0), radius, Stroke::new(1.0_f32, w((28.0 - 10.0 * c) as u8)));
                let la = (1.0 - c * 2.2).clamp(0.0, 1.0) * if enabled { 1.0 } else { 0.45 };
                if la > 0.01 {
                    let t = if self.confirm { "Click again to confirm" } else { "Install selected" };
                    text_at(ui, card_r.center(), Align2::CENTER_CENTER, t, 15.0, true, Color32::WHITE.gamma_multiply(la));
                }
            }
            if let Some(r) = resp {
                if enabled && r.clicked() {
                    if self.confirm { *start = true; self.confirm = false; } else { self.confirm = true; }
                }
            }
            // confirm needs a way out
            if show_bar && self.confirm && sa > 0.6 && !busy {
                let r = rect(base.left() - 126.0, base.top(), base.left() - 12.0, base.bottom());
                let resp = ui.interact(r, egui::Id::new("confirmcancel"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                pill_in(ui, &g, r, &resp, "confirmcancel", "Cancel", 14.0, false, None, true);
                if resp.clicked() { self.confirm = false; }
            }

            // ---- card contents
            let Some(p) = prog else { return };
            if ca <= 0.01 { return; }
            let rise = (1.0 - ca) * 10.0;
            let (x0, y0) = (big.left(), big.top() + rise);
            let cx = big.center().x;
            let cancelling = busy && *s.cancel_install.lock().unwrap();

            let verb = if s.finished { "" } else if s.total == 0 { "Preparing" } else { "Installing" };
            if s.finished && !s.cancelled {
                // A green success badge takes the place of the verb line.
                let badge = pos2(cx, y0 + 38.0);
                ui.painter().circle_filled(badge, 19.0, GOOD.gamma_multiply(ca));
                glyph(ui.painter(), Rect::from_center_size(badge, vec2(20.0, 20.0)), Glyph::Check, alpha(ca));
            } else {
                text_at(ui, pos2(cx, y0 + 36.0), Align2::CENTER_CENTER, verb, 12.0, false, alpha(0.5 * ca));
            }

            // big title: the percentage, then the result
            let title = if s.finished { if s.cancelled { "Cancelled".to_string() } else { "Done".to_string() } }
                else { format!("{}%", (self.shown * 100.0).round() as u32) };
            let title_color = if s.cancelled && s.finished { BAD.gamma_multiply(ca) } else { alpha(ca) };
            text_at(ui, pos2(cx, y0 + 92.0), Align2::CENTER_CENTER, &title, 56.0, true, title_color);

            // step line: the old text slides up and fades, the new one rises in
            let label = if s.finished {
                if p.failed == 0 { format!("{} installed", p.ok) } else { format!("{} installed · {} failed", p.ok, p.failed) }
            } else if cancelling {
                "Cancelling…".to_string()
            } else if let Some((name, dl)) = &p.current {
                format!("{} {}", if *dl { "Downloading" } else { "Installing" }, clip(name, 30))
            } else {
                s.message.trim_end_matches('.').to_string()
            };
            if label != self.step_cur {
                self.step_prev = std::mem::replace(&mut self.step_cur, label);
                self.step_at = now;
            }
            let kk = ease_out(((now - self.step_at) / 0.35) as f32);
            let ly = y0 + 152.0;
            text_at(ui, pos2(cx, ly + (1.0 - kk) * 10.0), Align2::CENTER_CENTER, &self.step_cur, 15.0, true, alpha(kk * ca));
            if kk < 1.0 && !self.step_prev.is_empty() {
                text_at(ui, pos2(cx, ly - kk * 10.0), Align2::CENTER_CENTER, &self.step_prev, 15.0, true, alpha((1.0 - kk) * ca));
            }

            // progress bar with a soft sweep
            let track = rect(x0 + 60.0, y0 + 182.0, big.right() - 60.0, y0 + 188.0);
            ui.painter().rect_filled(track, 3.0, alpha(0.16 * ca));
            let mut fill = track;
            fill.set_width((track.width() * self.shown).max(0.0));
            if fill.width() > 0.5 {
                ui.painter().rect_filled(fill, 3.0, ACCENT_LIGHT.gamma_multiply(ca));
                let sweep = ((now * 0.8).fract() as f32) * (fill.width() + 80.0) - 60.0;
                let sw = rect(fill.left() + sweep, fill.top(), fill.left() + sweep + 60.0, fill.bottom());
                ui.painter().with_clip_rect(fill).rect_filled(sw, 3.0, w((70.0 * ca) as u8));
            }

            // numbers
            let left = format!("{} of {} finished", s.done, s.total);
            let right = if s.finished { String::new() } else if self.rate > 0.05 {
                format!("{:.1} / {:.0} MB  ·  {:.1} MB/s", p.done_mb, p.total_mb, self.rate)
            } else {
                format!("{:.1} / {:.0} MB", p.done_mb, p.total_mb)
            };
            text_at(ui, pos2(track.left(), y0 + 208.0), Align2::LEFT_CENTER, &left, 12.0, false, alpha(0.55 * ca));
            text_at(ui, pos2(track.right(), y0 + 208.0), Align2::RIGHT_CENTER, &right, 12.0, false, alpha(0.55 * ca));

            // cancel while running, back when finished
            let r = Rect::from_center_size(pos2(cx, y0 + 270.0), vec2(160.0, 34.0));
            let resp = ui.interact(r, egui::Id::new("cardbtn"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let enabled = ca > 0.6 && !cancelling;
            if s.finished {
                let done_label = if s.install_in_files { "Close" } else { "Back to library" };
                pill_in(ui, &g, r, &resp, "cardbtn", done_label, 14.0, false, None, true);
                if resp.clicked() && ca > 0.6 { self.card_open = false; }
            } else {
                pill_in(ui, &g, r, &resp, "cardbtn", "Cancel", 14.0, false, None, enabled);
                if resp.clicked() && enabled { *s.cancel_install.lock().unwrap() = true; }
            }
        });
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // transparent window so the rounded corners show
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        ctx.request_repaint();
        // Apply the result of a background connection (switch repository, or keep the current
        // installers and show the error) before drawing this frame.
        self.finish_load();
        self.finish_files();

        // Fit the layout onto the monitor once (smaller or highly scaled screens) and center it.
        if !self.fitted && ctx.input(|i| i.viewport().monitor_size).is_some() {
            self.fitted = true;
            self.fit_window(ctx);
        }
        // Fullscreen: F11 toggles it, Escape leaves it (the green chrome button and a double-click
        // on the title strip do the same).
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            let on = !self.fullscreen;
            self.set_fullscreen(ctx, on);
        } else if self.fullscreen && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_fullscreen(ctx, false);
        }

        // Liquid glass (Settings, off by default): refract the desktop behind the window.
        // When turned off again, put the built-in backdrop back into the glass texture.
        let liquid = self.settings.liquid_glass;
        if liquid != self.liquid_on {
            self.liquid_on = liquid;
            if liquid {
                match self.capture.as_ref() {
                    Some(c) => c.refresh(),
                    None => { if let Some(raw) = self.window { self.capture = Some(capture::Capture::new(raw)); } }
                }
            } else if let Some(gl) = frame.gl() {
                let (bw, bh, pixels) = backdrop();
                self.glass.upload(gl, bw, bh, &pixels);
                self.seen = [0, 0, 1, 1];
            }
        }

        let ppp = ctx.pixels_per_point();
        let screen = ctx.screen_rect();
        // Until a snapshot exists (or with liquid glass off) the backdrop is stretched over the window.
        let mut view = [0.0, 0.0, ppp, screen.width() * ppp, screen.height() * ppp];
        if liquid {
            if let Some(capture) = self.capture.as_mut() {
                if let (Some(f), Some(gl)) = (capture.update(), frame.gl()) {
                    self.glass.upload(gl, f.tw, f.th, &f.pixels);
                    self.seen = [f.x, f.y, f.w, f.h];
                }
                if self.seen[2] > 1 {
                    // Read the position every frame, so the glass keeps up while the window moves.
                    let (x, y) = capture.origin();
                    let [sx, sy, w, h] = self.seen;
                    view = [(x - sx) as f32, (y - sy) as f32, ppp, w as f32, h as f32];
                }
            }
        }
        self.glass.view = view;
        // F5 takes a fresh snapshot of the desktop behind the glass.
        if liquid && ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            if let Some(c) = self.capture.as_ref() { c.refresh(); }
        }
        let g = self.glass;
        let now = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let full = Rect::from_min_size(Pos2::ZERO, screen.size());
        let corner = if self.fullscreen { 0.0 } else { 34.0 };

        // The glass window itself, under everything (square and edge to edge in fullscreen)
        let bg = ctx.layer_painter(egui::LayerId::background());
        g.paint(&bg, full, corner, 0.0, glass::PANEL);
        bg.rect_filled(full, corner, k(TINT));
        // a hairline rim, like the edge of a sheet of glass
        if !self.fullscreen { bg.rect_stroke(full.shrink(0.5), 34.0, Stroke::new(1.0_f32, w(22))); }

        // Timed from the first frame on screen, so a slow window start cannot skip it
        let since = *self.splash_from.get_or_insert(now);
        let loading = self.state.lock().unwrap().loading;
        // The full splash only plays when nothing is loaded yet (or a fresh load from an empty
        // library); a reconnect attempt keeps the current page visible while it runs.
        let splashing = now - since < SPLASH_SECONDS || (loading && self.splash_load);

        // ---- window chrome: brand on the left, fullscreen / minimize / close on the right; drag from here
        egui::TopBottomPanel::top("chrome").exact_height(60.0).show_separator_line(false)
            .frame(egui::Frame::none()).show(ctx, |ui| {
                let chrome = ui.max_rect();
                // The drag strip ends before the window buttons: a drag-sensing widget underneath
                // them would otherwise start moving the window when a button is pressed.
                let strip = Rect::from_min_max(chrome.min, pos2(chrome.right() - 146.0, chrome.bottom()));
                let drag = ui.interact(strip, egui::Id::new("drag"), Sense::click_and_drag());
                if !self.fullscreen { self.drag_window(ctx, drag.drag_started(), drag.dragged()); }
                if drag.double_clicked() {
                    let on = !self.fullscreen;
                    self.set_fullscreen(ctx, on);
                }
                if !splashing { brand(ui, &self.logo, pos2(24.0, 32.0)); }

                let right = chrome.right();
                for (i, (kind, hot)) in [
                    (Glyph::Close, DANGER),
                    (Glyph::Expand, GOOD),
                    (Glyph::Minus, w(34)),
                ].into_iter().enumerate() {
                    let r = rect(right - 56.0 - i as f32 * 40.0, 17.0, right - 26.0 - i as f32 * 40.0, 47.0);
                    let resp = ui.interact(r, egui::Id::new(kind as u8), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let hv = ctx.animate_bool_with_time(egui::Id::new(kind as u8).with("h"), resp.hovered(), 0.12);
                    // circular controls, like a close button: red close, grey minimize, green fullscreen
                    ui.painter().circle_filled(r.center(), 14.0, mix(w(12), hot, hv));
                    let size = if kind == Glyph::Expand { 13.0 } else { 12.0 };
                    glyph(ui.painter(), Rect::from_center_size(r.center(), vec2(size, size)), kind,
                        if kind == Glyph::Close { mix(alpha(0.72), Color32::WHITE, hv) } else { alpha(lerp(0.72, 1.0, hv)) });
                    if resp.clicked() {
                        match kind {
                            Glyph::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Glyph::Expand => { let on = !self.fullscreen; self.set_fullscreen(ctx, on); }
                            _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        }
                    }
                }
            });

        if splashing {
            let (kind, _) = self.active.label();
            let title = if loading { format!("Connecting to {kind}") } else { "Getting ready".into() };
            let t = (now - since) as f32;
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| splash(ui, &self.logo, t, &title));
            return;
        }

        let state = self.state.clone();
        let (mut load, mut start, mut smart) = (false, false, false);
        let mut start_all = false;
        let mut load_files = false;
        let mut switch_slot: Option<source::RepoSlot> = None;
        {
            let mut guard = state.lock().unwrap();
            let s = &mut *guard;
            let busy = s.busy;
            // The installers list is always the starting page; Settings only when picked.
            let on_settings = self.page == Page::Settings;
            let has_items = !s.items.is_empty();
            if has_items {
                self.sync_icons(ctx, s);
            }

            // Page changes fade the content in and stagger the rows
            let key = if on_settings { "settings".to_string() } else { format!("lib:{}", self.tab) };
            if key != self.page_key { self.page_key = key; self.switch_at = now; }
            let since_switch = (now - self.switch_at) as f32;
            let page_a = ease_out(since_switch / 0.3);

            // Projects / Files only appears once a source of your own is configured for it
            // (your repository or Google Drive), never for the built-in default repo.
            let own_repo = !self.settings.files_repo.trim().is_empty() || self.settings.files_ready();
            if !own_repo && self.tab == PROJECTS_TAB { self.tab.clear(); }
            if self.tab != PROJECTS_TAB { self.confirm_all = false; }

            // ---- sidebar
            egui::SidePanel::left("side").exact_width(232.0).resizable(false).show_separator_line(false)
                .frame(egui::Frame::none().inner_margin(Margin { left: 16.0, right: 8.0, top: 4.0, bottom: 20.0 }))
                .show(ctx, |ui| {
                    // two slots for the glass lens, filled once the active row is known
                    let lens_glass = ui.painter().add(Shape::Noop);
                    let lens_tint = ui.painter().add(Shape::Noop);
                    let mut active_rect: Option<Rect> = None;

                    section(ui, "LIBRARY");
                    ui.add_space(2.0);

                    // The library list scrolls when a repository has many folders; Settings and the
                    // status card stay pinned to the bottom.
                    let list_h = (ui.available_height() - 124.0).max(150.0);
                    let list = egui::ScrollArea::vertical().id_salt("sidelist").max_height(list_h)
                        .auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;

                        if has_items || !s.folders.is_empty() {
                            let mut tabs = vec![String::new()];
                            for i in &s.items { if !tabs.contains(&i.category) { tabs.push(i.category.clone()); } }
                            // Folders of the repository that have no installers yet are tabs too:
                            // opening one explains that the folder is empty instead of hiding it.
                            for f in &s.folders {
                                if !tabs.iter().any(|t| t.eq_ignore_ascii_case(f)) { tabs.push(f.clone()); }
                            }
                            for tab in tabs {
                                let count = s.items.iter().filter(|i| tab.is_empty() || i.category == tab).count();
                                let name = if tab.is_empty() { "Everything" } else { tab.as_str() };
                                let active = !on_settings && self.tab == tab;
                                let icon = if tab.is_empty() { Glyph::Grid }
                                    else if tab.eq_ignore_ascii_case("drivers") { Glyph::Chip } else { Glyph::Folder };
                                let (clicked, r) = nav_row(ui, name, Some(count), active, icon);
                                if active { active_rect = Some(r); }
                                if clicked && !self.card_open {
                                    self.tab = tab.clone();
                                    self.page = Page::Library;
                                }
                            }
                        } else {
                            let text = if s.loading { "Loading..." } else if self.settings.slot().is_some() { "No installers yet" } else { "No items" };
                            ui.add_enabled(false, egui::Button::new(RichText::new(text).color(MUTED))
                                .fill(Color32::TRANSPARENT).rounding(10.0).min_size(vec2(ui.available_width(), 38.0)));
                        }

                        // Projects / Files: only for your own repository (hidden until one is set).
                        if own_repo {
                            let active = !on_settings && self.tab == PROJECTS_TAB;
                            let (clicked, r) = nav_row(ui, PROJECTS_TAB, None, active, Glyph::Repo);
                            if active { active_rect = Some(r); }
                            if clicked && !self.card_open {
                                self.tab = PROJECTS_TAB.to_string();
                                self.page = Page::Library;
                            }
                        }
                    });
                    // Only show the lens while the active row is inside the scrolled view.
                    if let Some(r) = active_rect {
                        if !list.inner_rect.intersects(r) { active_rect = None; }
                    }

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        let (clicked, r) = nav_row(ui, "Settings", None, on_settings, Glyph::Gear);
                        if on_settings { active_rect = Some(r); }
                        if clicked && !self.card_open {
                            self.settings = self.active.clone();
                            self.page = Page::Settings;
                        }
                        ui.add_space(8.0);
                        let (kind, detail) = self.active.label();
                        let dot = if s.failed && s.items.is_empty() { BAD } else if s.items.is_empty() { MUTED } else { GOOD };
                        ui.allocate_ui_with_layout(vec2(ui.available_width(), 58.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            egui::Frame::none().fill(w(10)).stroke(Stroke::new(1.0_f32, w(10)))
                                .rounding(12.0).inner_margin(12.0).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.0, dot);
                                    ui.label(RichText::new(kind).size(13.0).color(INK).strong());
                                });
                                ui.add(egui::Label::new(RichText::new(detail).size(11.5).color(MUTED)).truncate());
                            });
                        });
                    });

                    // the lens: a glass drop that springs to the active row, stretching with speed
                    if let Some(r) = active_rect {
                        let target = r.center().y;
                        if !self.lens_ready { self.lens_y = target; self.lens_ready = true; }
                        let sdt = dt.min(1.0 / 30.0);
                        self.lens_v += (900.0 * (target - self.lens_y) - 48.0 * self.lens_v) * sdt;
                        self.lens_y += self.lens_v * sdt;
                        let moving = self.lens_v.abs() > 90.0 || (target - self.lens_y).abs() > 4.0;
                        let lift = ctx.animate_bool_with_time(egui::Id::new("lenslift"), moving, 0.09);
                        let stretch = (self.lens_v.abs() * 0.012).min(16.0);
                        let size = vec2(r.width(), 38.0 + stretch + lift * 6.0);
                        let lens = Rect::from_center_size(pos2(r.center().x, self.lens_y), size);
                        let mix = |a: f32, b: f32| a + (b - a) * lift;
                        let style = glass::Style {
                            blur: mix(4.0, 1.0), gain: mix(0.8, 0.95), lift: mix(0.10, 0.04), shade: 0.1,
                            zoom: mix(0.96, 0.85), bevel: 16.0, bend: mix(24.0, 55.0), opacity: 1.0,
                        };
                        ui.painter().set(lens_glass, g.shape(lens, 13.0, lift * 0.3, style));
                        ui.painter().set(lens_tint, Shape::rect_filled(lens.shrink(1.0), 12.0, ACCENT.gamma_multiply(0.26 - 0.10 * lift)));
                    }
                });

            // ---- bottom bar space (the bar itself is drawn by the overlay)
            let count = s.items.iter().filter(|i| i.on).count();
            let mb = s.items.iter().filter(|i| i.on).map(|i| i.size).sum::<u64>() / 1_048_576;
            // The install bar belongs to the installers library; Projects / Files has its own
            // "Install everything" button and its own progress card.
            let show_bar = !on_settings && has_items && self.tab != PROJECTS_TAB;
            if show_bar {
                egui::TopBottomPanel::bottom("bar").exact_height(86.0).show_separator_line(false)
                    .frame(egui::Frame::none()).show(ctx, |_| {});
            }

            // ---- content
            egui::CentralPanel::default()
                .frame(egui::Frame::none().inner_margin(Margin { left: 12.0, right: 28.0, top: 6.0, bottom: 8.0 }))
                .show(ctx, |ui| {
                    if on_settings {
                        ui.set_opacity(page_a);
                        self.settings_page(ui, s, &mut load, &mut load_files);
                        return;
                    }

                    // The projects/files tab: browse the Projects / Files connection and install
                    // everything in it. The installers library list is left untouched.
                    if self.tab == PROJECTS_TAB {
                        let files = self.files.clone();
                        let mut f = files.lock().unwrap();
                        let b = busy || f.loading;
                        ui.scope(|ui| {
                            ui.set_opacity(page_a);
                            self.projects_page(ui, &mut f, b, &mut load_files, &mut start_all);
                        });
                        return;
                    }

                    let tab = self.tab.clone();
                    ui.scope(|ui| {
                        ui.set_opacity(page_a);
                        let title = if !has_items { "Installers" } else if tab.is_empty() { "Everything" } else { tab.as_str() };
                        ui.label(head(title, 28.0).color(INK));
                        ui.add_space(5.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            match &s.hw {
                                Some(h) => for part in h.summary().split(" • ") { chip(ui, part, SOFT); },
                                None => chip(ui, "Looking at your hardware...", MUTED),
                            }
                        });
                        ui.add_space(16.0);

                        if !s.connect_error.is_empty() { banner(ui, &s.connect_error, true, busy); }
                        if !s.message.is_empty() { banner(ui, &s.message, s.failed, busy); }
                    });

                    // Empty states: an empty folder tab first, then a repository with nothing to list.
                    let folder_empty = !tab.is_empty() && s.items.iter().all(|i| i.category != tab);
                    if folder_empty || !has_items {
                        let switch = ui.scope(|ui| {
                            ui.set_opacity(page_a);
                            if folder_empty {
                                self.folder_empty_card(ui, &tab)
                            } else {
                                // No files at all (empty repository) vs. files but no installers.
                                let repo_empty = s.folders.is_empty() && s.tree.is_empty();
                                match self.settings.slot() {
                                    Some(source::RepoSlot::Same) => self.same_empty_card(ui, s.loaded, repo_empty, busy, &mut load),
                                    Some(source::RepoSlot::Another) => self.connect_card(ui, s.loaded, repo_empty, busy || s.loading, &mut load),
                                    None => { self.drive_empty_card(ui, busy); None }
                                }
                            }
                        }).inner;
                        if switch.is_some() { switch_slot = switch; }
                        return;
                    }

                    // Search + bulk select
                    ui.horizontal(|ui| {
                        let room = (ui.available_width() - 230.0).max(160.0);
                        let resp = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(RichText::new("Search apps and drivers").color(MUTED))
                            .margin(Margin { left: 32.0, right: 12.0, top: 9.0, bottom: 9.0 }).desired_width(room));
                        // TextEdit's response rect is inset by the margin, so step back out to the field edge.
                        glyph(ui.painter(), Rect::from_center_size(
                            pos2(resp.rect.left() - 16.0, resp.rect.center().y), vec2(14.0, 14.0)),
                            Glyph::Search, alpha(0.45));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let needle = self.search.to_lowercase();
                            // Real pill buttons (accent "Select all", glass "Select none") that light up on
                            // hover and shrink when pressed, so every click gives clear feedback.
                            let none = pill(ui, &g, vec2(98.0, 30.0), "selnone", "Select none", 12.0, false, None, !busy);
                            let all = pill(ui, &g, vec2(88.0, 30.0), "selall", "Select all", 12.0, true, Some(ACCENT), !busy);
                            if none.clicked() || all.clicked() {
                                let on = all.clicked();
                                s.items.iter_mut()
                                    .filter(|i| (tab.is_empty() || i.category == tab) && i.name.to_lowercase().contains(&needle))
                                    .for_each(|i| i.on = on);
                                self.confirm = false;
                            }
                        });
                    });
                    ui.add_space(10.0);

                    // Smart Pick
                    let has_key = !self.active.llm.trim().is_empty();
                    let can_pick = !busy && s.hw.is_some() && has_key;
                    let why = if !has_key { "Add an AI API key in Settings" }
                        else if s.hw.is_none() { "Still detecting your hardware" } else { "Please wait" };
                    egui::Frame::none().fill(w(CARD_FILL)).stroke(Stroke::new(1.0_f32, w(10))).rounding(14.0)
                        .inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            glyph(ui.painter(), icon, Glyph::Sparkle, ACCENT_LIGHT);
                            ui.add_space(2.0);
                            ui.label(RichText::new("Smart Pick").size(13.5).color(INK).strong());
                            ui.add_space(6.0);
                            ui.add(egui::TextEdit::singleline(&mut self.goal).hint_text(RichText::new("e.g. Gaming + Discord").color(MUTED))
                                .char_limit(80).margin(vec2(12.0, 7.0))
                                .desired_width((ui.available_width() - 168.0).max(120.0)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let r = pill(ui, &g, vec2(126.0, 32.0), "smartpick", "Choose for me", 13.0, true, Some(ACCENT), can_pick);
                                if !can_pick { r.on_hover_text(why); } else if r.clicked() { smart = true; }
                            });
                        });
                    });
                    ui.add_space(14.0);

                    let needle = self.search.to_lowercase();
                    let shown = |i: &Item| (tab.is_empty() || i.category == tab) && i.name.to_lowercase().contains(&needle);
                    let total_shown = s.items.iter().filter(|i| shown(i)).count();
                    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut any = false;
                        for (n, item) in s.items.iter_mut().filter(|i| shown(i)).enumerate() {
                            any = true;
                            // rows rise in one after another when the page opens
                            let fade = if n < 16 { ease_out((since_switch - n as f32 * 0.035) / 0.3) } else { page_a };
                            if row(ui, item, busy || self.card_open, fade, n + 1 < total_shown, self.icons.get(&item.id)) { self.confirm = false; }
                        }
                        if !any {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| ui.label(RichText::new("Nothing matches your search.").size(13.0).color(MUTED)));
                        }
                        // keep the last row clear of the floating bottom bar
                        ui.add_space(if s.items.is_empty() { 6.0 } else { 78.0 });
                    });
                });

            self.overlay(ctx, s, count, mb, show_bar, &mut start);
        }
        // A sidebar repository switch is applied after the state lock is released.
        if let Some(slot) = switch_slot {
            self.select_slot(ctx, slot);
        } else {
            if load_files { self.load_files(ctx); }
            if load { self.load(ctx); }
            if smart { self.confirm = false; self.smart_pick(ctx); }
            if start {
                let mut s = self.state.lock().unwrap();
                s.install_in_files = false;
                s.browser_install_items.clear();
                drop(s);
                self.card_open = true;
                self.install(ctx, false);
            }
            if start_all { self.confirm = false; self.card_open = true; self.install_everything(ctx); }
        }
    }
}

fn main() -> eframe::Result {
    let img = image::load_from_memory(ICON_PNG).expect("icon").to_rgba8();
    let small = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Lanczos3);
    let icon = egui::IconData { rgba: small.into_raw(), width: 256, height: 256 };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("All in One")
            .with_inner_size([W, H])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(icon),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("All in One", options, Box::new(|cc| {
        let ctx = &cc.egui_ctx;
        ctx.set_theme(egui::Theme::Dark);

        // Inter, like the Saturn installer: regular for text, semibold for headings
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("regular".into(), egui::FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf")));
        fonts.font_data.insert("heavy".into(), egui::FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf")));
        let base = fonts.families.entry(FontFamily::Proportional).or_default();
        base.insert(0, "regular".into());
        let mut heavy = base.clone();
        heavy.insert(0, "heavy".into());
        fonts.families.insert(FontFamily::Name("head".into()), heavy);
        ctx.set_fonts(fonts);

        ctx.all_styles_mut(|st| {
            st.visuals = egui::Visuals::dark();
            st.visuals.panel_fill = Color32::TRANSPARENT;
            st.visuals.window_fill = Color32::from_rgb(28, 28, 30);
            st.visuals.extreme_bg_color = w(FIELD_FILL); // text fields: grouped fill on the glass
            st.visuals.faint_bg_color = w(10);
            st.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.55);
            st.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT); // focus ring on text fields
            st.visuals.hyperlink_color = ACCENT_LIGHT;
            // No outlines anywhere: panels, cards, fields, buttons, popups
            st.visuals.window_stroke = Stroke::NONE;
            st.visuals.window_shadow = egui::epaint::Shadow::NONE;
            st.visuals.popup_shadow = egui::epaint::Shadow::NONE;
            st.visuals.window_rounding = 14.0.into();
            let wd = &mut st.visuals.widgets;
            for (v, fill) in [(&mut wd.noninteractive, w(10)), (&mut wd.inactive, w(18)), (&mut wd.hovered, w(30)),
                              (&mut wd.active, w(42)), (&mut wd.open, w(26))] {
                v.bg_stroke = Stroke::NONE;
                v.rounding = 10.0.into();
                v.bg_fill = fill;
                v.weak_bg_fill = fill;
                v.expansion = 0.0;
            }
            wd.inactive.fg_stroke.color = SOFT;
            wd.hovered.fg_stroke.color = INK;
            wd.active.fg_stroke.color = INK;
            st.spacing.button_padding = vec2(12.0, 6.0);
            st.spacing.item_spacing = vec2(8.0, 6.0);
            st.spacing.icon_width = 20.0;
            let mut scroll = egui::style::ScrollStyle::floating();
            scroll.bar_width = 6.0;
            scroll.floating_width = 6.0;
            scroll.floating_allocated_width = 8.0;
            st.spacing.scroll = scroll;
        });

        capture::show_in_alt_tab(cc);
        let gl = cc.gl.as_ref().expect("OpenGL renderer");
        let glass = glass::Glass::new(gl);
        {
            // Shown until the first desktop snapshot arrives (or always, without see-through).
            let (bw, bh, pixels) = backdrop();
            glass.upload(gl, bw, bh, &pixels);
        }

        github::Repos::ensure_file();
        let mut settings = Settings::load();
        // "Another" is the default tab: preset its repository from repos.json when none is connected yet.
        if settings.repo.trim().is_empty() { settings.repo = github::Repos::load().another; }
        // Projects / Files has its own repository (never the built-in default repo).
        if settings.files_repo.trim().is_empty() { settings.files_repo = settings.repo.trim().to_string(); }
        settings.files_source = if settings.files_source == Source::Drive { Source::Drive } else { Source::GitHub };
        let files_ready = settings.files_ready();
        let library_ready = settings.ready();
        let mut app = App {
            settings: settings.clone(),
            active: settings.clone(),
            files: Arc::new(Mutex::new(FileBrowser::default())),
            goal: String::new(),
            state: Default::default(),
            confirm: false,
            tab: String::new(),
            page: Page::Library,
            search: String::new(),
            splash_from: None,
            splash_load: false,
            fitted: false,
            fullscreen: false,
            logo: load_texture(ctx, "logo", ICON_PNG),
            icons: HashMap::new(),
            glass,
            window: capture::window_handle(cc),
            liquid_on: settings.liquid_glass,
            capture: if settings.liquid_glass {
                capture::window_handle(cc).map(capture::Capture::new)
            } else { None },
            seen: [0, 0, 1, 1],
            lens_y: 0.0,
            lens_v: 0.0,
            lens_ready: false,
            seg_x: 0.0,
            seg_v: 0.0,
            seg_ready: false,
            page_key: String::new(),
            switch_at: 0.0,
            card_open: false,
            confirm_all: false,
            morph: 0.0,
            morph_v: 0.0,
            shown: 0.0,
            rate: 0.0,
            last_mb: 0.0,
            step_prev: String::new(),
            step_cur: String::new(),
            step_at: 0.0,
        };
        app.detect(ctx);
        // Restore what was connected last time: the installers library from whatever source it
        // last used (Same repo, Another repo or Google Drive), and Projects / Files from its own
        // repository or Drive. Both run in the background; a failed or empty answer keeps the
        // installers that are already loaded.
        if library_ready {
            app.load(ctx);
        }
        if files_ready {
            app.load_files(ctx);
        }
        Ok(Box::new(app))
    }))
}
