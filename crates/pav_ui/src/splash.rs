//! The title: the game's name over the plaza as it opens, with the camera low before the rift
//! (`rooms/_plaza.toml`, `[game] opening`). The first key, button, click or tap ends it, and the
//! camera glides up to play. There is no menu after it: the game and the engine's tools are
//! places on the plaza (`crate::plaza`).

use egui::{Align2, Color32, FontId, Pos2, Stroke, Vec2};
use pav_core::t;

use crate::Device;

const GOLD: Color32 = Color32::from_rgb(255, 214, 140);
/// Seconds: the picture up from black, the name in, and the name out once play begins.
const DARK: f32 = 0.5;
const IN: f32 = 1.1;
const OUT: f32 = 0.7;

/// The title's state.
#[derive(Clone, Debug, Default)]
pub struct Splash {
    /// Seconds since it opened.
    pub age: f32,
    /// Seconds since the player began.
    left: Option<f32>,
}

impl Splash {
    /// All of it there, waiting for the player (a picture for the tools).
    pub fn shown() -> Self {
        Self { age: DARK + IN + 0.4, left: None }
    }

    /// Any key, button, click or tap: play begins.
    pub fn skip(&mut self) {
        self.left.get_or_insert(0.0);
    }

    /// It has faded out.
    pub fn done(&self) -> bool {
        self.left.is_some_and(|t| t >= OUT)
    }

    /// Waiting for the player to begin: input ends it rather than plays.
    pub fn covering(&self) -> bool {
        self.left.is_none()
    }

    /// Draws it; `dt` is the clock's seconds since the last frame.
    pub fn ui(&mut self, ctx: &egui::Context, dt: f32, device: Device) {
        let dt = dt.clamp(0.0, 2.0);
        self.age += dt;
        if let Some(t) = &mut self.left {
            *t += dt;
        }
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("splash")));
        let dark = 1.0 - self.age / DARK;
        if dark > 0.0 {
            p.rect_filled(screen, 0.0, Color32::from_black_alpha((255.0 * dark) as u8));
        }
        let out = 1.0 - self.left.unwrap_or(0.0) / OUT;
        if out <= 0.0 {
            return;
        }
        let show = ((self.age - 0.25) / IN).clamp(0.0, 1.0) * out;
        let h = screen.height();
        // On a phone held upright the name is as wide as the screen lets it be.
        let size = (h * 0.135).min(screen.width() * 0.125);
        let center = Pos2::new(screen.center().x, screen.top() + (h * 0.15).max(size * 1.25));
        emblem(&p, center - Vec2::new(0.0, size * 0.92), size * 0.42, show, self.age);
        wordmark(&p, center, size, show);
        let line = match device {
            Device::KeyboardMouse => t!("title.begin"),
            Device::Gamepad => t!("title.begin.pad"),
            Device::Touch => t!("title.begin.touch"),
        };
        let pulse = 0.72 + 0.28 * (self.age * 2.6).sin();
        let at = screen.center_bottom() - Vec2::new(0.0, h * 0.09);
        let font = FontId::proportional((h * 0.032).clamp(15.0, 30.0));
        // (On a ground of its own: the plaza's stones are as bright as the letters.)
        let size = p.layout_no_wrap(line.clone(), font.clone(), Color32::WHITE).size() + Vec2::new(44.0, 16.0);
        p.rect_filled(egui::Rect::from_center_size(at, size), size.y * 0.5, Color32::from_black_alpha((125.0 * show) as u8));
        crate::arpg_ui::text(&p, at, Align2::CENTER_CENTER, line, font, fade(Color32::WHITE, show * pulse));
    }
}

fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

/// The game's name, wide and gold with a dark edge.
fn wordmark(p: &egui::Painter, center: Pos2, size: f32, alpha: f32) {
    let name = t!("title.name");
    let font = crate::fonts::title(size.max(18.0));
    for (off, a) in [(0.05, 150.0), (0.025, 200.0)] {
        let off = Vec2::new(size * off * 0.4, size * off);
        p.text(center + off, Align2::CENTER_CENTER, &name, font.clone(), Color32::from_black_alpha((a * alpha) as u8));
    }
    p.text(center, Align2::CENTER_CENTER, name, font, fade(GOLD, alpha));
}

/// The emblem: three crystal shards falling, each a lit and a shadowed face, turning slowly.
fn emblem(p: &egui::Painter, center: Pos2, size: f32, alpha: f32, time: f32) {
    let shards = [(-0.62, 0.18, 0.55, -0.35), (0.0, -0.1, 1.0, 0.0), (0.6, 0.22, 0.6, 0.38)];
    for (k, (dx, dy, scale, tilt)) in shards.iter().enumerate() {
        let wobble = (time * 0.8 + k as f32 * 1.7).sin() * 0.04;
        let c = center + Vec2::new(dx * size, dy * size + wobble * size);
        let s = size * scale;
        let angle = tilt + wobble;
        let rot = |v: Vec2| Vec2::new(v.x * angle.cos() - v.y * angle.sin(), v.x * angle.sin() + v.y * angle.cos());
        let top = c + rot(Vec2::new(0.0, -s * 0.62));
        let bottom = c + rot(Vec2::new(0.0, s * 0.62));
        let left = c + rot(Vec2::new(-s * 0.26, -s * 0.05));
        let right = c + rot(Vec2::new(s * 0.26, s * 0.05));
        let lit = Color32::from_rgb(150, 220, 255);
        let dark = Color32::from_rgb(70, 110, 190);
        p.add(egui::Shape::convex_polygon(vec![top, right, bottom], fade(dark, alpha), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(vec![top, bottom, left], fade(lit, alpha), Stroke::NONE));
        p.add(egui::Shape::closed_line(
            vec![top, right, bottom, left],
            Stroke::new(1.5, fade(Color32::from_rgb(220, 245, 255), alpha * 0.8)),
        ));
    }
}
