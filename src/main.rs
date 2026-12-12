#![windows_subsystem = "windows"]
mod ai;
mod config;
mod drive;
mod github;
mod hw;
mod install;

use config::{Cfg, Source};
use drive::{Item, Loc, Res};
use eframe::egui::{self, Color32, FontFamily, RichText};
use std::{collections::HashSet, fs, path::PathBuf, sync::{Arc, Mutex}, thread};

// Shortest time the loading screen stays visible, in seconds
const SPLASH_SECONDS: f64 = 1.6;

// Palette
const BG: Color32 = Color32::from_rgb(14, 17, 22);
const SIDE: Color32 = Color32::from_rgb(18, 22, 29);
const CARD: Color32 = Color32::from_rgb(24, 29, 38);
const PICKED: Color32 = Color32::from_rgb(20, 42, 45);
const LINE: Color32 = Color32::from_rgb(42, 49, 62);
const INK: Color32 = Color32::from_rgb(232, 236, 242);
const MUTED: Color32 = Color32::from_rgb(136, 146, 164);
const ACCENT: Color32 = Color32::from_rgb(45, 212, 167);
const DARK: Color32 = Color32::from_rgb(8, 24, 20);
const RED: Color32 = Color32::from_rgb(255, 138, 128);
const GREEN: Color32 = Color32::from_rgb(92, 214, 150);
const AMBER: Color32 = Color32::from_rgb(255, 196, 92);

const GAP: f32 = 10.0;
const MIN_CARD: f32 = 180.0; // Made 3x smaller (was 290)

#[derive(Default)]
struct State { items: Vec<Item>, message: String, busy: bool, loading: bool, total: usize, done: usize, hw: Option<hw::Hardware> }

#[derive(Clone, Copy, PartialEq)]
enum Page { Library, Settings }

struct App { cfg: Cfg, goal: String, state: Arc<Mutex<State>>, confirm: bool, tab: String, page: Page, search: String, splash_from: Option<f64> }

fn head(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("head".into()))
}

fn fetch(cfg: &Cfg, item: &Item, progress: impl Fn(u64)) -> Res<PathBuf> {
    match item.loc {
        Loc::Drive => drive::download(&cfg.key, item, progress),
        _ => github::download(cfg, item, progress),
    }
}

impl App {
    fn load(&mut self, ctx: &egui::Context) {
        self.cfg.clean();
        let cfg = self.cfg.clone();
        let (state, ctx) = (self.state.clone(), ctx.clone());
        self.confirm = false;
        self.tab.clear();
        self.page = Page::Library;
        self.splash_from = None;
        { let mut s = state.lock().unwrap(); s.busy = true; s.loading = true; s.message.clear(); }
        thread::spawn(move || {
            let mut items = Vec::new();
            let result = match cfg.source {
                Source::GitHub => github::list(&cfg, &mut items),
                Source::Drive => drive::list(&cfg.key, &drive::folder_id(&cfg.link), "General", 0, &mut items),
            };
            // Drivers first, then by folder name
            items.sort_by_key(|i| (!i.category.eq_ignore_ascii_case("drivers"), i.category.clone()));
            let empty = items.is_empty();
            let mut s = state.lock().unwrap();
            s.loading = false;
            s.message = match result {
                Ok(()) => match cfg.save() {
                    Ok(()) if empty => cfg.empty_hint(),
                    Ok(()) => String::new(),
                    Err(e) => format!("Loaded, but settings were not saved: {e}"),
                },
                Err(e) => format!("Could not load: {e}"),
            };
            s.items = items;
            s.busy = false;
            ctx.request_repaint();
        });
    }

