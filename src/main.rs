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
struct State { 
    items: Vec<Item>, 
    message: String, 
    busy: bool, 
    loading: bool, 
    total: usize, 
    done: usize, 
    hw: Option<hw::Hardware>,
}

#[derive(Clone, Copy, PartialEq)]
enum Page { Library, Settings }

struct App { 
    cfg: Cfg, 
    goal: String, 
    state: Arc<Mutex<State>>, 
    confirm: bool, 
    tab: String, 
    page: Page, 
    search: String, 
    splash_from: Option<f64>,
    fade_progress: f32, // 0.0 = splash, 1.0 = main UI
    zoom_level: f32, // 1.0 = normal, 0.5 = tiny, 2.0 = large
}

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

// ---------- loading screen with real rotating app icon ----------

// Draw the real All_In_One app icon (4-block grid logo) - rotates as one unit
fn draw_real_app_icon(p: &egui::Painter, center: egui::Pos2, size: f32, angle: f32, lift: f32) {
    let (sin, cos) = angle.sin_cos();
    let half = size * 0.5;
    
    let icon_center = center - egui::vec2(0.0, lift);
    
    // Draw background square rotated as polygon
    let square_corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    let mut rotated_square: Vec<egui::Pos2> = Vec::new();
    for (dx, dy) in square_corners {
        let rotated_x = dx * cos - dy * sin;
        let rotated_y = dx * sin + dy * cos;
        rotated_square.push(icon_center + egui::vec2(rotated_x, rotated_y));
    }
    p.add(egui::Shape::convex_polygon(rotated_square, ACCENT, egui::Stroke::NONE));
    
    // Four blocks - all rotated together
    let block_size = size * 0.28;
    let positions = [
        (-half * 0.5, -half * 0.5),  // Top-left
        (half * 0.5, -half * 0.5),   // Top-right
        (-half * 0.5, half * 0.5),   // Bottom-left
        (half * 0.5, half * 0.5),    // Bottom-right
    ];
    
    for (dx, dy) in positions {
        let rotated_x = dx * cos - dy * sin;
        let rotated_y = dx * sin + dy * cos;
        let block_center = icon_center + egui::vec2(rotated_x, rotated_y);
        
        // Rotate block corners
        let bh = block_size * 0.5;
        let block_corners = [(-bh, -bh), (bh, -bh), (bh, bh), (-bh, bh)];
        let mut rotated_block: Vec<egui::Pos2> = Vec::new();
        for (bdx, bdy) in block_corners {
            let rot_bx = bdx * cos - bdy * sin;
            let rot_by = bdx * sin + bdy * cos;
            rotated_block.push(block_center + egui::vec2(rot_bx, rot_by));
        }
        p.add(egui::Shape::convex_polygon(rotated_block, DARK, egui::Stroke::NONE));
    }
}

// Rotating real app icon with smooth motion blur
fn rotating_icon(p: &egui::Painter, center: egui::Pos2, t: f32, size: f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
    };
    
    let u = (t / 0.8).rem_euclid(1.0) / 0.9;
    let past = 0.42;
    let angle = if u < 0.6 {
        smooth(u / 0.6) * (FRAC_PI_2 + past)
    } else {
        FRAC_PI_2 + past * (1.0 - smooth((u - 0.6) / 0.4))
    };
    
    let lift = (smooth(u / 0.6) * PI).sin() * 20.0;
    
    // Motion blur trail
    for k in (1..=12).rev() {
        let trail_t = t - k as f32 * 0.008;
        let trail_u = (trail_t / 0.8).rem_euclid(1.0) / 0.9;
        let trail_angle = if trail_u < 0.6 {
            smooth(trail_u / 0.6) * (FRAC_PI_2 + past)
        } else {
            FRAC_PI_2 + past * (1.0 - smooth((trail_u - 0.6) / 0.4))
        };
        let trail_lift = (smooth(trail_u / 0.6) * PI).sin() * 20.0;
        
        let alpha = 0.12 * (1.0 - k as f32 / 13.0);
        // Draw faded trail with transparency
        let faded_center = center + egui::vec2(0.0, 0.0);
        draw_real_app_icon_alpha(p, faded_center, size, trail_angle, trail_lift, alpha);
    }
    
    // Main icon (full brightness)
    draw_real_app_icon(p, center, size, angle, lift);
}

