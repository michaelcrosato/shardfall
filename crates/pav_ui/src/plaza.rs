//! The pavilion's plaza on screen (`pav_core::plaza`): the place and the goal at the top left,
//! as in the game; the name over each station near the player, and over the rift always; and a
//! card for the station the player stands at, whose button uses it (interact, a click or a tap).
//! Drawn by the window and, headless, by the tools. Every word is a line.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, RichText, Stroke, Vec2};
use glam::Vec3;
use pav_core::arpg::lines;
use pav_core::frame::PlazaHud;
use pav_core::plaza::{STATIONS, Station};
use pav_core::t;

use crate::Device;
use crate::arpg_ui::Projector;

const GOLD: Color32 = Color32::from_rgb(240, 198, 112);
const DIM: Color32 = Color32::from_rgb(196, 188, 172);
/// Names show in full for stations this close to the player's way to use them (m), and are gone
/// at the second distance.
const NAMES_WITHIN: (f32, f32) = (6.5, 12.0);

/// What the plaza's text needs besides the frame.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub hud: PlazaHud,
    pub device: Device,
    /// The saved Shardfall hero: name and level.
    pub hero: Option<(String, u32)>,
    /// The most trials cleared in one run.
    pub best_run: u32,
    /// A window covers the plaza (the pause menu, a studio): only the names show.
    pub covered: bool,
    /// The title is up (`crate::splash`): it says the game's name, and nothing else shows.
    pub title: bool,
}

/// The character of Shardfall whose station this is.
fn hero(s: &Station) -> Option<std::sync::Arc<pav_core::arpg::data::Data>> {
    pav_core::plaza::plays(s.key).map(|_| pav_core::arpg::data::data())
}

/// A station's name.
pub fn name(s: &Station) -> String {
    if let Some(c) = hero(s).as_ref().and_then(|d| d.character(s.key)) {
        return lines::hero_full_name(c);
    }
    match s.key {
        "shardfall" => t!("title.name"),
        "trials" => t!("plaza.trials"),
        "animation" => t!("tools.animation"),
        "object" => t!("tools.object"),
        "creature" => t!("tools.creature"),
        "starter" => t!("tools.starter"),
        "looks" => t!("tools.look"),
        "tuning" => t!("tools.tuning"),
        "rooms" => t!("tools.rooms"),
        "guide" => t!("plaza.guide"),
        "language" => t!("title.language"),
        other => other.to_string(),
    }
}

/// What a station is, a sentence.
pub fn about(s: &Station) -> String {
    if let Some(c) = hero(s).as_ref().and_then(|d| d.character(s.key)) {
        return format!("{}\n{}", lines::hero_about(c), lines::hero_gift(c));
    }
    match s.key {
        "shardfall" => t!("title.tagline"),
        "trials" => t!("plaza.trials.about"),
        "animation" => t!("tools.animation.about"),
        "object" => t!("tools.object.about"),
        "creature" => t!("tools.creature.about"),
        "starter" => t!("tools.starter.about"),
        "looks" => t!("tools.look.about"),
        "tuning" => t!("tools.tuning.about"),
        "rooms" => t!("tools.rooms.about"),
        "guide" => t!("plaza.guide.about"),
        "language" => t!("plaza.language.about"),
        _ => String::new(),
    }
}

/// What using a station does: its button.
pub fn action(s: &Station, saved: Option<&(String, u32)>) -> String {
    if let Some(c) = hero(s).as_ref().and_then(|d| d.character(s.key)) {
        let name = lines::hero_name(c);
        return match saved {
            Some((who, level)) if *who == name => t!("plaza.shardfall.continue", name = name, level = *level),
            _ => t!("hall.play_as", name = name),
        };
    }
    match s.key {
        "shardfall" => match saved {
            Some((name, level)) => t!("plaza.shardfall.continue", name = name.as_str(), level = *level),
            None => t!("plaza.shardfall.use"),
        },
        "trials" => t!("plaza.trials.use"),
        "animation" | "object" | "creature" => t!("plaza.studio.use"),
        "starter" => t!("plaza.starter.use"),
        "looks" => t!("plaza.looks.use"),
        "tuning" => t!("plaza.tuning.use"),
        "rooms" => t!("plaza.rooms.use"),
        "guide" => t!("plaza.guide.use"),
        "language" => t!("plaza.language.use"),
        _ => String::new(),
    }
}

fn color(s: &Station) -> Color32 {
    Color32::from_hex(s.color).unwrap_or(GOLD)
}

