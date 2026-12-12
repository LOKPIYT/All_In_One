#![windows_subsystem = "windows"]
mod ai;
mod drive;
mod github;
mod hw;
mod install;
mod source;

use eframe::egui::{self, vec2, Align2, Color32, FontFamily, FontId, Margin, RichText, Sense, Stroke};
use source::{Item, Settings, Source};
use std::{collections::HashSet, fs, sync::{Arc, Mutex}, thread};

// Shortest time the loading screen stays visible, in seconds
const SPLASH_SECONDS: f64 = 1.4;

// Palette: layered surfaces instead of outlines, one accent
const BG: Color32 = Color32::from_rgb(13, 15, 21);
const SIDE: Color32 = Color32::from_rgb(18, 20, 28);
const SURFACE: Color32 = Color32::from_rgb(24, 27, 37);
const RAISED: Color32 = Color32::from_rgb(33, 37, 50);
const HOVER: Color32 = Color32::from_rgb(40, 45, 60);
const PICKED: Color32 = Color32::from_rgb(29, 38, 70);
const PICKED_HOVER: Color32 = Color32::from_rgb(34, 45, 82);
const ACCENT: Color32 = Color32::from_rgb(98, 128, 255);
const ACCENT_SOFT: Color32 = Color32::from_rgb(30, 38, 72);
const INK: Color32 = Color32::from_rgb(237, 240, 248);
const SOFT: Color32 = Color32::from_rgb(186, 192, 212);
const MUTED: Color32 = Color32::from_rgb(122, 130, 154);
const GOOD: Color32 = Color32::from_rgb(86, 212, 148);
const WARN: Color32 = Color32::from_rgb(255, 184, 92);
const BAD: Color32 = Color32::from_rgb(255, 122, 114);
const DANGER: Color32 = Color32::from_rgb(214, 78, 78);

#[derive(Default)]
struct State { 
    items: Vec<Item>, 
    message: String, 
    failed: bool, 
    busy: bool, 
    loading: bool, 
    total: usize, 
    done: usize, 
    hw: Option<hw::Hardware>,
    cancel_install: Arc<Mutex<bool>>,
}

#[derive(PartialEq)]
enum Page { Library, Settings }

struct App {
    settings: Settings, // what the Settings page is editing
    active: Settings,   // what the library was loaded from
    goal: String,
    state: Arc<Mutex<State>>,
    confirm: bool,
    tab: String,
    page: Page,
    search: String,
    splash_from: Option<f64>,
}

fn head(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("head".into()))
}

impl App {
    fn load(&mut self, ctx: &egui::Context) {
        let settings = self.settings.clone();
        self.active = settings.clone();
        let (state, ctx) = (self.state.clone(), ctx.clone());
        self.confirm = false;
        self.tab.clear();
        self.page = Page::Library;
        self.splash_from = None;
        { let mut s = state.lock().unwrap(); s.busy = true; s.loading = true; s.message.clear(); s.failed = false; }
        thread::spawn(move || {
            let saved = settings.save();
            let result = settings.list();
            let mut s = state.lock().unwrap();
            s.loading = false;
            s.busy = false;
            match result {
                Ok(mut items) => {
                    // Drivers first, then by folder name, then by file name
                    items.sort_by_key(|i| (!i.category.eq_ignore_ascii_case("drivers"), i.category.to_lowercase(), i.name.to_lowercase()));
                    s.message = match (items.is_empty(), saved) {
                        (true, _) => { s.failed = true; "Connected, but no .exe, .msi, .msix or .zip files were found.".into() }
                        (false, Err(e)) => format!("Loaded, but settings were not saved: {e}"),
                        (false, Ok(())) => String::new(),
                    };
                    s.items = items;
                }
                Err(e) => { s.failed = true; s.items.clear(); s.message = format!("Could not connect: {e}"); }
            }
            ctx.request_repaint();
        });
    }