// Helper to draw icon with alpha for motion blur
fn draw_real_app_icon_alpha(p: &egui::Painter, center: egui::Pos2, size: f32, angle: f32, lift: f32, alpha: f32) {
    let (sin, cos) = angle.sin_cos();
    let half = size * 0.5;
    let icon_center = center - egui::vec2(0.0, lift);
    
    // Background square with alpha
    let square_corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    let mut rotated_square: Vec<egui::Pos2> = Vec::new();
    for (dx, dy) in square_corners {
        let rotated_x = dx * cos - dy * sin;
        let rotated_y = dx * sin + dy * cos;
        rotated_square.push(icon_center + egui::vec2(rotated_x, rotated_y));
    }
    p.add(egui::Shape::convex_polygon(rotated_square, ACCENT.gamma_multiply(alpha), egui::Stroke::NONE));
    
    let block_size = size * 0.28;
    let positions = [
        (-half * 0.5, -half * 0.5),
        (half * 0.5, -half * 0.5),
        (-half * 0.5, half * 0.5),
        (half * 0.5, half * 0.5),
    ];
    
    for (dx, dy) in positions {
        let rotated_x = dx * cos - dy * sin;
        let rotated_y = dx * sin + dy * cos;
        let block_center = icon_center + egui::vec2(rotated_x, rotated_y);
        
        let bh = block_size * 0.5;
        let block_corners = [(-bh, -bh), (bh, -bh), (bh, bh), (-bh, bh)];
        let mut rotated_block: Vec<egui::Pos2> = Vec::new();
        for (bdx, bdy) in block_corners {
            let rot_bx = bdx * cos - bdy * sin;
            let rot_by = bdx * sin + bdy * cos;
            rotated_block.push(block_center + egui::vec2(rot_bx, rot_by));
        }
        p.add(egui::Shape::convex_polygon(rotated_block, DARK.gamma_multiply(alpha), egui::Stroke::NONE));
    }
}

fn splash(ui: &mut egui::Ui, title: &str) {
    let t = ui.input(|i| i.time) as f32;
    let center = ui.max_rect().center() - egui::vec2(0.0, 30.0);
    let p = ui.painter();

    // Large rotating app icon with motion blur (no dots)
    rotating_icon(p, center, t, 100.0);

    // Title and tips below icon
    p.text(center + egui::vec2(0.0, 90.0), egui::Align2::CENTER_CENTER, title, egui::FontId::proportional(18.0), INK);
    
    let tips = [
        "Drivers are installed first.",
        "Click a card to select or skip it.",
        "Your installers come from GitHub by default.",
        "Keep your Wi-Fi driver on the USB stick.",
    ];
    let tip = tips[(t / 3.0) as usize % tips.len()];
    p.text(center + egui::vec2(0.0, 118.0), egui::Align2::CENTER_CENTER, tip, egui::FontId::proportional(13.0), MUTED);
    ui.ctx().request_repaint();
}

// ---------- small building blocks ----------

fn primary(text: &str, w: f32, h: f32) -> impl egui::Widget {
    egui::Button::new(RichText::new(text).size(12.5).color(DARK).strong())
        .fill(ACCENT).rounding(18.0).min_size(egui::vec2(w, h))
}