    fn install(&self, ctx: &egui::Context) {
        let (cfg, state, ctx) = (self.cfg.clone(), self.state.clone(), ctx.clone());
        state.lock().unwrap().busy = true;
        thread::spawn(move || {
            let queue: Vec<(usize, Item)> = state.lock().unwrap().items.iter().cloned()
                .enumerate().filter(|(_, i)| i.on).collect();
            { let mut s = state.lock().unwrap(); s.total = queue.len(); s.done = 0; s.message = "Creating a restore point...".into(); }
            ctx.request_repaint();
            let note = match install::restore_point() {
                Ok(()) => String::new(),
                Err(e) => format!("No restore point created ({e})"),
            };
            state.lock().unwrap().message = note.clone();
            for (n, item) in queue {
                let set = |text: String| { state.lock().unwrap().items[n].status = text; ctx.request_repaint(); };
                let result = fetch(&cfg, &item, |p| set(format!("Downloading {p}%")))
                    .and_then(|path| { set("Installing".into()); install::run(&path) });
                set(result.unwrap_or_else(|e| format!("Failed: {e}")));
                state.lock().unwrap().done += 1;
            }
            let mut s = state.lock().unwrap();
            s.busy = false;
            s.message = if note.is_empty() { "Finished".into() } else { format!("Finished. {note}") };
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
        let (llm, goal) = (self.cfg.llm.trim().to_string(), self.goal.trim().to_string());
        let (state, ctx) = (self.state.clone(), ctx.clone());
        let (profile, items) = {
            let mut s = state.lock().unwrap();
            let Some(profile) = s.hw.clone() else { return };
            s.busy = true;
            s.message = "Smart Pick is choosing for this PC...".into();
            (profile, s.items.clone())
        };
        thread::spawn(move || {
            let goal = if goal.is_empty() { "general use".to_string() } else { goal };
            let result = ai::pick(&llm, &profile, &goal, &items);
            let mut guard = state.lock().unwrap();
            let s = &mut *guard;
            let message = match result {
                Ok(pick) => {
                    let chosen: HashSet<&String> = pick.selected_item_ids.iter().collect();
                    for item in s.items.iter_mut() {
                        item.on = chosen.contains(&item.id);
                        item.reason = pick.item_reasons.get(&item.id).cloned().unwrap_or_default();
                    }
                    format!("Smart Pick selected {} of {} items", chosen.len(), s.items.len())
                }
                Err(e) => format!("Smart Pick failed: {e}"),
            };
            s.message = message;
            s.busy = false;
            ctx.request_repaint();
        });
    }
}

// ---------- loading screen with modern icon animation ----------

// Modern app icon with smooth pulsing animation
fn app_icon(p: &egui::Painter, center: egui::Pos2, t: f32, size: f32) {
    // Pulsing scale effect
    let pulse = (t * 2.0).sin() * 0.08 + 1.0;
    let s = size * pulse;
    
    // Main rounded square background with gradient effect
    let rect = egui::Rect::from_center_size(center, egui::vec2(s, s));
    
    // Gradient background (simulated with multiple layers)
    for i in 0..5 {
        let alpha = 0.2 - i as f32 * 0.03;
        let offset = i as f32 * 1.5;
        let r = egui::Rect::from_center_size(
            center + egui::vec2(offset, offset),
            egui::vec2(s, s)
        );
        p.rect_filled(r, s * 0.25, ACCENT.gamma_multiply(alpha));
    }
    
    // Main icon background
    p.rect_filled(rect, s * 0.25, ACCENT);
    
    // Four animated blocks inside
    let block_size = s * 0.18;
    let spacing = s * 0.12;
    
    for (dx, dy, delay) in [
        (-1.0, -1.0, 0.0),
        (1.0, -1.0, 0.1),
        (-1.0, 1.0, 0.2),
        (1.0, 1.0, 0.3),
    ] {
        let wave = ((t * 3.0 + delay).sin() + 1.0) / 2.0;
        let block_pulse = 1.0 + wave * 0.15;
        let block_center = center + egui::vec2(dx * spacing, dy * spacing);
        let block_rect = egui::Rect::from_center_size(
            block_center,
            egui::vec2(block_size * block_pulse, block_size * block_pulse)
        );
        
        // Rotating effect
        let _rotation = t * 0.5 + delay;
        let alpha = 0.9 + wave * 0.1;
        
        p.rect_filled(block_rect, block_size * 0.3, DARK.gamma_multiply(alpha));
        
        // Glow effect
        p.circle_filled(block_center, block_size * 0.7, DARK.gamma_multiply(0.1 * wave));
    }
    
    // Outer glow ring
    let glow_radius = s * 0.6 + ((t * 2.5).sin() + 1.0) * 3.0;
    for i in 0..8 {
        let alpha = 0.08 / (i + 1) as f32;
        p.circle_stroke(
            center,
            glow_radius + i as f32 * 2.0,
            egui::Stroke::new(2.0, ACCENT.gamma_multiply(alpha))
        );
    }
}

// Loading dots with wave effect
fn loading_dots(p: &egui::Painter, center: egui::Pos2, t: f32) {
    for i in 0..5 {
        let phase = t * 4.0 - i as f32 * 0.3;
        let wave = ((phase).sin() + 1.0) / 2.0;
        let y_offset = wave * 8.0 - 4.0;
        let alpha = 0.4 + wave * 0.6;
        let size = 3.0 + wave * 2.0;
        
        let pos = center + egui::vec2((i as f32 - 2.0) * 16.0, y_offset);
        
        // Glow
        p.circle_filled(pos, size * 1.5, ACCENT.gamma_multiply(0.2 * alpha));
        // Dot
        p.circle_filled(pos, size, ACCENT.gamma_multiply(alpha));
    }
}

// Progress arc around the icon
fn progress_arc(p: &egui::Painter, center: egui::Pos2, t: f32, radius: f32) {
    let progress = (t * 1.5).rem_euclid(2.0);
    let start_angle = progress * std::f32::consts::PI;
    let end_angle = start_angle + std::f32::consts::PI * 0.6;
    
    let points = 50;
    for i in 0..points {
        let angle = start_angle + (end_angle - start_angle) * i as f32 / points as f32;
        let next_angle = start_angle + (end_angle - start_angle) * (i + 1) as f32 / points as f32;
        
        let p1 = center + egui::vec2(angle.cos() * radius, angle.sin() * radius);
        let p2 = center + egui::vec2(next_angle.cos() * radius, next_angle.sin() * radius);
        
        let alpha = (i as f32 / points as f32) * 0.8;
        p.line_segment(
            [p1, p2],
            egui::Stroke::new(3.0, ACCENT.gamma_multiply(alpha))
        );
    }
}

fn splash(ui: &mut egui::Ui, title: &str) {
    let t = ui.input(|i| i.time) as f32;
    let center = ui.max_rect().center() - egui::vec2(0.0, 50.0);
    let p = ui.painter();

    // Animated background particles
    for i in 0..12 {
        let angle = (i as f32 / 12.0) * std::f32::consts::TAU + t * 0.3;
        let distance = 120.0 + ((t + i as f32 * 0.5).sin() * 20.0);
        let pos = center + egui::vec2(angle.cos() * distance, angle.sin() * distance);
        let wave = ((t * 2.0 + i as f32 * 0.3).sin() + 1.0) / 2.0;
        p.circle_filled(pos, 2.0 + wave * 1.5, ACCENT.gamma_multiply(0.1 + wave * 0.15));
    }

    // Progress arc
    progress_arc(p, center, t, 75.0);
    
    // Main app icon
    app_icon(p, center, t, 90.0);
    
    // Loading dots below icon
    loading_dots(p, center + egui::vec2(0.0, 80.0), t);

    // Title text with fade effect
    let title_alpha = ((t * 2.0).sin() + 1.0) / 2.0 * 0.3 + 0.7;
    p.text(
        center + egui::vec2(0.0, 120.0),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(18.0),
        INK.gamma_multiply(title_alpha)
    );

    // Rotating tips with smooth transitions
    let tips = [
        "🚀 Drivers are installed first",
        "✨ Click a card to select or skip it",
        "🌐 Installers come from GitHub by default",
        "💾 Keep your Wi-Fi driver on USB stick",
        "⚡ Silent installation with smart detection",
    ];
    let tip_index = ((t / 4.0) as usize) % tips.len();
    let blend = ((t / 4.0).fract() * 2.0).min(1.0);
    
    let current_tip = tips[tip_index];
    let tip_alpha = if blend < 0.1 { 1.0 - blend * 10.0 } else if blend > 0.9 { (1.0 - blend) * 10.0 } else { 1.0 };
    
    p.text(
        center + egui::vec2(0.0, 150.0),
        egui::Align2::CENTER_CENTER,
        current_tip,
        egui::FontId::proportional(13.0),
        MUTED.gamma_multiply(tip_alpha)
    );
    
    ui.ctx().request_repaint();
}

// ---------- small building blocks ----------

fn primary(text: &str, w: f32, h: f32) -> impl egui::Widget {
    egui::Button::new(RichText::new(text).size(14.5).color(DARK).strong())
        .fill(ACCENT).rounding(20.0).min_size(egui::vec2(w, h))
}

fn ghost(text: &str) -> impl egui::Widget {
    egui::Button::new(RichText::new(text).size(13.0).color(INK))
        .fill(CARD).stroke(egui::Stroke::new(1.0_f32, LINE)).rounding(20.0).min_size(egui::vec2(0.0, 32.0))
}

fn pill(text: &str, active: bool) -> impl egui::Widget {
    egui::Button::new(RichText::new(text).size(13.0).color(if active { DARK } else { MUTED }))
        .fill(if active { ACCENT } else { CARD })
        .stroke(egui::Stroke::new(1.0_f32, if active { ACCENT } else { LINE }))
        .rounding(20.0).min_size(egui::vec2(0.0, 30.0))
}

fn brand(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 10.0, ACCENT);
        for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = r.center() + egui::vec2(dx * 5.5, dy * 5.5);
            p.rect_filled(egui::Rect::from_center_size(c, egui::vec2(8.0, 8.0)), 2.5, DARK);
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(head("All in One", 20.0).color(INK));
            ui.label(RichText::new("Installer hub").size(11.0).color(MUTED));
        });
    });
}