    fn install(&self, ctx: &egui::Context) {
        let (settings, state, ctx) = (self.active.clone(), self.state.clone(), ctx.clone());
        state.lock().unwrap().busy = true;
        thread::spawn(move || {
            let queue: Vec<(usize, Item)> = state.lock().unwrap().items.iter().cloned()
                .enumerate().filter(|(_, i)| i.on).collect();
            { 
                let mut s = state.lock().unwrap(); 
                s.total = queue.len(); 
                s.done = 0; 
                s.failed = false; 
                *s.cancel_install.lock().unwrap() = false;
                if settings.restore_point {
                    s.message = "Creating a restore point...".into();
                } else {
                    s.message = "Starting installation...".into();
                }
            }
            ctx.request_repaint();
            let note = match install::restore_point(settings.restore_point) {
                Ok(()) => String::new(),
                Err(e) => format!("No restore point created ({e})"),
            };
            state.lock().unwrap().message = if note.is_empty() { "Installing...".into() } else { format!("Installing... {note}") };
            ctx.request_repaint();
            
            for (n, item) in queue {
                // Check for cancellation
                if *state.lock().unwrap().cancel_install.lock().unwrap() {
                    state.lock().unwrap().message = "Installation cancelled by user.".into();
                    state.lock().unwrap().failed = true;
                    break;
                }
                
                let set = |text: String| { state.lock().unwrap().items[n].status = text; ctx.request_repaint(); };
                let result = source::download(&settings, &item, |p| set(format!("Downloading {p}%")))
                    .and_then(|path| { set("Installing".into()); install::run(&path) });
                set(result.unwrap_or_else(|e| format!("Failed: {e}")));
                state.lock().unwrap().done += 1;
                ctx.request_repaint();
            }
            let mut s = state.lock().unwrap();
            if !*s.cancel_install.lock().unwrap() {
                s.busy = false;
                s.message = if note.is_empty() { "All done.".into() } else { format!("All done. {note}") };
            } else {
                s.busy = false;
            }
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
}

// ---------- loading screen ----------

fn splash(ui: &mut egui::Ui, title: &str) {
    let t = ui.input(|i| i.time) as f32;
    let center = ui.max_rect().center() - vec2(0.0, 40.0);
    let p = ui.painter();

    // Bouncy rotation animation - spins fast, overshoots, bounces back
    let cycle_duration = 1.5; // seconds per cycle
    let cycle_progress = (t / cycle_duration).fract();
    
    // Smooth easing function with overshoot and bounce
    let angle = if cycle_progress < 0.4 {
        // Fast spin forward (0 to 1.3 rotations)
        let progress = cycle_progress / 0.4;
        let eased = progress * progress * (3.0 - 2.0 * progress); // Smooth acceleration
        eased * std::f32::consts::TAU * 1.3 // 1.3 full rotations (overshoot)
    } else if cycle_progress < 0.7 {
        // Bounce back
        let progress = (cycle_progress - 0.4) / 0.3;
        let bounce = (progress * std::f32::consts::PI).sin(); // Sine wave for bounce
        std::f32::consts::TAU * (1.3 - bounce * 0.3) // Oscillate back
    } else {
        // Settle to full rotation
        let progress = (cycle_progress - 0.7) / 0.3;
        let eased = 1.0 - (1.0 - progress) * (1.0 - progress);
        std::f32::consts::TAU * (1.0 + (1.0 - eased) * 0.05) // Gentle settle
    };
    
    let size = 80.0;
    
    // Soft glow under the icon
    for r in (1..=6).rev() {
        p.circle_filled(center + vec2(0.0, 4.0), size/2.0 + r as f32 * 10.0, ACCENT.gamma_multiply(0.012 * (7 - r) as f32));
    }
    
    // Motion blur effect - draw faded copies
    for k in (1..=8).rev() {
        let alpha = 0.12 * (1.0 - k as f32 / 9.0);
        let past_angle = angle - k as f32 * 0.03;
        draw_rotated_icon(p, center, size, past_angle, ACCENT.gamma_multiply(alpha), alpha, 15.0); // Rounded corners
    }
    
    // Main icon at current rotation with smooth rounded corners
    draw_rotated_icon(p, center, size, angle, ACCENT, 1.0, 15.0);

    // Loading dots
    for i in 0..3 {
        let wave = ((t * 8.0 - i as f32 * 0.8).sin() + 1.0) / 2.0;
        let pos = center + vec2((i as f32 - 1.0) * 18.0, 66.0);
        p.circle_filled(pos, 3.0 + wave * 2.5, INK.gamma_multiply(0.3 + wave * 0.7));
    }

    let tips = [
        "Drivers are installed first.",
        "Click a card to select or skip it.",
        "Keep your Wi-Fi driver on the USB stick.",
        "Folders in the repository become categories.",
    ];
    let tip = tips[(t / 3.0) as usize % tips.len()];
    p.text(center + vec2(0.0, 106.0), Align2::CENTER_CENTER, title, FontId::new(19.0, FontFamily::Name("head".into())), INK);
    p.text(center + vec2(0.0, 134.0), Align2::CENTER_CENTER, tip, FontId::proportional(13.0), MUTED);
    ui.ctx().request_repaint();
}

// Helper function to draw the icon at a specific rotation with rounded corners
fn draw_rotated_icon(p: &egui::Painter, center: egui::Pos2, size: f32, angle: f32, bg_color: Color32, alpha: f32, rounding: f32) {
    let (sin, cos) = angle.sin_cos();
    
    // Transform a point by rotation around center
    let rotate = |offset: egui::Vec2| -> egui::Pos2 {
        let x = offset.x * cos - offset.y * sin;
        let y = offset.x * sin + offset.y * cos;
        center + vec2(x, y)
    };
    
    // Draw background square (rotated) with rounded corners
    let half = size / 2.0;
    let corners = [
        rotate(vec2(-half, -half)),
        rotate(vec2(half, -half)),
        rotate(vec2(half, half)),
        rotate(vec2(-half, half)),
    ];
    
    // Create rounded rectangle using path
    let _rect_center = center;
    let _rect = egui::Rect::from_center_size(_rect_center, vec2(size, size));
    
    // Use painter's rect with rounding (need to handle rotation differently)
    // For rotated rounded rect, we'll use a mesh
    use egui::epaint::PathShape;
    let mut path = Vec::new();
    
    // Create rounded corners manually
    let corner_segments = 8;
    let corner_radius = rounding;
    
    for corner_idx in 0..4 {
        let corner_angle = corner_idx as f32 * std::f32::consts::FRAC_PI_2;
        
        // Corner position in local space
        let corner_offset = vec2(
            if corner_idx == 0 || corner_idx == 3 { half - corner_radius } else { -half + corner_radius },
            if corner_idx < 2 { -half + corner_radius } else { half - corner_radius }
        );
        
        // Add arc for rounded corner
        for seg in 0..=corner_segments {
            let seg_angle = corner_angle + (seg as f32 / corner_segments as f32) * std::f32::consts::FRAC_PI_2;
            let arc_offset = vec2(seg_angle.cos(), seg_angle.sin()) * corner_radius;
            let point_offset = corner_offset + arc_offset;
            path.push(rotate(point_offset));
        }
    }
    
    p.add(PathShape::convex_polygon(path, bg_color, Stroke::NONE));
    
    // White squares positions (relative to icon center)
    let square_offset = size / 10.0;
    let big_square = size / 5.0;
    let small_square = size / 7.0;
    let inner_rounding = rounding * 0.4; // Proportional rounding for inner squares
    
    // Draw big square (top-left)
    draw_rotated_rounded_rect(p, rotate(vec2(-square_offset, -square_offset)), big_square, angle, Color32::WHITE.gamma_multiply(alpha), inner_rounding);
    
    // Draw small squares
    draw_rotated_rounded_rect(p, rotate(vec2(square_offset * 1.2, -square_offset)), small_square, angle, Color32::WHITE.gamma_multiply(0.6 * alpha), inner_rounding * 0.8);
    draw_rotated_rounded_rect(p, rotate(vec2(-square_offset, square_offset * 1.2)), small_square, angle, Color32::WHITE.gamma_multiply(0.6 * alpha), inner_rounding * 0.8);
    draw_rotated_rounded_rect(p, rotate(vec2(square_offset * 1.2, square_offset * 1.2)), small_square, angle, Color32::WHITE.gamma_multiply(0.35 * alpha), inner_rounding * 0.8);
}

// Draw a rotated rounded rectangle
fn draw_rotated_rounded_rect(p: &egui::Painter, center: egui::Pos2, size: f32, angle: f32, color: Color32, rounding: f32) {
    let (sin, cos) = angle.sin_cos();
    let half = size / 2.0;
    let corner_segments = 6;
    
    let mut path = Vec::new();
    
    // Create rounded corners
    for corner_idx in 0..4 {
        let corner_angle = corner_idx as f32 * std::f32::consts::FRAC_PI_2;
        
        // Corner position in local space
        let local_corner = vec2(
            if corner_idx == 0 || corner_idx == 3 { half - rounding } else { -half + rounding },
            if corner_idx < 2 { -half + rounding } else { half - rounding }
        );
        
        // Add arc for rounded corner
        for seg in 0..=corner_segments {
            let seg_angle = corner_angle + (seg as f32 / corner_segments as f32) * std::f32::consts::FRAC_PI_2;
            let arc_offset = vec2(seg_angle.cos(), seg_angle.sin()) * rounding;
            let point = local_corner + arc_offset;
            
            // Rotate point
            let rotated = vec2(
                point.x * cos - point.y * sin,
                point.x * sin + point.y * cos
            );
            
            path.push(center + rotated);
        }
    }
    
    p.add(egui::epaint::PathShape::convex_polygon(path, color, Stroke::NONE));
}

// ---------- small widgets ----------

fn brand(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let (tile, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(tile, 11.0, ACCENT);
        p.rect_filled(egui::Rect::from_center_size(tile.center() + vec2(-5.0, -5.0), vec2(11.0, 11.0)), 3.0, Color32::WHITE);
        p.rect_filled(egui::Rect::from_center_size(tile.center() + vec2(6.0, -5.0), vec2(7.0, 7.0)), 2.0, Color32::WHITE.gamma_multiply(0.6));
        p.rect_filled(egui::Rect::from_center_size(tile.center() + vec2(-5.0, 6.0), vec2(7.0, 7.0)), 2.0, Color32::WHITE.gamma_multiply(0.6));
        p.rect_filled(egui::Rect::from_center_size(tile.center() + vec2(6.0, 6.0), vec2(7.0, 7.0)), 2.0, Color32::WHITE.gamma_multiply(0.35));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(head("All in One", 20.0).color(INK));
            ui.label(RichText::new("PC setup").size(12.0).color(MUTED));
        });
    });
}