/// Draws the plaza's text; returns the key of a station whose button was clicked or tapped.
pub fn draw(ctx: &egui::Context, view: &View, proj: &Projector) -> Option<&'static str> {
    if view.title {
        return None;
    }
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("plaza_names")));
    let screen = ctx.content_rect();
    // Every station's name over it, wrapped to the room it has on screen.
    for (i, s) in STATIONS.iter().enumerate() {
        let rift = i == 0;
        let near = 1.0 - (s.stand().distance(view.hud.feet) - NAMES_WITHIN.0) / (NAMES_WITHIN.1 - NAMES_WITHIN.0);
        let alpha = if rift { 1.0 } else { near.clamp(0.0, 1.0) };
        let Some(mut at) = proj.to_screen(s.tag()).filter(|_| alpha > 0.02) else { continue };
        let span = proj.to_screen(s.tag() + Vec3::X * 2.9).map_or(200.0, |b| (b - at).length());
        let here = view.hud.near == Some(i);
        let c = if here { Color32::from_rgb(255, 232, 170) } else { color(s).lerp_to_gamma(Color32::WHITE, 0.55) };
        let c = c.gamma_multiply(alpha);
        if rift {
            // The game's own name, large, kept on screen while the rift is.
            let size = (span * 0.17).clamp(20.0, 44.0);
            at.y = at.y.max(screen.top() + size * 1.45);
            let title = crate::arpg_ui::text(&p, at, Align2::CENTER_BOTTOM, name(s), crate::fonts::title(size), c);
            // (A click or a tap on it goes through, like walking in.)
            let hit = title.expand(8.0);
            let on_top = ctx.layer_id_at(hit.center()).is_none_or(|l| l.order == egui::Order::Background);
            if !view.covered
                && on_top
                && ctx.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|m| hit.contains(m)))
            {
                return Some(s.key);
            }
            continue;
        }
        let size = (16.0 * (span / 120.0).clamp(0.8, 1.0)).round();
        let job = |color: Color32| {
            let mut job = crate::text_job(name(s), FontId::proportional(size), color, span.max(64.0));
            job.halign = egui::Align::Center;
            job
        };
        let galley = p.layout_job(job(c));
        let edge = Color32::from_black_alpha((200.0 * alpha * alpha) as u8);
        let shadow = p.layout_job(job(edge));
        // A centred galley's lines are laid out around x = 0.
        let top = Pos2::new(at.x, at.y - galley.size().y);
        for off in [Vec2::new(1.2, 1.6), Vec2::new(-0.6, 1.0)] {
            p.galley(top + off, shadow.clone(), edge);
        }
        p.galley(top, galley, c);
    }
    if view.covered {
        return None;
    }
    // Top left: where, and what to do there.
    let touch = view.device == Device::Touch;
    let k = if touch { crate::arpg_ui::touch_scale(screen).0 } else { 1.0 };
    let corner = screen.left_top() + Vec2::new(18.0, 14.0) * k;
    crate::arpg_ui::text(&p, corner, Align2::LEFT_TOP, t!("plaza.name"), crate::fonts::title(21.0 * k), GOLD);
    let goal = match &view.hero {
        Some((name, level)) => t!("plaza.goal.saved", name = name.as_str(), level = *level),
        None => t!("plaza.goal"),
    };
    crate::arpg_ui::goal(&p, corner + Vec2::new(1.0, 34.0) * k, goal, 15.0 * k, Color32::from_rgb(240, 232, 214));
    // (The rift takes who walks into it: no card.)
    let s = view.hud.near.filter(|i| *i > 0).and_then(|i| STATIONS.get(i))?;
    card(ctx, s, view)
}

/// The card for the station the player stands at: its name, what it is, and its button.
fn card(ctx: &egui::Context, s: &'static Station, view: &View) -> Option<&'static str> {
    let screen = ctx.content_rect();
    let touch = view.device == Device::Touch;
    let width = (screen.width() - 32.0).min(440.0);
    // Touch screens keep the bottom corners for the stick and the buttons.
    let lift = if touch { (screen.height() * 0.2).max(120.0) } else { 28.0 };
    let mut used = false;
    egui::Area::new(egui::Id::new("plaza_card")).anchor(Align2::CENTER_BOTTOM, [0.0, -lift]).order(egui::Order::Middle).show(
        ctx,
        |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(18, 16, 22, 225))
                .stroke(Stroke::new(1.5, color(s).gamma_multiply(0.8)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    crate::directed(ui, |ui| {
                        ui.label(RichText::new(name(s)).size(20.0).color(GOLD).strong());
                        ui.label(RichText::new(about(s)).size(14.0).color(DIM));
                        if s.key == "trials" && view.best_run > 0 {
                            let best = t!("plaza.trials.best", count = view.best_run as i64);
                            ui.label(RichText::new(best).size(14.0).color(GOLD));
                        }
                        ui.add_space(8.0);
                        let what = action(s, view.hero.as_ref());
                        let button =
                            egui::Button::new(RichText::new(what).size(18.0).color(Color32::from_rgb(30, 22, 12)).strong())
                                .fill(color(s).lerp_to_gamma(GOLD, 0.5))
                                .corner_radius(CornerRadius::same(8));
                        let resp = ui.add_sized(Vec2::new(ui.available_width(), if touch { 48.0 } else { 40.0 }), button);
                        if resp.clicked() {
                            used = true;
                        }
                        // The key or button that uses it, on the button's left (a tap needs none).
                        let glyphs = crate::controls::glyphs("interact", view.device);
                        if !glyphs.is_empty() {
                            let style = crate::controls::current().1;
                            crate::glyph::draw_all(
                                ui.painter(),
                                resp.rect.left_center() + Vec2::new(8.0, 0.0),
                                &glyphs,
                                26.0,
                                style,
                            );
                        }
                    });
                });
        },
    );
    used.then_some(s.key)
}

/// The languages to choose from, when the address does not name one.
#[derive(Clone, Debug, Default)]
pub struct Languages {
    pub choices: Vec<String>,
    pub current: String,
}

/// The Language window (the plaza's Language station): every language the game has, each in
/// its own language. Returns the code picked; `open` goes false when closed.
pub fn language_window(ctx: &egui::Context, open: &mut bool, langs: &Languages) -> Option<String> {
    let mut picked = None;
    let mut keep = *open;
    egui::Window::new(t!("title.language"))
        .id(egui::Id::new("plaza_language"))
        .open(&mut keep)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            crate::directed(ui, |ui| {
                if langs.choices.is_empty() {
                    ui.label(RichText::new(t!("plaza.language.set")).color(DIM));
                    return;
                }
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 140.0).max(160.0)).show(ui, |ui| {
                    for code in &langs.choices {
                        let here = *code == langs.current;
                        if ui.selectable_label(here, pav_core::lines::language_name(code)).clicked() && !here {
                            picked = Some(code.clone());
                        }
                    }
                });
            });
        });
    *open = keep && picked.is_none();
    picked
}