/// 0 = download arrow, 1 = gear
fn icon(p: &egui::Painter, kind: u8, c: egui::Pos2, color: Color32) {
    let s = egui::Stroke::new(1.8_f32, color);
    if kind == 0 {
        p.line_segment([c + egui::vec2(0.0, -7.0), c + egui::vec2(0.0, 4.0)], s);
        p.line_segment([c + egui::vec2(-4.5, 0.0), c + egui::vec2(0.0, 5.0)], s);
        p.line_segment([c + egui::vec2(4.5, 0.0), c + egui::vec2(0.0, 5.0)], s);
        p.line_segment([c + egui::vec2(-7.0, 9.0), c + egui::vec2(7.0, 9.0)], s);
    } else {
        p.circle_stroke(c, 5.5, s);
        p.circle_filled(c, 2.0, color);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let d = egui::vec2(a.cos(), a.sin());
            p.line_segment([c + d * 6.5, c + d * 9.0], s);
        }
    }
}

fn nav(ui: &mut egui::Ui, kind: u8, text: &str, badge: Option<usize>, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), egui::Sense::click());
    let hover = resp.hovered();
    let p = ui.painter();
    if active || hover {
        p.rect_filled(rect, 14.0, if active { ACCENT } else { CARD });
    }
    let color = if active { DARK } else if hover { INK } else { MUTED };
    icon(p, kind, rect.left_center() + egui::vec2(24.0, 0.0), color);
    p.text(rect.left_center() + egui::vec2(46.0, 0.0), egui::Align2::LEFT_CENTER, text,
        egui::FontId::proportional(15.0), color);
    if let Some(n) = badge {
        let spot = egui::Rect::from_center_size(rect.right_center() - egui::vec2(26.0, 0.0), egui::vec2(34.0, 20.0));
        p.rect_filled(spot, 10.0, if active { DARK.gamma_multiply(0.22) } else { LINE });
        p.text(spot.center(), egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(12.0), color);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn banner(ui: &mut egui::Ui, text: &str) {
    let bad = ["Could not", "failed", "Failed", "No installers", "No restore point"].iter().any(|w| text.contains(w));
    let tint = if bad { RED } else { ACCENT };
    egui::Frame::none().fill(tint.gamma_multiply(0.12)).stroke(egui::Stroke::new(1.0_f32, tint.gamma_multiply(0.4)))
        .rounding(12.0).inner_margin(egui::vec2(12.0, 8.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).size(13.0).color(INK));
        });
    ui.add_space(8.0);
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, secret: bool, hint: &str) {
    ui.label(RichText::new(label).size(13.0).color(MUTED));
    ui.add(egui::TextEdit::singleline(value).password(secret).hint_text(hint)
        .margin(egui::vec2(12.0, 9.0)).desired_width(f32::INFINITY));
    ui.add_space(6.0);
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(MUTED));
}

