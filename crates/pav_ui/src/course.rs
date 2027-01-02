//! What a level has to say at the top of the screen: a course's clock and result, a boss's life, a message. Drawn by the
//! window and, headless, by the tools.

use egui::{Color32, RichText};
use pav_core::frame::HudFrame;
use pav_core::games::screen::Screen;

use crate::screen::{Beside, Part};

/// Course timer, results and level messages, at the top of every player's picture, under what the game has there.
pub fn course_hud(ctx: &egui::Context, hud: &HudFrame, beside: &[Beside], tick: u64, dt: f32) {
    one(ctx, &Part::first(ctx, beside), 0, hud, hud.screen.as_deref(), tick, dt);
    for (k, o) in beside.iter().enumerate() {
        one(ctx, &Part::of(ctx, k + 1, o.part), k + 1, hud, o.hud.screen.as_deref(), tick, dt);
    }
}

fn one(ctx: &egui::Context, part: &Part, k: usize, hud: &HudFrame, own: Option<&Screen>, tick: u64, dt: f32) {
    let ago = |since: u64| tick.saturating_sub(since) as f32 * dt;
    let result = hud.last_result.as_ref().filter(|r| ago(r.tick) < 6.0);
    let msg = hud.message.as_ref().filter(|(_, t)| ago(*t) < 2.5);
    if hud.course.is_none() && result.is_none() && msg.is_none() && hud.boss.is_none() {
        return;
    }
    let under = own.map_or(0.0, |s| crate::screen::top_taken(part, s));
    let (top, width) = part.top();
    let area = egui::Area::new(egui::Id::new(("course_hud", k))).pivot(egui::Align2::CENTER_TOP);
    area.fixed_pos(top + egui::vec2(0.0, 10.0 + under)).show(ctx, |ui| {
        ui.set_max_width(width - 20.0);
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(c) = &hud.course {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(c.course.to_uppercase()).strong());
                        let t = if c.running { format!("{:6.2} s", c.time) } else { "ready".into() };
                        ui.label(RichText::new(t).monospace().size(22.0).strong());
                        if c.gates_total > 0 {
                            ui.label(format!("gates {}/{}", c.gates_passed, c.gates_total));
                        }
                        if c.missed > 0 {
                            ui.label(RichText::new(format!("missed {}", c.missed)).color(Color32::from_rgb(255, 170, 90)));
                        }
                        if c.hits > 0 {
                            ui.label(RichText::new(format!("hits {}", c.hits)).color(Color32::from_rgb(255, 120, 110)));
                        }
                        if c.falls > 0 {
                            ui.label(format!("falls {}", c.falls));
                        }
                        if c.score > 0 {
                            ui.label(
                                RichText::new(format!("score {}", c.score)).color(Color32::from_rgb(140, 220, 255)).strong(),
                            );
                        }
                        if let Some(b) = c.best {
                            ui.label(RichText::new(format!("best {b:.2} s")).weak());
                        }
                    });
                }
                if let Some(r) = result {
                    let mut line = format!("{}  {:.2} s", r.course.to_uppercase(), r.time);
                    if r.missed > 0 {
                        line += &format!("  (+{:.0} s: {} missed)", r.missed as f32 * pav_core::course::GATE_PENALTY, r.missed);
                    }
                    ui.label(RichText::new(line).size(20.0).strong());
                    let mut sub = Vec::new();
                    if r.hits > 0 {
                        sub.push(format!("{} hits", r.hits));
                    }
                    if r.falls > 0 {
                        sub.push(format!("{} falls", r.falls));
                    }
                    if r.score > 0 {
                        sub.push(format!("score {}", r.score));
                    }
                    if r.new_best {
                        ui.label(RichText::new("NEW BEST").color(Color32::from_rgb(255, 215, 90)).strong());
                    } else {
                        sub.push(format!("best {:.2} s", r.best));
                    }
                    if !sub.is_empty() {
                        ui.label(sub.join(" · "));
                    }
                }
                if let Some((m, _)) = msg {
                    ui.label(RichText::new(m).color(Color32::from_rgb(255, 220, 140)).strong());
                }
                if let Some((name, f)) = &hud.boss {
                    // Boss health bar.
                    ui.label(RichText::new(name.to_uppercase()).strong().color(Color32::from_rgb(255, 140, 120)));
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(320.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, Color32::from_gray(40));
                    let mut fill = rect;
                    fill.set_width(rect.width() * f.clamp(0.0, 1.0));
                    ui.painter().rect_filled(fill, 3.0, Color32::from_rgb(230, 70, 60));
                }
            });
        });
    });
}