fn section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(11.0).color(MUTED).strong());
    ui.add_space(2.0);
}

fn nav_row(ui: &mut egui::Ui, text: &str, count: Option<usize>, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if active {
        p.rect_filled(rect, 10.0, ACCENT_SOFT);
        p.rect_filled(egui::Rect::from_min_size(rect.left_top() + vec2(0.0, 11.0), vec2(3.0, 16.0)), 2.0, ACCENT);
    } else if resp.hovered() {
        p.rect_filled(rect, 10.0, SURFACE);
    }
    let color = if active { INK } else { SOFT };
    p.text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(14.5), color);
    if let Some(c) = count {
        let text = c.to_string();
        let galley = p.layout_no_wrap(text, FontId::proportional(12.0), if active { INK } else { MUTED });
        let pill = egui::Rect::from_center_size(rect.right_center() - vec2(10.0 + galley.size().x / 2.0 + 6.0, 0.0),
                                                vec2(galley.size().x + 14.0, 20.0));
        p.rect_filled(pill, 10.0, if active { ACCENT.gamma_multiply(0.5) } else { SURFACE });
        p.galley(pill.center() - galley.size() / 2.0, galley, INK);
    }
    resp.clicked()
}

fn primary(text: &str, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).size(14.5).color(Color32::WHITE).strong())
        .fill(fill).rounding(12.0).min_size(vec2(0.0, 40.0))
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, secret: bool) {
    ui.label(RichText::new(label).size(13.0).color(SOFT));
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).password(secret)
        .margin(vec2(12.0, 10.0)).desired_width(f32::INFINITY));
    ui.add_space(10.0);
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none().fill(SURFACE).rounding(18.0).inner_margin(20.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

fn chip(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none().fill(SURFACE).rounding(20.0).inner_margin(vec2(10.0, 4.0)).show(ui, |ui| {
        ui.label(RichText::new(text).size(12.5).color(color));
    });
}

fn banner(ui: &mut egui::Ui, text: &str, failed: bool, busy: bool) {
    let tint = if failed { BAD } else if busy { ACCENT } else { GOOD };
    egui::Frame::none().fill(tint.gamma_multiply(0.12)).rounding(12.0).inner_margin(vec2(14.0, 10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if busy { ui.add(egui::Spinner::new().size(14.0).color(tint)); }
            else {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, tint);
            }
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(INK)).wrap());
        });
    });
    ui.add_space(12.0);
}