// ---------- item card (compact version - 3x smaller) ----------

fn card(ui: &mut egui::Ui, item: &mut Item, w: f32, busy: bool) -> bool {
    let on = item.on;
    let frame = egui::Frame::none().fill(if on { PICKED } else { CARD })
        .stroke(egui::Stroke::new(1.0_f32, if on { ACCENT } else { LINE }))
        .rounding(12.0).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(w - 22.0);
            ui.set_min_height(50.0); // Reduced from 76
            let (name, ext) = item.name.rsplit_once('.').unwrap_or((&item.name, ""));
            let driver = ext.eq_ignore_ascii_case("zip") || item.category.eq_ignore_ascii_case("drivers");
            ui.horizontal(|ui| {
                // Smaller icon (28x28 instead of 40x40)
                let (icon, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                let tint = if driver { Color32::from_rgb(20, 140, 124) } else { Color32::from_rgb(112, 84, 214) };
                ui.painter().rect_filled(icon, 8.0, tint);
                let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                ui.painter().text(icon.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(15.0), Color32::WHITE);
                ui.add_space(3.0);
                ui.allocate_ui(egui::vec2((ui.available_width() - 28.0).max(60.0), 28.0), |ui| ui.vertical(|ui| {
                    // Smaller text (13.0 instead of 15.0)
                    ui.add(egui::Label::new(RichText::new(name).size(13.0).color(INK)).truncate());
                    let size_mb = item.size as f64 / 1_048_576.0;
                    // More compact info line
                    let info = if driver { 
                        format!("Driver · {:.1} MB", size_mb)
                    } else {
                        format!("{:.1} MB", size_mb)
                    };
                    ui.label(RichText::new(info).size(10.5).color(MUTED));
                }));
            });
            ui.add_space(4.0);
            let percent = item.status.strip_prefix("Downloading ")
                .and_then(|p| p.trim_end_matches('%').parse::<f32>().ok());
            if let Some(p) = percent {
                ui.add(egui::ProgressBar::new(p / 100.0).desired_width(ui.available_width()).desired_height(4.0).fill(ACCENT));
            } else if !item.status.is_empty() {
                let color = match item.status.as_str() {
                    "Installed" | "Nothing to update" => GREEN,
                    "Installing" | "Opened" => ACCENT,
                    "Restart needed" => AMBER,
                    _ => RED,
                };
                ui.add(egui::Label::new(RichText::new(&item.status).size(11.0).color(color)).truncate())
                    .on_hover_text(&item.status);
            } else if !item.reason.is_empty() {
                egui::Frame::none().fill(ACCENT.gamma_multiply(0.18)).rounding(6.0)
                    .inner_margin(egui::vec2(6.0, 2.0)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&item.reason).size(10.0).color(ACCENT)).truncate());
                    });
            }
        });

    // Smaller selection mark (9px instead of 11px)
    let rect = frame.response.rect;
    let (c, p) = (rect.right_top() + egui::vec2(-20.0, 20.0), ui.painter());
    if on {
        p.circle_filled(c, 9.0, ACCENT);
        let dark = egui::Stroke::new(1.8_f32, DARK);
        p.line_segment([c + egui::vec2(-4.0, 0.0), c + egui::vec2(-1.2, 3.2)], dark);
        p.line_segment([c + egui::vec2(-1.2, 3.2), c + egui::vec2(4.5, -2.8)], dark);
    } else {
        p.circle_stroke(c, 9.0, egui::Stroke::new(1.3_f32, MUTED));
    }

    let click = frame.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if click.hovered() && !on {
        ui.painter().rect_stroke(rect, 12.0_f32, egui::Stroke::new(1.5_f32, ACCENT.gamma_multiply(0.5)));
    }
    if !busy && click.clicked() {
        item.on = !item.on;
        return true;
    }
    false
}