fn ghost(text: &str) -> impl egui::Widget {
    egui::Button::new(RichText::new(text).size(11.5).color(INK))
        .fill(CARD).stroke(egui::Stroke::new(1.0_f32, LINE)).rounding(18.0).min_size(egui::vec2(0.0, 28.0))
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

// Draw real-looking app icons using shapes (better than emoji)
fn draw_app_icon(p: &egui::Painter, rect: egui::Rect, name: &str, is_driver: bool) {
    let center = rect.center();
    let size = rect.width();
    let lower = name.to_lowercase();
    
    if is_driver {
        // Wrench icon
        let color = Color32::from_rgb(20, 140, 124);
        p.rect_filled(rect, size * 0.25, color);
        // Draw wrench shape
        let s = size * 0.4;
        p.line_segment(
            [center + egui::vec2(-s*0.3, -s*0.3), center + egui::vec2(s*0.3, s*0.3)],
            egui::Stroke::new(size * 0.15, Color32::WHITE)
        );
        p.circle_filled(center + egui::vec2(-s*0.3, -s*0.3), size * 0.12, Color32::WHITE);
        p.circle_filled(center + egui::vec2(s*0.3, s*0.3), size * 0.12, Color32::WHITE);
        return;
    }
    
    // Firefox
    if lower.contains("firefox") {
        let orange = Color32::from_rgb(255, 149, 0);
        let yellow = Color32::from_rgb(255, 200, 50);
        p.circle_filled(center, size * 0.5, orange);
        p.circle_filled(center + egui::vec2(size*0.1, -size*0.1), size * 0.35, yellow);
        p.circle_filled(center + egui::vec2(-size*0.15, size*0.1), size * 0.25, Color32::from_rgb(200, 100, 0));
        return;
    }
    
    // Chrome
    if lower.contains("chrome") {
        let blue = Color32::from_rgb(66, 133, 244);
        let red = Color32::from_rgb(234, 67, 53);
        let yellow = Color32::from_rgb(251, 188, 5);
        let green = Color32::from_rgb(52, 168, 83);
        
        p.circle_filled(center, size * 0.5, Color32::WHITE);
        // Three colored segments
        p.circle_filled(center + egui::vec2(0.0, -size*0.2), size * 0.2, blue);
        p.circle_filled(center + egui::vec2(-size*0.17, size*0.1), size * 0.2, red);
        p.circle_filled(center + egui::vec2(size*0.17, size*0.1), size * 0.2, yellow);
        p.circle_filled(center, size * 0.25, blue);
        return;
    }
    
    // Discord
    if lower.contains("discord") {
        let discord_blue = Color32::from_rgb(88, 101, 242);
        p.rect_filled(rect, size * 0.25, discord_blue);
        // Controller shape
        p.circle_filled(center + egui::vec2(-size*0.15, -size*0.05), size * 0.1, Color32::WHITE);
        p.circle_filled(center + egui::vec2(size*0.15, -size*0.05), size * 0.1, Color32::WHITE);
        // Smile
        let mouth_y = size * 0.15;
        p.line_segment(
            [center + egui::vec2(-size*0.2, mouth_y), center + egui::vec2(size*0.2, mouth_y)],
            egui::Stroke::new(size * 0.08, Color32::WHITE)
        );
        return;
    }
    
    // Steam
    if lower.contains("steam") {
        let steam_dark = Color32::from_rgb(23, 26, 33);
        let steam_blue = Color32::from_rgb(102, 192, 244);
        p.rect_filled(rect, size * 0.2, steam_dark);
        // Gear wheel
        p.circle_filled(center, size * 0.35, steam_blue);
        p.circle_filled(center, size * 0.2, steam_dark);
        // Connecting arm
        p.line_segment(
            [center, center + egui::vec2(size*0.25, size*0.25)],
            egui::Stroke::new(size * 0.1, steam_blue)
        );
        p.circle_filled(center + egui::vec2(size*0.25, size*0.25), size * 0.12, steam_blue);
        return;
    }
    
    // Git
    if lower.contains("git") {
        let git_orange = Color32::from_rgb(240, 80, 50);
        p.rect_filled(rect, size * 0.2, git_orange);
        // Diamond shape
        let points = vec![
            center + egui::vec2(0.0, -size*0.3),
            center + egui::vec2(size*0.3, 0.0),
            center + egui::vec2(0.0, size*0.3),
            center + egui::vec2(-size*0.3, 0.0),
        ];
        p.add(egui::Shape::convex_polygon(points, Color32::WHITE, egui::Stroke::NONE));
        return;
    }
    
    // VS Code
    if lower.contains("vscode") || lower.contains("code") {
        let vscode_blue = Color32::from_rgb(0, 122, 204);
        p.rect_filled(rect, size * 0.15, vscode_blue);
        // VS Code chevron
        let s = size * 0.35;
        let points = vec![
            center + egui::vec2(-s*0.3, -s),
            center + egui::vec2(s*0.5, 0.0),
            center + egui::vec2(-s*0.3, s),
            center + egui::vec2(0.0, s*0.6),
            center + egui::vec2(s*0.3, 0.0),
            center + egui::vec2(0.0, -s*0.6),
        ];
        p.add(egui::Shape::convex_polygon(points, Color32::WHITE, egui::Stroke::NONE));
        return;
    }
    
    // Python
    if lower.contains("python") {
        let py_blue = Color32::from_rgb(55, 118, 171);
        let py_yellow = Color32::from_rgb(255, 212, 59);
        p.rect_filled(rect, size * 0.2, Color32::WHITE);
        // Two snakes
        p.circle_filled(center + egui::vec2(-size*0.12, -size*0.12), size * 0.18, py_blue);
        p.circle_filled(center + egui::vec2(size*0.12, size*0.12), size * 0.18, py_yellow);
        return;
    }
    
    // Roblox
    if lower.contains("roblox") {
        let roblox_red = Color32::from_rgb(228, 20, 50);
        p.rect_filled(rect, size * 0.15, roblox_red);
        // Tilted square
        let s = size * 0.3;
        let angle = 0.3_f32;
        let points = vec![
            center + egui::vec2(-s * angle.cos(), -s * angle.sin()),
            center + egui::vec2(s * angle.sin(), -s * angle.cos()),
            center + egui::vec2(s * angle.cos(), s * angle.sin()),
            center + egui::vec2(-s * angle.sin(), s * angle.cos()),
        ];
        p.add(egui::Shape::convex_polygon(points, Color32::WHITE, egui::Stroke::NONE));
        return;
    }
    
    // 7-Zip
    if lower.contains("7zip") || lower.contains("7-zip") {
        let zip_blue = Color32::from_rgb(0, 112, 192);
        p.rect_filled(rect, size * 0.2, zip_blue);
        // "7" shape
        p.text(center, egui::Align2::CENTER_CENTER, "7", 
            egui::FontId::proportional(size * 0.6), Color32::WHITE);
        return;
    }
    
    // OBS
    if lower.contains("obs") {
        let obs_dark = Color32::from_rgb(48, 51, 56);
        p.rect_filled(rect, size * 0.2, obs_dark);
        // Camera/circle
        p.circle_filled(center, size * 0.35, Color32::WHITE);
        p.circle_stroke(center, size * 0.25, egui::Stroke::new(size * 0.08, obs_dark));
        return;
    }
    
    // VLC
    if lower.contains("vlc") {
        let vlc_orange = Color32::from_rgb(255, 140, 0);
        p.rect_filled(rect, size * 0.2, vlc_orange);
        // Traffic cone
        let cone_points = vec![
            center + egui::vec2(0.0, -size*0.35),
            center + egui::vec2(size*0.25, size*0.2),
            center + egui::vec2(-size*0.25, size*0.2),
        ];
        p.add(egui::Shape::convex_polygon(cone_points, Color32::WHITE, egui::Stroke::NONE));
        // Base
        p.rect_filled(
            egui::Rect::from_center_size(center + egui::vec2(0.0, size*0.3), egui::vec2(size*0.6, size*0.15)),
            size * 0.05,
            Color32::WHITE
        );
        return;
    }
    
    // Default - generic app icon
    let (emoji, color) = get_app_icon(name, is_driver);
    p.rect_filled(rect, size * 0.25, color);
    p.text(center, egui::Align2::CENTER_CENTER, emoji, 
        egui::FontId::proportional(size * 0.55), Color32::WHITE);
}
fn get_app_icon(name: &str, is_driver: bool) -> (&'static str, Color32) {
    if is_driver {
        return ("🔧", Color32::from_rgb(20, 140, 124));
    }
    
    let lower = name.to_lowercase();
    
    // Browsers
    if lower.contains("firefox") { return ("🦊", Color32::from_rgb(255, 149, 0)); }
    if lower.contains("chrome") { return ("🌐", Color32::from_rgb(66, 133, 244)); }
    if lower.contains("edge") { return ("🌊", Color32::from_rgb(0, 120, 215)); }
    if lower.contains("brave") { return ("🦁", Color32::from_rgb(251, 85, 46)); }
    
    // Communication
    if lower.contains("discord") { return ("💬", Color32::from_rgb(88, 101, 242)); }
    if lower.contains("slack") { return ("💼", Color32::from_rgb(74, 21, 75)); }
    if lower.contains("zoom") { return ("📹", Color32::from_rgb(45, 140, 255)); }
    if lower.contains("teams") { return ("👥", Color32::from_rgb(80, 70, 229)); }
    
    // Development
    if lower.contains("git") { return ("📦", Color32::from_rgb(240, 80, 50)); }
    if lower.contains("vscode") || lower.contains("code") { return ("💻", Color32::from_rgb(0, 122, 204)); }
    if lower.contains("python") { return ("🐍", Color32::from_rgb(55, 118, 171)); }
    if lower.contains("node") { return ("🟢", Color32::from_rgb(104, 160, 78)); }
    if lower.contains("dotnet") || lower.contains(".net") { return ("⚙️", Color32::from_rgb(93, 68, 185)); }
    if lower.contains("java") { return ("☕", Color32::from_rgb(237, 90, 36)); }
    if lower.contains("docker") { return ("🐋", Color32::from_rgb(32, 139, 234)); }
    if lower.contains("claude") { return ("🤖", Color32::from_rgb(217, 115, 68)); }
    if lower.contains("blockbench") { return ("🎨", Color32::from_rgb(247, 174, 15)); }
    
    // Gaming
    if lower.contains("steam") { return ("🎮", Color32::from_rgb(23, 26, 33)); }
    if lower.contains("epic") { return ("🎯", Color32::from_rgb(18, 18, 18)); }
    if lower.contains("roblox") { return ("🎪", Color32::from_rgb(228, 20, 50)); }
    if lower.contains("minecraft") || lower.contains("modrinth") { return ("⛏️", Color32::from_rgb(94, 168, 0)); }
    if lower.contains("gog") { return ("🎲", Color32::from_rgb(135, 95, 215)); }
    
    // Media
    if lower.contains("vlc") { return ("🎥", Color32::from_rgb(255, 140, 0)); }
    if lower.contains("spotify") { return ("🎵", Color32::from_rgb(30, 215, 96)); }
    if lower.contains("obs") { return ("📹", Color32::from_rgb(48, 51, 56)); }
    if lower.contains("audacity") { return ("🎙️", Color32::from_rgb(0, 83, 158)); }
    if lower.contains("gimp") { return ("🖌️", Color32::from_rgb(90, 83, 76)); }
    if lower.contains("photoshop") { return ("🎨", Color32::from_rgb(0, 112, 221)); }
    
    // Utilities
    if lower.contains("7zip") || lower.contains("7-zip") { return ("📦", Color32::from_rgb(0, 112, 192)); }
    if lower.contains("winrar") { return ("📚", Color32::from_rgb(0, 83, 183)); }
    if lower.contains("notepad++") { return ("📝", Color32::from_rgb(144, 190, 90)); }
    if lower.contains("qbittorrent") { return ("⬇️", Color32::from_rgb(50, 100, 255)); }
    if lower.contains("winscp") { return ("📂", Color32::from_rgb(255, 180, 0)); }
    if lower.contains("putty") { return ("⌨️", Color32::from_rgb(50, 50, 50)); }
    if lower.contains("crystal") { return ("💎", Color32::from_rgb(50, 150, 220)); }
    if lower.contains("clicker") { return ("👆", Color32::from_rgb(255, 100, 100)); }
    if lower.contains("windhawk") { return ("🪝", Color32::from_rgb(80, 160, 240)); }
    if lower.contains("shark") || lower.contains("aula") { return ("🖱️", Color32::from_rgb(220, 50, 80)); }
    
    // Default
    ("📄", Color32::from_rgb(112, 84, 214))
}

// ---------- item card with real app icons ----------

fn card(ui: &mut egui::Ui, item: &mut Item, w: f32, busy: bool, zoom: f32) -> bool {
    let on = item.on;
    let card_width = (w * zoom).max(120.0);
    let icon_size = (28.0 * zoom).max(20.0);
    let text_size = (13.0 * zoom).max(10.0);
    let info_size = (10.5 * zoom).max(8.0);
    
    let frame = egui::Frame::none().fill(if on { PICKED } else { CARD })
        .stroke(egui::Stroke::new(1.0_f32, if on { ACCENT } else { LINE }))
        .rounding(12.0 * zoom).inner_margin(10.0 * zoom).show(ui, |ui| {
            ui.set_width(card_width - 22.0 * zoom);
            ui.set_min_height(50.0 * zoom);
            let (name, ext) = item.name.rsplit_once('.').unwrap_or((&item.name, ""));
            let driver = ext.eq_ignore_ascii_case("zip") || item.category.eq_ignore_ascii_case("drivers");
            ui.horizontal(|ui| {
                // Real app icon drawn with shapes
                let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(icon_size, icon_size), egui::Sense::hover());
                draw_app_icon(ui.painter(), icon_rect, name, driver);
                
                ui.add_space(3.0 * zoom);
                ui.allocate_ui(egui::vec2((ui.available_width() - icon_size).max(60.0), icon_size), |ui| ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(name).size(text_size).color(INK)).truncate());
                    let size_mb = item.size as f64 / 1_048_576.0;
                    let info = if driver { 
                        format!("Driver · {:.1} MB", size_mb)
                    } else {
                        format!("{:.1} MB", size_mb)
                    };
                    ui.label(RichText::new(info).size(info_size).color(MUTED));
                }));
            });
            ui.add_space(4.0 * zoom);
            let percent = item.status.strip_prefix("Downloading ")
                .and_then(|p| p.trim_end_matches('%').parse::<f32>().ok());
            if let Some(p) = percent {
                ui.add(egui::ProgressBar::new(p / 100.0).desired_width(ui.available_width()).desired_height(4.0 * zoom).fill(ACCENT));
            } else if !item.status.is_empty() {
                let color = match item.status.as_str() {
                    "Installed" | "Nothing to update" => GREEN,
                    "Installing" | "Opened" => ACCENT,
                    "Restart needed" => AMBER,
                    _ => RED,
                };
                ui.add(egui::Label::new(RichText::new(&item.status).size(11.0 * zoom).color(color)).truncate())
                    .on_hover_text(&item.status);
            } else if !item.reason.is_empty() {
                egui::Frame::none().fill(ACCENT.gamma_multiply(0.18)).rounding(6.0 * zoom)
                    .inner_margin(egui::vec2(6.0 * zoom, 2.0 * zoom)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&item.reason).size(10.0 * zoom).color(ACCENT)).truncate());
                    });
            }
        });

    // Smaller selection mark (scaled with zoom)
    let rect = frame.response.rect;
    let mark_size = 9.0 * zoom;
    let (c, p) = (rect.right_top() + egui::vec2(-20.0 * zoom, 20.0 * zoom), ui.painter());
    if on {
        p.circle_filled(c, mark_size, ACCENT);
        let dark = egui::Stroke::new(1.8_f32 * zoom, DARK);
        p.line_segment([c + egui::vec2(-4.0 * zoom, 0.0), c + egui::vec2(-1.2 * zoom, 3.2 * zoom)], dark);
        p.line_segment([c + egui::vec2(-1.2 * zoom, 3.2 * zoom), c + egui::vec2(4.5 * zoom, -2.8 * zoom)], dark);
    } else {
        p.circle_stroke(c, mark_size, egui::Stroke::new(1.3_f32 * zoom, MUTED));
    }

    let click = frame.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if click.hovered() && !on {
        ui.painter().rect_stroke(rect, 12.0_f32 * zoom, egui::Stroke::new(1.5_f32, ACCENT.gamma_multiply(0.5)));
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
        
        // Show splash, or fade transition
        if loading || now - since < SPLASH_SECONDS {
            let title = if loading { format!("Connecting to {}", self.cfg.short()) } else { "Getting ready".to_string() };
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG)).show(ctx, |ui| splash(ui, &title));
            self.fade_progress = 0.0;
            return;
        }
        
        // Smooth fade transition (0.5 second fade)
        const FADE_DURATION: f64 = 0.5;
        let fade_elapsed = now - since - SPLASH_SECONDS;
        if fade_elapsed < FADE_DURATION {
            self.fade_progress = (fade_elapsed / FADE_DURATION) as f32;
            ctx.request_repaint(); // Keep animating during fade
        } else {
            self.fade_progress = 1.0;
        }
        
        // Apply fade to all UI elements
        let fade_alpha = self.fade_progress;
        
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
                .frame(egui::Frame::none().fill(SIDE.gamma_multiply(fade_alpha)).inner_margin(egui::vec2(14.0, 18.0)))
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
                    .frame(egui::Frame::none().fill(SIDE.gamma_multiply(fade_alpha)).inner_margin(egui::vec2(24.0, 14.0)))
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
                .frame(egui::Frame::none().fill(BG.gamma_multiply(fade_alpha.max(0.3))).inner_margin(egui::vec2(28.0, 22.0)))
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
                            // Zoom controls
                            ui.label(RichText::new(format!("{}%", (self.zoom_level * 100.0) as i32)).size(11.0).color(MUTED));
                            if ui.add_enabled(self.zoom_level < 2.0, egui::Button::new("🔍+").min_size(egui::vec2(32.0, 24.0)))
                                .on_hover_text("Zoom in").clicked() {
                                self.zoom_level = (self.zoom_level + 0.25).min(2.0);
                            }
                            if ui.add_enabled(self.zoom_level > 0.5, egui::Button::new("🔍-").min_size(egui::vec2(32.0, 24.0)))
                                .on_hover_text("Zoom out").clicked() {
                                self.zoom_level = (self.zoom_level - 0.25).max(0.5);
                            }
                            if ui.add(egui::Button::new("100%").min_size(egui::vec2(42.0, 24.0)))
                                .on_hover_text("Reset zoom").clicked() {
                                self.zoom_level = 1.0;
                            }
                            ui.separator();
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
                        let min_card_scaled = MIN_CARD * self.zoom_level;
                        let cols = (((avail + GAP) / (min_card_scaled + GAP)).floor() as usize).clamp(1, 8);
                        let w = (avail - GAP * (cols - 1) as f32) / cols as f32;
                        ui.spacing_mut().item_spacing.y = GAP * self.zoom_level;
                        let mut toggled = false;
                        for chunk in shown.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = GAP * self.zoom_level;
                                for &n in chunk {
                                    if card(ui, &mut s.items[n], w, busy, self.zoom_level) { toggled = true; }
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
            fade_progress: 0.0,
            zoom_level: 1.0,
        };
        app.detect(&cc.egui_ctx);
        // GitHub is the default source, so a fresh install connects straight away
        if app.cfg.ready() { app.load(&cc.egui_ctx); } else { app.page = Page::Settings; }
        Ok(Box::new(app))
    }))
}