fn segmented(ui: &mut egui::Ui, current: &mut Source, enabled: bool) {
    egui::Frame::none().fill(BG).rounding(12.0).inner_margin(4.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let width = ((ui.available_width() - 8.0) / 3.0).max(110.0);
            for (src, label) in [(Source::Default, "Default (GitHub)"), (Source::GitHub, "Custom GitHub"), (Source::Drive, "Google Drive")] {
                let (rect, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
                let on = *current == src;
                let p = ui.painter();
                if on { p.rect_filled(rect, 9.0, RAISED); } else if resp.hovered() && enabled { p.rect_filled(rect, 9.0, SURFACE); }
                p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.5), if on { INK } else { MUTED });
                if enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { *current = src; }
            }
        });
    });
}

fn row(ui: &mut egui::Ui, item: &mut Item, busy: bool) -> bool {
    // Background is painted after the content is laid out, so it can react to hover
    let bg = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::none().inner_margin(egui::Margin::symmetric(14.0, 12.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (name, ext) = item.name.rsplit_once('.').unwrap_or((&item.name, ""));
            let driver = ext.eq_ignore_ascii_case("zip") || item.category.eq_ignore_ascii_case("drivers");
            let (icon_rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            
            // Draw icon with rounded corners
            let tint = if driver { Color32::from_rgb(22, 150, 136) } else { Color32::from_rgb(124, 92, 232) };
            ui.painter().rect_filled(icon_rect, 10.0, tint.gamma_multiply(0.22)); // Rounded corners: 10.0
            let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            ui.painter().text(icon_rect.center(), Align2::CENTER_CENTER, letter, FontId::proportional(19.0), tint.linear_multiply(1.6));
            
            ui.add_space(6.0);
            ui.allocate_ui(vec2((ui.available_width() - 210.0).max(100.0), 40.0), |ui| ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(egui::Label::new(RichText::new(name).size(15.5).color(INK)).truncate());
                let kind = if driver { "Driver" } else { "App" };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{kind}  ·  {}  ·  {:.1} MB", ext.to_uppercase(), item.size as f64 / 1_048_576.0))
                        .size(12.0).color(MUTED));
                    if !item.reason.is_empty() {
                        egui::Frame::none().fill(ACCENT.gamma_multiply(0.2)).rounding(8.0)
                            .inner_margin(vec2(7.0, 1.0)).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(&item.reason).size(11.0)
                                    .color(Color32::from_rgb(176, 194, 255))).truncate());
                            });
                    }
                });
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (mark, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                let (c, p) = (mark.center(), ui.painter());
                if item.on {
                    p.circle_filled(c, 11.0, ACCENT);
                    let white = Stroke::new(2.0_f32, Color32::WHITE);
                    p.line_segment([c + vec2(-5.0, 0.0), c + vec2(-1.5, 4.0)], white);
                    p.line_segment([c + vec2(-1.5, 4.0), c + vec2(5.5, -3.5)], white);
                } else {
                    p.circle_filled(c, 11.0, RAISED);
                }
                ui.add_space(10.0);
                let percent = item.status.strip_prefix("Downloading ")
                    .and_then(|p| p.trim_end_matches('%').parse::<f32>().ok());
                if let Some(p) = percent {
                    ui.add(egui::ProgressBar::new(p / 100.0).desired_width(140.0).desired_height(8.0).fill(ACCENT).rounding(4.0));
                    ui.label(RichText::new(format!("{p:.0}%")).size(12.0).color(SOFT));
                } else if !item.status.is_empty() {
                    let color = match item.status.as_str() {
                        "Installed" | "Nothing to update" => GOOD,
                        "Installing" | "Opened" => ACCENT,
                        "Restart needed" => WARN,
                        _ => BAD,
                    };
                    egui::Frame::none().fill(color.gamma_multiply(0.14)).rounding(10.0).inner_margin(vec2(8.0, 2.0)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&item.status).size(12.0).color(color)).truncate())
                            .on_hover_text(&item.status);
                    });
                }
            });
        });
    }).response;
    let resp = ui.interact(inner.rect, ui.id().with(("card", &item.id)), Sense::click());
    let hovered = resp.hovered() && !busy;
    let fill = match (item.on, hovered) {
        (true, true) => PICKED_HOVER,
        (true, false) => PICKED,
        (false, true) => RAISED,
        (false, false) => SURFACE,
    };
    ui.painter().set(bg, egui::epaint::RectShape::filled(inner.rect, 14.0, fill));
    if !busy && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        item.on = !item.on;
        return true;
    }
    false
}