// ---------- main window ----------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let state = self.state.clone();
        let (mut load, mut start, mut smart) = (false, false, false);

        // Timed from the first frame on screen, so a slow window start cannot skip it
        let now = ctx.input(|i| i.time);
        let since = *self.splash_from.get_or_insert(now);
        let loading = state.lock().unwrap().loading;
        if loading || now - since < SPLASH_SECONDS {
            let title = if loading { format!("Connecting to {}", self.cfg.short()) } else { "Getting ready".to_string() };
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG)).show(ctx, |ui| splash(ui, &title));
            return;
        }
        {
            let mut guard = state.lock().unwrap();
            let s = &mut *guard;
            let busy = s.busy;
            let settings = self.page == Page::Settings;
            let empty = s.items.is_empty();
            let count = s.items.iter().filter(|i| i.on).count();
            let mb = s.items.iter().filter(|i| i.on).map(|i| i.size).sum::<u64>() / 1_048_576;

            // ----- menu -----
            egui::SidePanel::left("side").exact_width(220.0).resizable(false)
                .frame(egui::Frame::none().fill(SIDE).inner_margin(egui::vec2(14.0, 18.0)))
                .show(ctx, |ui| {
                    brand(ui);
                    ui.add_space(26.0);
                    let name = if self.cfg.source == Source::Drive { "Drive" } else { "GitHub" };
                    if nav(ui, 0, name, Some(s.items.len()), !settings) { self.page = Page::Library; }
                    ui.add_space(6.0);
                    if nav(ui, 1, "Settings", None, settings) { self.page = Page::Settings; }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, if empty { MUTED } else { GREEN });
                            ui.add(egui::Label::new(RichText::new(self.cfg.label()).size(12.0).color(MUTED)).truncate());
                        });
                    });
                });

            // ----- install bar -----
            if !settings && !empty {
                egui::TopBottomPanel::bottom("bottom")
                    .frame(egui::Frame::none().fill(SIDE).inner_margin(egui::vec2(24.0, 14.0)))
                    .show(ctx, |ui| ui.horizontal(|ui| {
                        if busy && s.total > 0 {
                            let text = format!("{} of {} finished", s.done, s.total);
                            ui.add(egui::ProgressBar::new(s.done as f32 / s.total as f32).desired_width(260.0).fill(ACCENT).text(text));
                        } else {
                            ui.label(head(&format!("{count} selected"), 18.0).color(INK));
                            ui.label(RichText::new(format!("{mb} MB")).size(13.0).color(MUTED));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let text = if self.confirm { "Click again to confirm" } else { "Install selected" };
                            if ui.add_enabled(!busy && count > 0, primary(text, 190.0, 40.0)).clicked() {
                                start = self.confirm;
                                self.confirm = !self.confirm;
                            }
                        });
                    }));
            }

            // ----- page -----
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(BG).inner_margin(egui::vec2(28.0, 22.0)))
                .show(ctx, |ui| {
                    let title = if settings { "Settings".to_string() } else { format!("{} Installs", self.cfg.short()) };
                    ui.horizontal(|ui| {
                        ui.label(head(&title, 28.0).color(INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !settings && ui.add_enabled(!busy, ghost("Reload")).clicked() { load = true; }
                        });
                    });
                    let sub = if settings { "Choose where your installers come from.".to_string() } else { self.cfg.detail() };
                    note(ui, &sub);
                    ui.add_space(12.0);
                    if !s.message.is_empty() && !(empty && s.message.starts_with("No installers")) { banner(ui, &s.message); }

                    // ----- settings page -----
                    if settings {
                        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                            ui.set_max_width(560.0);
                            ui.add_enabled_ui(!busy, |ui| {
                                note(ui, "Source");
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    for (src, text) in [(Source::GitHub, "GitHub (default)"), (Source::Drive, "Google Drive")] {
                                        if ui.add(pill(text, self.cfg.source == src)).clicked() { self.cfg.source = src; }
                                    }
                                });
                                ui.add_space(14.0);

                                match self.cfg.source {
                                    Source::GitHub => {
                                        field(ui, "Repository", &mut self.cfg.repo, false, "owner/name");
                                        field(ui, "Folder in the repo (empty = whole repo)", &mut self.cfg.folder, false, "installers");
                                        field(ui, "Branch (empty = default branch)", &mut self.cfg.branch, false, "main");
                                        ui.checkbox(&mut self.cfg.releases, "Also read installers attached to Releases");
                                        ui.add_space(8.0);
                                        field(ui, "Access token (only for private repos)", &mut self.cfg.token, true, "github_pat_...");
                                        note(ui, "Use a fine-grained token with read-only Contents access to this repo.");
                                        note(ui, "It is saved in AllInOne.txt next to the app, in plain text.");
                                        ui.add_space(8.0);
                                        if ui.add(ghost("Reset to default repo")).clicked() { self.cfg.reset_github(); }
                                    }
                                    Source::Drive => {
                                        field(ui, "Folder link", &mut self.cfg.link, false, "https://drive.google.com/drive/folders/...");
                                        field(ui, "Google API key", &mut self.cfg.key, true, "");
                                    }
                                }

                                ui.add_space(16.0);
                                ui.separator();
                                ui.add_space(10.0);
                                field(ui, "LLM API key (optional, for Smart Pick)", &mut self.cfg.llm, true, "");
                                note(ui, "Smart Pick sends only your hardware profile, your goal and the item names and folders.");
                                ui.add_space(16.0);
                                if ui.add_enabled(self.cfg.ready(), primary("Save and load", 170.0, 40.0)).clicked() { load = true; }
                            });
                        });
                        return;
                    }

                    // ----- nothing found yet -----
                    if empty {
                        egui::Frame::none().fill(CARD).stroke(egui::Stroke::new(1.0_f32, LINE)).rounding(16.0)
                            .inner_margin(22.0).show(ui, |ui| {
                                ui.set_max_width(520.0);
                                ui.label(head("Nothing to show yet", 22.0).color(INK));
                                ui.add_space(4.0);
                                note(ui, &format!("No installers were found in {}.", self.cfg.detail()));
                                note(ui, "Add .exe, .msi, .msix or .zip files there, or attach them to a Release, then reload.");
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    if ui.add_enabled(!busy, primary("Reload", 110.0, 36.0)).clicked() { load = true; }
                                    if self.cfg.source == Source::GitHub && ui.add(ghost("Open repo on GitHub")).clicked() {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(self.cfg.repo_url()));
                                    }
                                    if ui.add(ghost("Settings")).clicked() { self.page = Page::Settings; }
                                });
                            });
                        return;
                    }

                    // ----- installer list -----
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search apps and drivers")
                        .margin(egui::vec2(14.0, 10.0)).desired_width(f32::INFINITY));
                    ui.add_space(10.0);

                    let mut tabs = vec![String::new()];
                    for i in &s.items { if !tabs.contains(&i.category) { tabs.push(i.category.clone()); } }
                    if tabs.len() > 2 {
                        ui.horizontal_wrapped(|ui| {
                            for tab in tabs {
                                let n = s.items.iter().filter(|i| tab.is_empty() || i.category == tab).count();
                                let name = if tab.is_empty() { "Everything" } else { tab.as_str() };
                                if ui.add(pill(&format!("{name}  {n}"), self.tab == tab)).clicked() { self.tab = tab.clone(); }
                            }
                        });
                        ui.add_space(10.0);
                    }

                    let can_pick = !busy && s.hw.is_some() && !self.cfg.llm.trim().is_empty();
                    let why = if self.cfg.llm.trim().is_empty() { "Add an LLM API key in Settings" }
                        else if s.hw.is_none() { "Still detecting your hardware" } else { "Please wait" };
                    egui::Frame::none().fill(CARD).stroke(egui::Stroke::new(1.0_f32, LINE)).rounding(14.0)
                        .inner_margin(10.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.goal).hint_text("Smart Pick goal, e.g. Gaming + Discord")
                                    .char_limit(80).margin(egui::vec2(12.0, 9.0))
                                    .desired_width((ui.available_width() - 210.0).max(120.0)));
                                if ui.add_enabled(can_pick, primary("Smart Pick for This PC", 190.0, 36.0))
                                    .on_disabled_hover_text(why).clicked() { smart = true; }
                            });
                        });

                    let tab = self.tab.clone();
                    let needle = self.search.to_lowercase();
                    let shown: Vec<usize> = s.items.iter().enumerate()
                        .filter(|(_, i)| (tab.is_empty() || i.category == tab) && i.name.to_lowercase().contains(&needle))
                        .map(|(n, _)| n).collect();

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{} items", shown.len())).size(13.0).color(MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (text, on) in [("Select none", false), ("Select all", true)] {
                                if ui.add_enabled(!busy, ghost(text)).clicked() {
                                    for &n in &shown { s.items[n].on = on; }
                                    self.confirm = false;
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if shown.is_empty() {
                        ui.add_space(20.0);
                        note(ui, "Nothing matches your search.");
                        return;
                    }
                    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                        let avail = ui.available_width() - 8.0;
                        let cols = (((avail + GAP) / (MIN_CARD + GAP)).floor() as usize).clamp(1, 3);
                        let w = (avail - GAP * (cols - 1) as f32) / cols as f32;
                        ui.spacing_mut().item_spacing.y = GAP;
                        let mut toggled = false;
                        for chunk in shown.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = GAP;
                                for &n in chunk {
                                    if card(ui, &mut s.items[n], w, busy) { toggled = true; }
                                }
                            });
                        }
                        if toggled { self.confirm = false; }
                    });
                });
        }
        if load { self.load(ctx); }
        if smart { self.confirm = false; self.smart_pick(ctx); }
        if start { self.install(ctx); }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 660.0]).with_min_inner_size([760.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native("All in One", options, Box::new(|cc| {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut fonts = egui::FontDefinitions::default();
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\bahnschrift.ttf") {
            fonts.font_data.insert("bahn".into(), egui::FontData::from_owned(bytes));
            family.insert(0, "bahn".into());
        }
        fonts.families.insert(FontFamily::Name("head".into()), family);
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.all_styles_mut(|st| {
            st.visuals = egui::Visuals::dark();
            st.visuals.panel_fill = BG;
            st.visuals.extreme_bg_color = CARD;
            st.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
            let w = &mut st.visuals.widgets;
            for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active] {
                v.rounding = 10.0.into();
            }
            st.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
            st.spacing.button_padding = egui::vec2(14.0, 8.0);
            st.spacing.item_spacing = egui::vec2(8.0, 8.0);
            st.spacing.icon_width = 20.0;
        });

        let mut app = App {
            cfg: Cfg::load(),
            goal: String::new(),
            state: Default::default(),
            confirm: false,
            tab: String::new(),
            page: Page::Library,
            search: String::new(),
            splash_from: None,
        };
        app.detect(&cc.egui_ctx);
        // GitHub is the default source, so a fresh install connects straight away
        if app.cfg.ready() { app.load(&cc.egui_ctx); } else { app.page = Page::Settings; }
        Ok(Box::new(app))
    }))
}