// ---------- pages ----------

impl App {
    fn settings_page(&mut self, ui: &mut egui::Ui, s: &State, load: &mut bool) {
        let busy = s.busy;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 12.0).min(720.0));
            ui.label(head("Settings", 30.0).color(INK));
            ui.label(RichText::new("Choose where your installers come from.").size(14.0).color(MUTED));
            ui.add_space(18.0);
            if !s.message.is_empty() { banner(ui, &s.message, s.failed, busy); }

            ui.add_enabled_ui(!busy, |ui| {
                card(ui, |ui| {
                    ui.label(head("Source", 19.0).color(INK));
                    ui.add_space(10.0);
                    segmented(ui, &mut self.settings.source, !busy);
                    ui.add_space(16.0);
                    match self.settings.source {
                        Source::Default => {
                            let repo = github::parse(github::DEFAULT_REPO)
                                .map(|r| format!("github.com/{}/{}", r.owner, r.name));
                            match repo {
                                Some(r) => {
                                    ui.label(RichText::new("Installers come from the built-in repository").size(13.5).color(SOFT));
                                    ui.label(RichText::new(r).size(15.0).color(INK).strong());
                                }
                                None => {
                                    ui.label(RichText::new("No built-in repository has been set in this build.").size(13.5).color(WARN));
                                    ui.label(RichText::new("Set DEFAULT_REPO in src/github.rs, or choose Custom GitHub.").size(13.0).color(MUTED));
                                }
                            }
                            ui.add_space(12.0);
                            field(ui, "Access token (optional)", &mut self.settings.token, "Only needed if the repository is private", true);
                            ui.label(RichText::new("Switch to Custom GitHub to use a different repository.").size(12.5).color(MUTED));
                        }
                        Source::GitHub => {
                            field(ui, "Repository", &mut self.settings.repo, "owner/name or https://github.com/owner/name", false);
                            field(ui, "Access token (optional)", &mut self.settings.token, "Only needed for private repositories", true);
                            ui.label(RichText::new("Top-level folders become categories. Assets of the latest release show under Releases.")
                                .size(12.5).color(MUTED));
                        }
                        Source::Drive => {
                            field(ui, "Folder link", &mut self.settings.link, "https://drive.google.com/drive/folders/...", false);
                            field(ui, "Google API key", &mut self.settings.key, "", true);
                        }
                    }
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Smart Pick", 19.0).color(INK));
                    ui.label(RichText::new("Optional. Lets AI pre-select what fits this PC.").size(13.0).color(MUTED));
                    ui.add_space(10.0);
                    
                    ui.label(RichText::new("AI Provider").size(13.0).color(SOFT));
                    ui.horizontal(|ui| {
                        for provider in ai::AIProvider::all() {
                            if ui.selectable_label(self.settings.ai_provider == provider, provider.name()).clicked() {
                                self.settings.ai_provider = provider;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    
                    field(ui, "API Key", &mut self.settings.llm, "Enter your AI API key", true);
                    ui.label(RichText::new("Smart Pick sends only your hardware profile, your goal and the item names and folders.")
                        .size(12.5).color(MUTED));
                });
                ui.add_space(14.0);
                card(ui, |ui| {
                    ui.label(head("Installation Options", 19.0).color(INK));
                    ui.add_space(10.0);
                    
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.settings.restore_point, "");
                        ui.label(RichText::new("Create restore point before installation").size(13.5).color(INK));
                    });
                    ui.label(RichText::new("Windows may limit restore points to once per 24 hours. Requires administrator rights.")
                        .size(12.0).color(MUTED));
                    ui.add_space(10.0);
                    
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.settings.auto_load, "");
                        ui.label(RichText::new("Auto-load installers on startup").size(13.5).color(INK));
                    });
                    ui.label(RichText::new("When enabled, the app will automatically connect and load installers when it starts.")
                        .size(12.0).color(MUTED));
                });
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let ready = self.settings.ready();
                    let text = if s.items.is_empty() { "Connect" } else { "Save and reload" };
                    if ui.add_enabled(ready, primary(text, ACCENT).min_size(vec2(170.0, 42.0)))
                        .on_disabled_hover_text("Fill in the fields above first").clicked() { *load = true; }
                    if !s.items.is_empty() {
                        ui.add_space(6.0);
                        if ui.add(egui::Button::new(RichText::new("← Back to library").size(14.0)).rounding(12.0)
                            .min_size(vec2(0.0, 42.0))).clicked() { self.page = Page::Library; }
                    }
                });
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let state = self.state.clone();
        let (mut load, mut start, mut smart) = (false, false, false);

        // Timed from the first frame on screen, so a slow window start cannot skip it
        let now = ctx.input(|i| i.time);
        let since = *self.splash_from.get_or_insert(now);
        let loading = state.lock().unwrap().loading;
        if loading || now - since < SPLASH_SECONDS {
            let (kind, _) = self.active.label();
            let title = if loading { format!("Connecting to {kind}") } else { "Getting ready".into() };
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG)).show(ctx, |ui| splash(ui, &title));
            return;
        }
        {
            let mut guard = state.lock().unwrap();
            let s = &mut *guard;
            let busy = s.busy;
            
            // Debug: Print state
            eprintln!("DEBUG: items.len() = {}, loading = {}, failed = {}, message = '{}'", 
                     s.items.len(), s.loading, s.failed, s.message);
            
            let on_settings = self.page == Page::Settings || s.items.is_empty();

            egui::SidePanel::left("side").exact_width(232.0).resizable(false).show_separator_line(false)
                .frame(egui::Frame::none().fill(SIDE).inner_margin(Margin::symmetric(14.0, 18.0)))
                .show(ctx, |ui| {
                    ui.add_space(2.0);
                    brand(ui);
                    ui.add_space(26.0);
                    
                    // Always show LIBRARY section
                    section(ui, "LIBRARY");
                    
                    if !s.items.is_empty() {
                        // Show actual categories with counts
                        let mut tabs = vec![String::new()];
                        for i in &s.items { if !tabs.contains(&i.category) { tabs.push(i.category.clone()); } }
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for tab in tabs {
                            let count = s.items.iter().filter(|i| tab.is_empty() || i.category == tab).count();
                            let name = if tab.is_empty() { "Everything" } else { tab.as_str() };
                            if nav_row(ui, name, Some(count), !on_settings && self.tab == tab) {
                                self.tab = tab.clone();
                                self.page = Page::Library;
                            }
                        }
                    } else {
                        // Show placeholder/loading state
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add_enabled(false, egui::Button::new(
                            RichText::new(if s.loading { "Loading..." } else { "No items" }).color(MUTED)
                        ).fill(SIDE).rounding(10.0).min_size(vec2(ui.available_width(), 38.0)));
                    }
                    
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        if nav_row(ui, "Settings", None, on_settings) {
                            self.settings = self.active.clone();
                            self.page = Page::Settings;
                        }
                        ui.add_space(8.0);
                        let (kind, detail) = self.active.label();
                        let dot = if s.failed && s.items.is_empty() { BAD } else if s.items.is_empty() { MUTED } else { GOOD };
                        ui.allocate_ui_with_layout(vec2(ui.available_width(), 58.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            egui::Frame::none().fill(SURFACE).rounding(12.0).inner_margin(12.0).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.0, dot);
                                    ui.label(RichText::new(kind).size(13.5).color(INK).strong());
                                });
                                ui.add(egui::Label::new(RichText::new(detail).size(12.0).color(MUTED)).truncate());
                            });
                        });
                    });
                });

            if !on_settings {
                let count = s.items.iter().filter(|i| i.on).count();
                let mb = s.items.iter().filter(|i| i.on).map(|i| i.size).sum::<u64>() / 1_048_576;
                egui::TopBottomPanel::bottom("bar").show_separator_line(false)
                    .frame(egui::Frame::none().fill(BG).inner_margin(Margin { left: 28.0, right: 28.0, top: 6.0, bottom: 18.0 }))
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(SURFACE).rounding(16.0).inner_margin(Margin::symmetric(18.0, 12.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if busy && s.total > 0 {
                                    let text = format!("{} of {} finished", s.done, s.total);
                                    ui.add(egui::ProgressBar::new(s.done as f32 / s.total as f32).desired_width(280.0)
                                        .fill(ACCENT).rounding(8.0).text(text));
                                } else {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.label(head(&format!("{count} selected"), 18.0).color(INK));
                                        ui.label(RichText::new(format!("{mb} MB to download")).size(12.5).color(MUTED));
                                    });
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if busy && s.total > 0 {
                                        if ui.add(egui::Button::new(RichText::new("Cancel").color(Color32::WHITE))
                                            .fill(DANGER).rounding(12.0).min_size(vec2(120.0, 42.0))).clicked() {
                                            *s.cancel_install.lock().unwrap() = true;
                                        }
                                    } else {
                                        let (text, fill) = if self.confirm { ("Click again to confirm", DANGER) } else { ("Install selected", ACCENT) };
                                        if ui.add_enabled(!busy && count > 0, primary(text, fill).min_size(vec2(200.0, 42.0))).clicked() {
                                            start = self.confirm;
                                            self.confirm = !self.confirm;
                                        }
                                        if self.confirm && ui.add(egui::Button::new("Cancel").rounding(12.0).min_size(vec2(0.0, 42.0))).clicked() {
                                            self.confirm = false;
                                        }
                                    }
                                });
                            });
                        });
                    });
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(BG).inner_margin(Margin { left: 28.0, right: 28.0, top: 24.0, bottom: 8.0 }))
                .show(ctx, |ui| {
                    if on_settings { self.settings_page(ui, s, &mut load); return; }

                    let tab = self.tab.clone();
                    ui.label(head(if tab.is_empty() { "Everything" } else { tab.as_str() }, 30.0).color(INK));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        match &s.hw {
                            Some(h) => for part in h.summary().split(" • ") { chip(ui, part, SOFT); },
                            None => chip(ui, "Looking at your hardware...", MUTED),
                        }
                    });
                    ui.add_space(16.0);
                    
                    // Show message/error if any
                    if !s.message.is_empty() { 
                        banner(ui, &s.message, s.failed, busy); 
                    }
                    
                    // If no items and not loading, show helpful message
                    if s.items.is_empty() && !s.loading && !busy {
                        ui.add_space(40.0);
                        egui::Frame::none().fill(SURFACE).rounding(14.0).inner_margin(20.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                ui.add_space(20.0);
                                ui.label(head("No installers loaded", 24.0).color(INK));
                                ui.add_space(10.0);
                                ui.label(RichText::new("Go to Settings to connect to your installer repository").size(14.0).color(MUTED));
                                ui.add_space(20.0);
                                if ui.add(primary("Open Settings", ACCENT).min_size(vec2(180.0, 42.0))).clicked() {
                                    self.page = Page::Settings;
                                    self.settings = self.active.clone();
                                }
                                ui.add_space(20.0);
                            });
                        });
                        return;
                    }

                    // Search + bulk select
                    ui.horizontal(|ui| {
                        let room = (ui.available_width() - 230.0).max(160.0);
                        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search apps and drivers")
                            .margin(vec2(14.0, 11.0)).desired_width(room));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let needle = self.search.to_lowercase();
                            for (text, on) in [("Select none", false), ("Select all", true)] {
                                if ui.add_enabled(!busy, egui::Button::new(text).rounding(10.0).min_size(vec2(0.0, 38.0))).clicked() {
                                    s.items.iter_mut()
                                        .filter(|i| (tab.is_empty() || i.category == tab) && i.name.to_lowercase().contains(&needle))
                                        .for_each(|i| i.on = on);
                                    self.confirm = false;
                                }
                            }
                        });
                    });
                    ui.add_space(10.0);

                    // Smart Pick
                    let has_key = !self.active.llm.trim().is_empty();
                    let can_pick = !busy && s.hw.is_some() && has_key;
                    let why = if !has_key { "Add an Anthropic API key in Settings" }
                        else if s.hw.is_none() { "Still detecting your hardware" } else { "Please wait" };
                    egui::Frame::none().fill(SURFACE).rounding(14.0).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.label(RichText::new("✨ Smart Pick").size(14.0).color(INK).strong());
                            ui.add_space(4.0);
                            ui.add(egui::TextEdit::singleline(&mut self.goal).hint_text("What is this PC for? e.g. Gaming + Discord")
                                .char_limit(80).margin(vec2(12.0, 8.0))
                                .desired_width((ui.available_width() - 120.0).max(120.0)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let button = egui::Button::new(RichText::new("Choose for me").color(Color32::WHITE))
                                    .fill(ACCENT).rounding(10.0).min_size(vec2(0.0, 34.0));
                                if ui.add_enabled(can_pick, button).on_disabled_hover_text(why).clicked() { smart = true; }
                            });
                        });
                    });
                    ui.add_space(14.0);

                    let needle = self.search.to_lowercase();
                    let shown = |i: &Item| (tab.is_empty() || i.category == tab) && i.name.to_lowercase().contains(&needle);
                    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let mut any = false;
                        for item in s.items.iter_mut().filter(|i| shown(i)) {
                            any = true;
                            if row(ui, item, busy) { self.confirm = false; }
                        }
                        if !any {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| ui.label(RichText::new("Nothing matches your search.").size(14.0).color(MUTED)));
                        }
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
        viewport: egui::ViewportBuilder::default().with_inner_size([960.0, 660.0]).with_min_inner_size([760.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native("All in One", options, Box::new(|cc| {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(bytes));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
        }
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
            st.visuals.window_fill = SURFACE;
            st.visuals.extreme_bg_color = RAISED; // text fields
            st.visuals.faint_bg_color = SURFACE;
            st.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
            st.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT); // focus ring on text fields
            st.visuals.hyperlink_color = ACCENT;
            // No outlines anywhere: panels, cards, fields, buttons, popups
            st.visuals.window_stroke = Stroke::NONE;
            st.visuals.window_shadow = egui::epaint::Shadow::NONE;
            st.visuals.popup_shadow = egui::epaint::Shadow::NONE;
            st.visuals.window_rounding = 12.0.into();
            let w = &mut st.visuals.widgets;
            for (v, fill) in [(&mut w.noninteractive, SURFACE), (&mut w.inactive, RAISED), (&mut w.hovered, HOVER),
                              (&mut w.active, HOVER), (&mut w.open, RAISED)] {
                v.bg_stroke = Stroke::NONE;
                v.rounding = 10.0.into();
                v.bg_fill = fill;
                v.weak_bg_fill = fill;
                v.expansion = 0.0;
            }
            w.inactive.fg_stroke.color = SOFT;
            w.hovered.fg_stroke.color = INK;
            w.active.fg_stroke.color = INK;
            st.spacing.button_padding = vec2(14.0, 8.0);
            st.spacing.item_spacing = vec2(8.0, 8.0);
            st.spacing.icon_width = 20.0;
            st.spacing.scroll = egui::style::ScrollStyle::floating();
        });

        let settings = Settings::load();
        let mut app = App {
            settings: settings.clone(),
            active: settings.clone(),
            goal: String::new(),
            state: Default::default(),
            confirm: false,
            tab: String::new(),
            page: Page::Library,
            search: String::new(),
            splash_from: None,
        };
        app.detect(&cc.egui_ctx);
        if settings.ready() && settings.auto_load { 
            app.load(&cc.egui_ctx); 
        }
        Ok(Box::new(app))
    }))
}
