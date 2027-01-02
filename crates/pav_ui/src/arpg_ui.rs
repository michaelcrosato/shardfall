//! Shardfall HUD: life and mana orbs, the skill bar with cooldown sweeps, experience, floating
//! damage numbers and monster health bars (projected from the world), banners, the death screen
//! and the difficulty sliders for the pause menu.

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2 as EVec2};
use glam::{Mat4, Vec3};
use pav_core::arpg::combat::{FloatKind, Rarity, Team};
use pav_core::arpg::data::{Behavior, Element, data};
use pav_core::arpg::mechanics::{LevelView, MarkKind};
use pav_core::arpg::{GameFrame, Hardness, HeroHud};

use pav_core::t;

use crate::Device;
use crate::touch::Swipes;

/// World -> screen (egui points).
pub struct Projector {
    pub vp: Mat4,
    pub size: EVec2,
}

impl Projector {
    pub fn to_screen(&self, p: Vec3) -> Option<Pos2> {
        let at = self.anywhere(p)?;
        let out = EVec2::new(at.x / self.size.x - 0.5, at.y / self.size.y - 0.5) * 2.0;
        (out.x.abs() <= 1.2 && out.y.abs() <= 1.2).then_some(at)
    }

    /// The same for a point out of the picture (None behind the camera).
    pub fn anywhere(&self, p: Vec3) -> Option<Pos2> {
        let c = self.vp * p.extend(1.0);
        let n = (c.w > 0.01).then(|| c.truncate() / c.w)?;
        Some(Pos2::new((n.x * 0.5 + 0.5) * self.size.x, (0.5 - n.y * 0.5) * self.size.y))
    }

    /// The point of the world at height `y` under a place of the screen.
    pub fn ground(&self, at: Pos2, y: f32) -> Option<Vec3> {
        let back = self.vp.inverse();
        let n = glam::Vec2::new(at.x / self.size.x * 2.0 - 1.0, 1.0 - at.y / self.size.y * 2.0);
        let (a, b) = (back.project_point3(n.extend(0.2)), back.project_point3(n.extend(0.8)));
        let t = (y - a.y) / (b.y - a.y);
        (t.is_finite()).then(|| a + (b - a) * t)
    }
}

fn rgb(c: [f32; 3], a: f32) -> Color32 {
    let to = |x: f32| (x.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
    Color32::from_rgba_unmultiplied(to(c[0]), to(c[1]), to(c[2]), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub(crate) fn element_color(e: u8, a: f32) -> Color32 {
    rgb(Element::ALL[(e as usize).min(4)].color(), a)
}

fn short(v: f32) -> String {
    if v >= 1.0e6 {
        format!("{:.1}M", v / 1.0e6)
    } else if v >= 1.0e4 {
        format!("{:.0}k", v / 1.0e3)
    } else {
        format!("{:.0}", v.max(1.0))
    }
}

/// HUD text: a dark edge under it, so it reads on a lit floor and through a spell's glow.
pub(crate) fn text(p: &egui::Painter, at: Pos2, align: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
    let text = text.to_string();
    let d = (font.size * 0.07).clamp(1.0, 2.5);
    // (Small letters have it all round: on ice, or under a torch, the floor is as bright as they are.)
    let small = font.size < 17.0;
    let edge = Color32::from_black_alpha((color.a() as f32 * if small { 0.8 } else { 0.75 }) as u8);
    let round = [EVec2::new(d, -d * 0.5), EVec2::new(-d * 0.7, -d * 0.7)];
    let below = [EVec2::new(d, d), EVec2::new(0.0, d), EVec2::new(-d * 0.6, d * 0.4)];
    for off in below.into_iter().chain(round.into_iter().filter(|_| small)) {
        p.text(at + off, align, &text, font.clone(), edge);
    }
    p.text(at, align, text, font, color)
}

/// What to do here, on a line with a diamond before it.
pub(crate) fn goal(p: &egui::Painter, at: Pos2, line: impl ToString, size: f32, color: Color32) {
    let r = size * 0.36;
    let c = at + EVec2::new(size * 0.4, size * 0.62);
    let diamond = [EVec2::new(0.0, -r), EVec2::new(r, 0.0), EVec2::new(0.0, r), EVec2::new(-r, 0.0)];
    p.add(Shape::convex_polygon(
        diamond.iter().map(|d| c + *d).collect(),
        color,
        Stroke::new(1.0, Color32::from_black_alpha(180)),
    ));
    text(p, at + EVec2::new(size * 1.2, 0.0), Align2::LEFT_TOP, line, FontId::proportional(size), color);
}

/// A banner in the display face, centred, made to fit the screen's width.
fn banner(p: &egui::Painter, at: Pos2, line: &str, size: f32, color: Color32) {
    let wide = p.layout_no_wrap(line.to_string(), crate::fonts::title(size), color).size().x;
    let half = (at.x - p.clip_rect().left()).min(p.clip_rect().right() - at.x) - 8.0;
    let fit = (2.0 * half / wide.max(1.0)).clamp(0.4, 1.0);
    text(p, at, Align2::CENTER_CENTER, line, crate::fonts::title(size * fit), color);
}

/// Lines of text centred on `top`, wrapped to `width`; returns where they end.
fn paragraph(p: &egui::Painter, top: Pos2, line: &str, size: f32, width: f32, color: Color32) -> f32 {
    let lay = |c: Color32| {
        let mut job = egui::text::LayoutJob::simple(line.to_string(), FontId::proportional(size), c, width);
        job.halign = egui::Align::Center;
        p.layout_job(job)
    };
    let edge = Color32::from_black_alpha((color.a() as f32 * 0.75) as u8);
    let (shadow, galley) = (lay(edge), lay(color));
    for off in [EVec2::new(1.0, 1.3), EVec2::new(-0.6, 0.6)] {
        p.galley(top + off, shadow.clone(), edge);
    }
    let end = top.y + galley.size().y;
    p.galley(top, galley, color);
    end
}

/// The part of the screen where a mark can be seen: clear of the bars and, on a touch screen, of
/// the controls.
fn open_part(screen: Rect, touch: bool, g: &GameFrame) -> Rect {
    // (Under a trial's title, clock and count, or a boss's bar.)
    let headed = g.trial.is_some() || g.boss.is_some();
    if !touch {
        let top = if headed { 104.0 } else { 28.0 };
        return Rect::from_min_max(screen.min + EVec2::new(28.0, top), screen.max - EVec2::splat(28.0));
    }
    let (k, m) = touch_scale(screen);
    let (top, bottom, right) = if screen.width() > screen.height() { (64.0, 24.0, 190.0) } else { (150.0, 230.0, 24.0) };
    let top = if headed { top + 36.0 } else { top };
    Rect::from_min_max(
        screen.min + EVec2::new(m + 12.0, top * k),
        Pos2::new(screen.right() - right * k, screen.bottom() - bottom * k),
    )
}

/// The orbs and the skill bar, side by side.
const HUD_WIDTH: f32 = 700.0;

/// The middle, from left to right, of a part of the HUD that wants to be at `part`: moved clear of
/// the panels at its height if there is room between them, and off the left one's if not (the
/// life orb first).
fn beside(part: Rect, panels: &[Rect], screen: Rect) -> f32 {
    let (mut left, mut right) = (screen.left(), screen.right());
    for r in panels.iter().filter(|r| r.y_range().intersects(part.y_range())) {
        match r.center().x < screen.center().x {
            true => left = left.max(r.right() + 8.0),
            false => right = right.min(r.left() - 8.0),
        }
    }
    let half = part.width() * 0.5;
    part.center().x.min(right - half).max(left + half)
}

/// The town's portal down, and where it is on the screen.
fn portal(g: &GameFrame) -> Option<Vec3> {
    g.spots.iter().find(|s| s.kind == pav_core::arpg::SpotKind::Portal).map(|s| s.pos + Vec3::Y * 1.2)
}

const BRASS: Color32 = Color32::from_rgb(168, 134, 82);
pub(crate) const GOLD: Color32 = Color32::from_rgb(255, 214, 140);
const INK: Color32 = Color32::from_rgb(240, 232, 214);

/// A liquid orb: dark glass in a brass rim, filled from the bottom, lighter toward the top.
fn orb(p: &egui::Painter, c: Pos2, r: f32, frac: f32, fill: Color32, label: &str) {
    p.circle_filled(c + EVec2::new(0.0, 3.0), r + 7.0, Color32::from_black_alpha(90));
    p.circle_filled(c, r + 5.0, Color32::from_rgb(38, 31, 26));
    p.circle_stroke(c, r + 4.0, Stroke::new(2.0, BRASS));
    p.circle_filled(c, r, Color32::from_rgb(16, 14, 19));
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        // The liquid: one mesh, shaded from the surface down.
        let top = c.y + r - 2.0 * r * frac;
        let half = |y: f32| (r * r - (y - c.y) * (y - c.y)).max(0.0).sqrt();
        const ROWS: u32 = 28;
        let mut m = egui::Mesh::default();
        for i in 0..=ROWS {
            let y = top + (c.y + r - top) * i as f32 / ROWS as f32;
            let k = 1.2 - 0.62 * (y - (c.y - r)) / (2.0 * r);
            let shade = |v: u8| (v as f32 * k).clamp(0.0, 255.0) as u8;
            let color = Color32::from_rgb(shade(fill.r()), shade(fill.g()), shade(fill.b()));
            m.colored_vertex(Pos2::new(c.x - half(y), y), color);
            m.colored_vertex(Pos2::new(c.x + half(y), y), color);
            if i > 0 {
                let v = i * 2;
                m.add_triangle(v - 2, v - 1, v);
                m.add_triangle(v - 1, v + 1, v);
            }
        }
        p.add(Shape::mesh(m));
        // Its edge (a mesh has no smoothing), and the light on its surface.
        p.circle_stroke(c, r + 0.5, Stroke::new(2.5, Color32::from_rgb(24, 19, 18)));
        if frac < 0.995 {
            let w = half(top) * 0.94;
            p.line_segment([Pos2::new(c.x - w, top), Pos2::new(c.x + w, top)], Stroke::new(2.0, Color32::from_white_alpha(90)));
        }
    }
    // Glass: a soft highlight at the upper left.
    for (k, a) in [(0.34, 14), (0.24, 18), (0.13, 26)] {
        p.circle_filled(c + EVec2::new(-r * 0.36, -r * 0.42), r * k, Color32::from_white_alpha(a));
    }
    text(p, c + EVec2::new(0.0, r * 0.12), Align2::CENTER_CENTER, label, FontId::proportional(15.0), Color32::WHITE);
}

/// A tiny vector icon for a skill.
pub(crate) fn skill_icon(p: &egui::Painter, rect: Rect, key: &str, color: Color32) {
    let d = data();
    let Some(id) = d.skill_id(key) else { return };
    let s = d.skill(id);
    let c = rect.center();
    let r = rect.width() * 0.32;
    let st = Stroke::new(3.0, color);
    match s.behavior {
        Behavior::Melee if s.knockback >= 2.5 => {
            // Heavy arc.
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = -2.4 + 1.8 * i as f32 / 12.0;
                    c + EVec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(4.0, color)));
            p.line_segment([c, c + EVec2::new(r * 0.6, r * 0.6)], st);
        }
        Behavior::Melee => {
            p.line_segment([c + EVec2::new(-r, r), c + EVec2::new(r, -r)], st);
            p.line_segment([c + EVec2::new(-r * 0.5, r * 0.1), c + EVec2::new(-r * 0.1, r * 0.5)], st);
        }
        Behavior::Leap | Behavior::Slam => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    c + EVec2::new(-r + 2.0 * r * t, r * 0.6 - (t * std::f32::consts::PI).sin() * r * 1.3)
                })
                .collect();
            p.add(Shape::line(pts, st));
            p.circle_stroke(c + EVec2::new(r, r * 0.6), r * 0.3, st);
        }
        Behavior::Dash | Behavior::Charge => {
            for k in 0..2 {
                let x = -r * 0.6 + k as f32 * r * 0.8;
                p.line_segment([c + EVec2::new(x, -r * 0.7), c + EVec2::new(x + r * 0.6, 0.0)], st);
                p.line_segment([c + EVec2::new(x + r * 0.6, 0.0), c + EVec2::new(x, r * 0.7)], st);
            }
        }
        Behavior::Projectile => {
            p.circle_filled(c + EVec2::new(r * 0.35, -r * 0.35), r * 0.45, color);
            p.line_segment([c + EVec2::new(-r, r), c + EVec2::new(0.0, 0.0)], Stroke::new(2.0, color));
        }
        Behavior::Nova => {
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let v = EVec2::new(a.cos(), a.sin()) * r;
                p.line_segment([c - v, c + v], st);
            }
        }
        Behavior::Channel => {
            // A spinning arc with an arrowhead.
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = 0.3 + 5.2 * i as f32 / 20.0;
                    c + EVec2::new(a.cos(), a.sin()) * r * (0.55 + 0.45 * i as f32 / 20.0)
                })
                .collect();
            let tip = *pts.last().unwrap();
            p.add(Shape::line(pts, st));
            p.line_segment([tip, tip + EVec2::new(-r * 0.4, -r * 0.1)], st);
            p.line_segment([tip, tip + EVec2::new(-r * 0.05, r * 0.4)], st);
        }
        Behavior::Wave => {
            let pts: Vec<Pos2> = (0..=6)
                .map(|i| c + EVec2::new(-r + 2.0 * r * i as f32 / 6.0, if i % 2 == 0 { r * 0.4 } else { -r * 0.4 }))
                .collect();
            p.add(Shape::line(pts, st));
        }
        Behavior::Buff | Behavior::Call => {
            for k in 0..3 {
                let rr = r * (0.35 + 0.3 * k as f32);
                let pts: Vec<Pos2> = (0..=10)
                    .map(|i| {
                        let a = -0.8 + 1.6 * i as f32 / 10.0;
                        c + EVec2::new(-r * 0.5 + a.cos() * rr, a.sin() * rr)
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(2.5, color)));
            }
        }
        Behavior::Meteor => {
            p.circle_filled(c + EVec2::new(r * 0.35, r * 0.35), r * 0.45, color);
            for k in 0..3 {
                let o = EVec2::new(k as f32 * 0.25 - 0.25, -(k as f32) * 0.25 + 0.25) * r;
                p.line_segment(
                    [c + o + EVec2::new(r * 0.1, r * 0.1), c + o + EVec2::new(-r * 0.8, -r * 0.8)],
                    Stroke::new(2.0, color),
                );
            }
        }
        Behavior::Field => {
            p.line_segment([c + EVec2::new(-r, -r * 0.5), c + EVec2::new(r, -r * 0.5)], st);
            for k in 0..4 {
                let x = -r * 0.75 + k as f32 * r * 0.5;
                p.circle_filled(c + EVec2::new(x, r * (0.1 + 0.35 * (k % 2) as f32)), 2.5, color);
            }
        }
        Behavior::Blink => {
            p.circle_stroke(c + EVec2::new(-r * 0.6, r * 0.4), r * 0.3, Stroke::new(2.0, color));
            p.circle_filled(c + EVec2::new(r * 0.6, -r * 0.4), r * 0.3, color);
            for k in 0..3 {
                let t0 = 0.25 + k as f32 * 0.2;
                let a = c + EVec2::new(-r * 0.6, r * 0.4) + EVec2::new(r * 1.2, -r * 0.8) * t0;
                let b = c + EVec2::new(-r * 0.6, r * 0.4) + EVec2::new(r * 1.2, -r * 0.8) * (t0 + 0.1);
                p.line_segment([a, b], Stroke::new(2.0, color));
            }
        }
        Behavior::Rain => {
            for k in 0..5 {
                let x = -r + k as f32 * r * 0.5;
                let y = if k % 2 == 0 { -r * 0.3 } else { r * 0.1 };
                p.line_segment(
                    [c + EVec2::new(x, y - r * 0.4), c + EVec2::new(x - r * 0.15, y + r * 0.2)],
                    Stroke::new(2.0, color),
                );
            }
        }
    }
}

/// Draws a line with its `{key:action}` glyphs (`t_rich!`) for the device in use.
pub(crate) fn rich(p: &egui::Painter, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
    let style = crate::controls::current().1;
    crate::glyph::rich(p, at, align, text, size, color, &crate::controls::current_glyphs, style)
}

/// Side and gap of the bar's slots.
const SLOT: f32 = 50.0;
const GAP: f32 = 6.0;

/// One slot of the bar: a dark well in a thin brass frame, `icon` in it, the sweep of a
/// cooldown over it and its key or button on the corner.
fn slot(
    p: &egui::Painter,
    rect: Rect,
    action: &str,
    device: Device,
    cooldown: Option<(f32, f32)>,
    dim: bool,
    icon: impl Fn(&egui::Painter),
) {
    p.rect_filled(rect.expand(3.0), 8.0, Color32::from_black_alpha(150));
    p.rect_filled(rect, 6.0, Color32::from_rgb(33, 29, 37));
    // Lit from above.
    p.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + rect.height() * 0.45)),
        6.0,
        Color32::from_white_alpha(9),
    );
    icon(p);
    if let Some((left, whole)) = cooldown.filter(|c| c.0 > 0.0 && c.1 > 0.0) {
        let f = (left / whole).clamp(0.0, 1.0);
        pie(&p.with_clip_rect(rect), rect.center(), rect.width() * 0.72, f, Color32::from_black_alpha(165));
        let line = if left >= 1.0 { format!("{:.0}", left.ceil()) } else { format!("{left:.1}") };
        // (On a ground of its own: near the end little of the slot is still dark.)
        p.circle_filled(rect.center(), 13.0, Color32::from_black_alpha(170));
        text(p, rect.center(), Align2::CENTER_CENTER, line, FontId::proportional(18.0), Color32::WHITE);
    }
    if dim {
        p.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(48, 0, 0, 100));
    }
    p.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.5, if dim { Color32::from_rgb(92, 60, 50) } else { BRASS }),
        egui::StrokeKind::Outside,
    );
    let glyphs = crate::controls::glyphs(action, device);
    crate::glyph::draw_all(p, rect.left_top() + EVec2::new(-5.0, 1.0), &glyphs, 20.0, crate::controls::current().1);
}

/// A clock's wedge: `f` of a turn from the top. (Triangles as they are: a polygon is drawn with soft edges,
/// which shoot out of one as thin as a clock's that has nearly run down.)
pub(crate) fn pie(p: &egui::Painter, c: Pos2, r: f32, f: f32, color: Color32) {
    let n = (f * 40.0).ceil().max(1.0) as u32;
    let mut wedge = egui::Mesh::default();
    wedge.colored_vertex(c, color);
    for k in 0..=n {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * k as f32 / n as f32;
        wedge.colored_vertex(c + EVec2::angled(a) * r, color);
        if k > 0 {
            wedge.add_triangle(0, k, k + 1);
        }
    }
    p.add(Shape::mesh(wedge));
}

/// A flask: full while there is a potion to drink.
fn flask(p: &egui::Painter, rect: Rect, full: bool) {
    let c = rect.center() + EVec2::new(0.0, rect.height() * 0.08);
    let r = rect.width() * 0.25;
    let glass = Color32::from_rgb(196, 188, 176);
    let red = if full { Color32::from_rgb(214, 38, 48) } else { Color32::from_rgb(62, 44, 46) };
    p.circle_filled(c, r, red);
    p.circle_filled(c + EVec2::new(-r * 0.35, -r * 0.3), r * 0.28, Color32::from_white_alpha(if full { 90 } else { 25 }));
    p.circle_stroke(c, r, Stroke::new(2.0, glass));
    let neck = Rect::from_center_size(c - EVec2::new(0.0, r * 1.35), EVec2::new(r * 0.75, r * 0.8));
    p.rect_filled(neck, 1.0, glass);
    p.rect_filled(Rect::from_center_size(neck.center_top(), EVec2::new(r * 0.95, r * 0.4)), 1.0, Color32::from_rgb(140, 100, 62));
}

/// A tumbling arrow: the dodge.
fn tumble(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.24;
    let at = |a: f32| c + EVec2::new(a.cos(), a.sin()) * r;
    let pts: Vec<Pos2> = (0..=18).map(|i| at(-2.6 + 4.4 * i as f32 / 18.0)).collect();
    let tip = pts[18];
    p.add(Shape::line(pts, Stroke::new(3.5, color)));
    p.add(Shape::convex_polygon(
        vec![tip + EVec2::new(-r * 0.75, r * 0.05), tip + EVec2::new(r * 0.15, r * 0.6), tip + EVec2::new(r * 0.3, -r * 0.5)],
        color,
        Stroke::NONE,
    ));
}

/// The bar: the potion, the six skills, the dodge. Returns its rect.
fn skill_bar(p: &egui::Painter, h: &HeroHud, center_bottom: Pos2, device: Device) -> Rect {
    let n = h.slots.len() as f32 + 2.0;
    let apart = 10.0;
    let width = n * SLOT + (n - 1.0) * GAP + 2.0 * apart;
    let bar = Rect::from_min_size(Pos2::new(center_bottom.x - width * 0.5, center_bottom.y - SLOT), EVec2::new(width, SLOT));
    let cell = |x: f32| Rect::from_min_size(Pos2::new(bar.left() + x, bar.top()), EVec2::splat(SLOT));
    let potion = cell(0.0);
    slot(p, potion, "potion", device, None, h.potions == 0, |p| flask(p, potion, h.potions > 0));
    text(p, potion.right_bottom() - EVec2::new(5.0, 2.0), Align2::RIGHT_BOTTOM, h.potions, FontId::proportional(16.0), INK);
    for (i, s) in h.slots.iter().enumerate() {
        let rect = cell((i as f32 + 1.0) * (SLOT + GAP) + apart);
        let color = if s.spell { element_color(s.element, 1.0) } else { Color32::from_rgb(230, 222, 205) };
        let color = if s.affordable { color } else { Color32::from_rgb(110, 60, 60) };
        slot(p, rect, &format!("skill{}", i + 1), device, Some((s.cooldown, s.cooldown_max)), !s.affordable, |p| {
            skill_icon(p, rect, &s.key, color)
        });
    }
    let dodge = cell(width - SLOT);
    let cooling = (h.dodge_cd, pav_core::arpg::DODGE_RECOVERY);
    slot(p, dodge, "dodge", device, Some(cooling), false, |p| tumble(p, dodge, Color32::from_rgb(190, 226, 235)));
    bar
}

/// Touch screens: the HUD's scale (1 on a phone held sideways) and margin.
pub fn touch_scale(screen: Rect) -> (f32, f32) {
    let k = (screen.width().min(screen.height()) / 390.0).clamp(0.8, 1.25);
    (k, 14.0 * k)
}

/// What is free across the top: on a wide touch screen between the bars in the top left and the buttons in the top right.
fn between(screen: Rect, touch: bool) -> Rect {
    let k = touch_scale(screen).0;
    match touch && screen.width() > 600.0 {
        true => Rect::from_min_max(screen.min + EVec2::new(244.0 * k, 0.0), screen.max - EVec2::new(104.0 * k, 0.0)),
        false => screen,
    }
}

fn wide(p: &egui::Painter, line: &str, font: &FontId) -> f32 {
    p.layout_no_wrap(line.to_string(), font.clone(), Color32::WHITE).size().x
}

/// Moved as little as it takes to be read whole.
pub(crate) fn inside(r: Rect, screen: Rect) -> Rect {
    let room = screen.shrink(6.0);
    let by = |lo: f32, hi: f32, a: f32, b: f32| if lo < a { a - lo } else { (b - hi).min(0.0) };
    r.translate(EVec2::new(
        by(r.left(), r.right(), room.left(), room.right()),
        by(r.top(), r.bottom(), room.top(), room.bottom()),
    ))
}

/// The font, smaller where the line would be wider than that.
fn fitted(p: &egui::Painter, line: &str, font: FontId, width: f32) -> FontId {
    let k = width / wide(p, line, &font).max(1.0);
    FontId { size: font.size * k.clamp(0.5, 1.0), ..font }
}

/// How far down the block in the top left goes (the place, the goal, the bounty, what is special here): friends' cards go
/// under it.
pub fn card_end(screen: Rect, g: &GameFrame, touch: bool) -> f32 {
    let (k, m) = touch_scale(screen);
    let bounty = g.hero.as_ref().is_some_and(|h| h.bounty.is_some()) as usize;
    match (&g.level, touch) {
        (Some(l), false) => {
            let special = if l.time < 40.0 { l.mechanics.len() } else { 0 };
            screen.top() + 92.0 + 19.0 * (bounty + l.omen.is_some() as usize) as f32 + 18.0 * special as f32
        }
        (Some(l), true) => {
            let sealed = !l.exit_open && !l.boss_name.is_empty() && g.boss.is_none();
            screen.top() + m + (64.0 + 15.0 * (bounty + sealed as usize) as f32) * k
        }
        (None, false) => screen.top() + 78.0,
        (None, true) => screen.top() + m + 66.0 * k,
    }
}

/// What the HUD has of a screen without touch: the names of places keep out of it.
pub(crate) fn covers(screen: Rect, g: &GameFrame) -> Vec<Rect> {
    let mut all = vec![Rect::from_min_max(screen.center_bottom() - EVec2::new(HUD_WIDTH * 0.5, 118.0), screen.max)];
    all[0].max.x = screen.center().x + HUD_WIDTH * 0.5;
    if let Some(l) = g.level.as_ref().filter(|_| g.trial.is_none()) {
        all.push(Rect::from_min_size(screen.min, EVec2::new(340.0, 104.0 + 18.0 * l.mechanics.len() as f32)));
        all.push(Rect::from_min_size(Pos2::new(screen.right() - 235.0, screen.top()), EVec2::new(235.0, 255.0)));
    }
    if g.boss.is_some() {
        let y = boss_bar_at(screen, false, g.trial.is_some());
        let w = 640.0f32.min(screen.width() * 0.6) + 12.0;
        all.push(Rect::from_center_size(screen.center_top() + EVec2::new(0.0, y), EVec2::new(w, 76.0)));
    }
    all
}

/// How far down the boss's bar is: under a trial's goal and clock, where there is one.
fn boss_bar_at(screen: Rect, touch: bool, trial: bool) -> f32 {
    let (k, m) = touch_scale(screen);
    match (touch, screen.width() > 600.0) {
        (false, _) => {
            if trial {
                112.0
            } else {
                64.0
            }
        }
        (true, true) => m + if trial { 74.0 } else { 30.0 } * k,
        (true, false) => m + if trial { 170.0 } else { 104.0 } * k,
    }
}

/// The whole in-game HUD. On touch screens it is pared down: slim bars in the top left, the
/// controls (touch.rs) instead of the skill bar and orbs, and banners that swipe away.
/// `panels`: where the open windows are (`GameUi::panels`); the orbs, the skill bar and the map step
/// aside for them.
pub fn hud(
    ctx: &egui::Context,
    g: &GameFrame,
    proj: &Projector,
    device: Device,
    big_map: bool,
    swipes: &mut Swipes,
    panels: &[Rect],
) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("arpg_hud")));
    let screen = ctx.content_rect();
    let touch = device == Device::Touch;
    let (k, m) = touch_scale(screen);
    // (A trial's stage has one goal and no map.)
    if let Some(l) = g.level.as_ref().filter(|_| !g.trial.as_ref().is_some_and(|t| t.stage)) {
        level_hud(&p, g, l, proj, screen, panels, big_map, touch.then_some(&mut *swipes));
    }
    if let Some(t) = &g.trial {
        trial_hud(&p, t, screen, if touch { k } else { 1.0 }, touch);
        if !t.over {
            let time = t.seconds - t.left;
            if t.goal == pav_core::arpg::trials::Goal::Collect || t.gold {
                place_marks(&p, &g.gold, proj, open_part(screen, touch, g), time);
            }
            place_marks(&p, t.mark.as_slice(), proj, open_part(screen, touch, g), time);
        }
    } else if let Some(l) = g.level.as_ref().filter(|_| g.boss.is_none()) {
        place_marks(&p, l.way.as_slice(), proj, open_part(screen, touch, g), l.time);
    } else if g.place == pav_core::arpg::Place::Town {
        // The way down: one of two portals.
        let at: Vec<Vec3> = portal(g).into_iter().collect();
        place_marks(&p, &at, proj, open_part(screen, touch, g), ctx.input(|i| i.time) as f32);
    }
    // The boss bar (under a trial's goal and clock).
    if let Some(b) = &g.boss {
        let y = boss_bar_at(screen, touch, g.trial.is_some());
        let room = between(screen, touch);
        let w = match touch {
            false => 640.0f32.min(screen.width() * 0.6),
            true if screen.width() > 600.0 => (room.width() - 20.0).min(420.0),
            true => screen.width() - 2.0 * m,
        };
        let r = Rect::from_center_size(room.center_top() + EVec2::new(0.0, y), EVec2::new(w, if touch { 10.0 } else { 14.0 }));
        p.rect_filled(r.expand(3.0), 4.0, Color32::from_black_alpha(220));
        let mut fill = r;
        fill.set_width(w * b.life);
        p.rect_filled(fill, 3.0, Color32::from_rgb(190, 60, 20));
        for m in &b.marks {
            let x = r.left() + w * m;
            p.line_segment(
                [Pos2::new(x, r.top() - 2.0), Pos2::new(x, r.bottom() + 2.0)],
                Stroke::new(2.0, Color32::from_rgb(255, 210, 120)),
            );
        }
        p.rect_stroke(r, 3.0, Stroke::new(1.5, Color32::from_rgb(200, 150, 80)), egui::StrokeKind::Outside);
        text(
            &p,
            r.center_top() - EVec2::new(0.0, if touch { 3.0 } else { 6.0 }),
            Align2::CENTER_BOTTOM,
            &b.name,
            fitted(&p, &b.name, crate::fonts::title(if touch { 15.0 } else { 21.0 }), w),
            Color32::from_rgb(255, 172, 92),
        );
        if !b.title.is_empty() && !touch {
            text(
                &p,
                r.center_bottom() + EVec2::new(0.0, 5.0),
                Align2::CENTER_TOP,
                &b.title,
                FontId::proportional(12.0),
                Color32::from_white_alpha(170),
            );
        }
    }
    // Monster health bars and names (off the place and the goal, top left).
    let heading = if touch { Rect::NOTHING } else { Rect::from_min_size(screen.min, EVec2::new(360.0, 96.0)) };
    // (And off a trial's title, clock and count.)
    let title = match g.trial.is_some() {
        true => Rect::from_center_size(screen.center_top() + EVec2::new(0.0, 48.0), EVec2::new(470.0, 104.0)),
        false => Rect::NOTHING,
    };
    // The names nearest the hero first: one that would run into another isn't written.
    let me = g.my_hero().map_or(Vec3::ZERO, |a| a.feet);
    let mut named: Vec<Rect> = Vec::new();
    // (In a crowd the bars of the nearest, not one over the other; the hero shows through.)
    let mut bars: Vec<Rect> = Vec::new();
    let hero = g.my_hero().and_then(|a| {
        let (feet, head) = (proj.to_screen(a.feet)?, proj.to_screen(a.feet + Vec3::Y * a.height)?);
        Some(Rect::from_two_pos(feet, head).expand2(EVec2::new(14.0, 0.0)))
    });
    let all = &p;
    let mut foes: Vec<_> = g.actors.iter().filter(|a| !a.dead && a.team == Team::Monster).collect();
    foes.sort_by(|a, b| b.rarity.cmp(&a.rarity).then(a.feet.distance(me).total_cmp(&b.feet.distance(me))));
    for a in foes {
        if (!a.aggro && a.life >= 1.0) || (a.rarity == Rarity::Unique && g.boss.is_some()) {
            continue;
        }
        let Some(s) = proj.to_screen(a.feet + Vec3::Y * (a.height + 0.45)) else { continue };
        if heading.contains(s) || title.contains(s) {
            continue;
        }
        let w = match a.rarity {
            Rarity::Normal => 44.0,
            Rarity::Magic => 60.0,
            Rarity::Rare => 84.0,
            Rarity::Unique => 120.0,
        };
        let r = Rect::from_center_size(s, EVec2::new(w, 6.0));
        let over = |b: &Rect| b.expand2(EVec2::new(0.0, 2.0)).intersect(r).is_positive() && (b.center().x - s.x).abs() < w * 0.7;
        if a.rarity < Rarity::Rare && bars.iter().any(over) {
            continue;
        }
        bars.push(r);
        let mut p = all.clone();
        if hero.is_some_and(|h| h.intersects(r)) {
            p.multiply_opacity(0.55);
        }
        p.rect_filled(r.expand(1.5), 2.0, Color32::from_black_alpha(190));
        let mut fill = r;
        fill.set_width(w * a.life);
        p.rect_filled(fill, 1.5, Color32::from_rgb(200, 40, 34));
        if a.rarity >= Rarity::Magic {
            let mut name = a.name.clone();
            if !a.affixes.is_empty() {
                name = t!("hud.monster_affixes", name = name, affixes = pav_core::arpg::lines::list_comma(&a.affixes));
            }
            let font = FontId::proportional(12.0);
            let size = p.layout_no_wrap(name.clone(), font.clone(), Color32::WHITE).size();
            let at = r.center_top() - EVec2::new(0.0, 3.0);
            // (One at the edge moves in, to be read whole.)
            let place = Rect::from_min_size(at - EVec2::new(size.x * 0.5, size.y), size);
            let place = if screen.expand2(EVec2::new(w, 0.0)).contains(at) { inside(place, screen) } else { place };
            if !named.iter().any(|n| n.intersects(place)) {
                named.push(place);
                text(&p, place.center_bottom(), Align2::CENTER_BOTTOM, name, font, rgb(a.rarity.color(), 1.0));
            }
        }
        let ail = [[0.8, 0.1, 0.1], [1.0, 0.5, 0.1], [0.5, 0.8, 1.0], [0.8, 0.95, 1.0], [1.0, 0.95, 0.3], [0.5, 0.9, 0.2]];
        let mut x = r.left();
        for (i, on) in a.ailments.iter().enumerate() {
            if *on {
                p.circle_filled(Pos2::new(x + 3.0, r.bottom() + 6.0), 3.0, rgb(ail[i], 1.0));
                x += 8.0;
            }
        }
    }
    // Floating numbers.
    for f in &g.floaters {
        let Some(s) = proj.to_screen(f.pos) else { continue };
        let fade = (1.0 - (f.age - 0.6).max(0.0) / 0.5).clamp(0.0, 1.0);
        let pop = 1.0 + (0.15 - f.age).max(0.0) * 3.0;
        let (value, color, size) = match f.kind {
            FloatKind::Damage(e) => (short(f.value), element_color(e, fade), 15.0),
            FloatKind::Crit(e) => (format!("{}!", short(f.value)), element_color(e, fade).gamma_multiply(1.2), 22.0),
            FloatKind::Heal => {
                (format!("+{}", short(f.value)), Color32::from_rgba_unmultiplied(90, 230, 110, (fade * 255.0) as u8), 17.0)
            }
            FloatKind::Gold => (
                t!("float.gold", amount = short(f.value), count = f.value.round() as i64),
                Color32::from_rgba_unmultiplied(255, 205, 70, (fade * 255.0) as u8),
                14.0,
            ),
            FloatKind::Xp => (
                t!("float.xp", amount = short(f.value), count = f.value.round() as i64),
                Color32::from_rgba_unmultiplied(170, 140, 255, (fade * 255.0) as u8),
                13.0,
            ),
            FloatKind::Text => (f.text.clone(), Color32::from_white_alpha((fade * 235.0) as u8), 15.0),
        };
        text(&p, s, Align2::CENTER_CENTER, value, FontId::proportional(size * pop), color);
    }
    let Some(h) = &g.hero else { return };
    // Low life and death.
    let low = 1.0 - (h.life / h.life_max.max(1.0)) / 0.3;
    if low > 0.0 || h.dead {
        // (It throbs while there is something to be done about it.)
        let throb = 0.75 + 0.25 * (ctx.input(|i| i.time) as f32 * 5.0).sin();
        edge_glow(&p, screen, Color32::from_rgb(150, 6, 6), if h.dead { 0.75 } else { low.min(1.0) * 0.6 * throb });
    }
    if touch {
        touch_vitals(&p, g, h, screen, k, m);
        banners(&p, g, h, screen, k, Some(swipes));
        return;
    }
    // Bottom: life, the bar, mana, and experience under them.
    let low = Rect::from_center_size(screen.center_bottom() - EVec2::new(0.0, 65.0), EVec2::new(HUD_WIDTH, 130.0));
    let bar = skill_bar(&p, h, Pos2::new(beside(low, panels, screen), screen.bottom() - 30.0), device);
    let r = 48.0;
    let vital = |x: f32, now: f32, max: f32, color: Color32| {
        let value = t!("hud.orb", value = now.max(0.0).round() as i64, max = max.round() as i64);
        orb(&p, Pos2::new(x, bar.bottom() - r + 6.0), r, now / max.max(1.0), color, &value);
    };
    vital(bar.left() - r - 18.0, h.life, h.life_max, Color32::from_rgb(196, 30, 36));
    vital(bar.right() + r + 18.0, h.mana, h.mana_max, Color32::from_rgb(44, 88, 214));
    let xp = Rect::from_min_max(Pos2::new(bar.left(), bar.bottom() + 12.0), Pos2::new(bar.right(), bar.bottom() + 18.0));
    p.rect_filled(xp.expand(1.5), 3.0, Color32::from_black_alpha(190));
    let mut gained = xp;
    gained.set_width(xp.width() * (h.xp / h.xp_next.max(1.0)).clamp(0.0, 1.0) as f32);
    p.rect_filled(gained, 3.0, Color32::from_rgb(158, 126, 255));
    let level = Pos2::new(xp.center().x, xp.center().y - 1.0);
    text(
        &p,
        level,
        Align2::CENTER_CENTER,
        t!("hud.level", level = h.level),
        FontId::proportional(13.0),
        Color32::from_rgb(222, 208, 255),
    );
    // Top left: where, and what to do there (a level says more: `level_hud`).
    if g.level.is_none() {
        let place = match g.place {
            pav_core::arpg::Place::Town => t!("place.town"),
            pav_core::arpg::Place::Arena => t!("place.arena"),
            pav_core::arpg::Place::Lab => t!("place.lab"),
            pav_core::arpg::Place::Level(_) | pav_core::arpg::Place::Trials => String::new(),
        };
        text(&p, Pos2::new(18.0, 14.0), Align2::LEFT_TOP, place, crate::fonts::title(21.0), GOLD);
        if g.wave > 0 {
            let line = t!("hud.wave", wave = g.wave, count = g.monsters);
            text(&p, Pos2::new(18.0, 44.0), Align2::LEFT_TOP, line, FontId::proportional(15.0), INK);
        }
        if g.place == pav_core::arpg::Place::Town {
            goal(&p, Pos2::new(19.0, 48.0), town_goal(g), 15.0, INK);
        }
    }
    banners(&p, g, h, screen, 1.0, None);
}

/// The end of the descent: that it is one, in the player's own numbers, and that there is more below.
fn the_end(p: &egui::Painter, h: &HeroHud, done: &pav_core::arpg::hero::Done, screen: Rect, k: f32) {
    use pav_core::arpg::hero::Done;
    let t = done.told;
    let out = ((Done::SECS - t) / 1.5).clamp(0.0, 1.0);
    // (One line after the other.)
    let at = |from: f32| ((t - from) / 0.9).clamp(0.0, 1.0) * out;
    let ink = |c: Color32, from: f32| c.gamma_multiply(at(from));
    p.rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * at(0.0)) as u8));
    let (c, w) = (screen.center(), screen.width() * 0.9);
    let y = |up: f32| Pos2::new(c.x, c.y - up * k);
    banner(p, y(118.0), &t!("finale.title"), 50.0 * k, ink(GOLD, 0.3));
    paragraph(p, y(78.0), &t!("finale.about", name = h.name.as_str()), 19.0 * k, w, ink(INK, 1.4));
    let minutes = (done.secs / 60.0).ceil() as i64;
    let counts = [
        t!("finale.minutes", count = minutes),
        t!("finale.foes", count = done.kills as i64),
        t!("finale.falls", count = done.falls as i64),
    ];
    for (i, line) in counts.iter().enumerate() {
        let font = fitted(p, line, crate::fonts::title(28.0 * k), w);
        let color = ink(Color32::from_rgb(255, 236, 196), 2.6 + 0.7 * i as f32);
        text(p, y(6.0 - 36.0 * i as f32), Align2::CENTER_CENTER, line, font, color);
    }
    paragraph(p, y(-104.0), &t!("finale.on"), 17.0 * k, w, ink(Color32::from_rgb(200, 190, 255), 5.4));
}

/// The message banner, LEVEL UP and the death count. On touch screens the banner swipes away.
fn banners(p: &egui::Painter, g: &GameFrame, h: &HeroHud, screen: Rect, k: f32, swipes: Option<&mut Swipes>) {
    if let Some(done) = h.done.as_ref().filter(|_| !h.dead) {
        return the_end(p, h, done, screen, k);
    }
    if let Some(m) = &g.message {
        let size = if swipes.is_some() { 22.0 * k } else { 30.0 };
        // (Under the boss's bar in a trial; on touch screens above a level's intro banner.)
        let touch = swipes.is_some();
        let under = if g.trial.is_some() && g.boss.is_some() {
            boss_bar_at(screen, touch, true) + 50.0 * k
        } else if touch && g.trial.is_some() {
            // (Under its goal, clock and count: lower on a phone held upright.)
            if screen.width() > screen.height() { 104.0 * k } else { 190.0 * k }
        } else if touch {
            // (Under the lines in the top left.)
            (screen.height() * 0.2).max(118.0 * k)
        } else if g.level.is_some() {
            // (Under the level's card, whose lines are long, and over its intro; a long one under what the card has to
            // tell besides.)
            if wide(p, m, &crate::fonts::title(size)) > screen.width() - 960.0 { 212.0 } else { 164.0 }
        } else {
            120.0
        };
        let c = screen.center_top() + EVec2::new(0.0, under);
        let w = (pav_core::lines::width(m) as f32 * size * 0.55).min(screen.width() - 20.0);
        let place = match swipes {
            Some(s) => {
                s.place(egui::Id::new("banner"), crate::touch::key(m), Rect::from_center_size(c, EVec2::new(w, size * 1.8)))
            }
            None => Some(crate::touch::Place { offset: EVec2::ZERO, alpha: 1.0 }),
        };
        if let Some(pl) = place {
            let mut q = p.clone();
            q.multiply_opacity(pl.alpha);
            banner(&q, c + pl.offset, m, size, Color32::from_rgb(255, 225, 160));
        }
    }
    if h.level_flash < 2.0 {
        let a = (1.0 - h.level_flash / 2.0).clamp(0.0, 1.0);
        text(
            p,
            screen.center() - EVec2::new(0.0, 90.0 * k),
            Align2::CENTER_CENTER,
            t!("hud.level_up"),
            crate::fonts::title((44.0 + 10.0 * a) * k),
            Color32::from_rgba_unmultiplied(255, 215, 120, (a * 255.0) as u8),
        );
    }
    // (A trial says so itself, and nobody rises again in it.)
    if h.dead && g.trial.is_none() {
        text(
            p,
            screen.center(),
            Align2::CENTER_CENTER,
            t!("hud.fell", seconds = h.respawn.ceil().max(0.0) as i64),
            crate::fonts::title(38.0 * k),
            Color32::from_rgb(230, 80, 70),
        );
        // What it was, and how to come through it.
        for (line, down, size, color) in h.fell_to.iter().flat_map(|(what, tip)| {
            [(what, 40.0, 20.0, Color32::from_rgb(255, 205, 170)), (tip, 68.0, 16.0, Color32::from_white_alpha(225))]
        }) {
            let font = fitted(p, line, FontId::proportional(size * k), screen.width() * 0.94);
            text(p, screen.center() + EVec2::new(0.0, down * k), Align2::CENTER_CENTER, line, font, color);
        }
    }
}

/// Colour in from the edges of the screen, fading out toward its middle.
fn edge_glow(p: &egui::Painter, screen: Rect, color: Color32, strength: f32) {
    // A ring of quads: `strength` at the edge, a third of it a little way in, nothing further in.
    let mut mesh = egui::Mesh::default();
    let deep = screen.width().min(screen.height()) * 0.24;
    for (inset, a) in [(0.0, strength), (deep * 0.4, strength * 0.35), (deep, 0.0)] {
        let r = screen.shrink(inset);
        for c in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
            mesh.colored_vertex(c, color.gamma_multiply(a.clamp(0.0, 1.0)));
        }
    }
    for ring in 0..2u32 {
        for side in 0..4u32 {
            let (a, b) = (ring * 4 + side, ring * 4 + (side + 1) % 4);
            mesh.add_triangle(a, b, a + 4);
            mesh.add_triangle(b, b + 4, a + 4);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Touch screens: the level badge and slim life, mana and experience bars in the top left,
/// the place below them.
fn touch_vitals(p: &egui::Painter, g: &GameFrame, h: &HeroHud, screen: Rect, k: f32, m: f32) {
    let badge = Pos2::new(screen.left() + m + 18.0 * k, screen.top() + m + 18.0 * k);
    p.circle(badge, 18.0 * k, Color32::from_black_alpha(170), Stroke::new(1.5, Color32::from_rgb(200, 160, 90)));
    text(
        p,
        badge,
        Align2::CENTER_CENTER,
        format!("{}", h.level),
        FontId::proportional(15.0 * k),
        Color32::from_rgb(255, 228, 180),
    );
    let x0 = badge.x + 26.0 * k;
    let w = (190.0 * k).min(screen.width() * 0.34);
    let bar = |y: f32, ht: f32, frac: f32, col: Color32| {
        let r = Rect::from_min_size(Pos2::new(x0, y), EVec2::new(w, ht));
        p.rect_filled(r.expand(1.0), ht * 0.5, Color32::from_black_alpha(170));
        let mut f = r;
        f.set_width(w * frac.clamp(0.0, 1.0));
        if f.width() > 0.5 {
            p.rect_filled(f, ht * 0.5, col);
        }
        r
    };
    let top = screen.top() + m + 4.0 * k;
    let life = bar(top, 11.0 * k, h.life / h.life_max.max(1.0), Color32::from_rgb(196, 34, 38));
    text(
        p,
        life.right_center() - EVec2::new(4.0, 0.0),
        Align2::RIGHT_CENTER,
        format!("{:.0}", h.life.max(0.0)),
        FontId::proportional(9.5 * k),
        Color32::from_white_alpha(225),
    );
    bar(top + 15.0 * k, 6.0 * k, h.mana / h.mana_max.max(1.0), Color32::from_rgb(52, 92, 210));
    bar(top + 25.0 * k, 3.0 * k, (h.xp / h.xp_next.max(1.0)) as f32, Color32::from_rgb(150, 120, 255));
    // Where: the level's name (and what seals its way down), or the arena's wave.
    let mut y = screen.top() + m + 44.0 * k;
    let line = |y: f32, what: String, col: Color32| {
        text(p, Pos2::new(screen.left() + m, y), Align2::LEFT_TOP, what, FontId::proportional(11.5 * k), col);
    };
    if g.trial.is_some() {
        // (The trial's own lines stand there.)
    } else if let Some(l) = &g.level {
        line(y, t!("level.card", label = place_label(g, l), name = &l.name), Color32::from_rgba_unmultiplied(255, 214, 150, 200));
        y += 15.0 * k;
        if !l.exit_open && !l.boss_name.is_empty() && g.boss.is_none() {
            line(y, t!("hud.sealed.short", boss = &l.boss_name), Color32::from_rgb(255, 120, 90));
            y += 15.0 * k;
        }
        if let Some((what, done, need)) = &h.bounty {
            let what = t!("bounty.goal", what = what.as_str(), done = *done, need = *need);
            line(y, what, Color32::from_rgba_unmultiplied(255, 226, 170, 215));
        }
    } else if g.wave > 0 {
        line(y, t!("hud.wave.touch", wave = g.wave, count = g.monsters), Color32::from_rgba_unmultiplied(255, 214, 150, 210));
    } else if g.place == pav_core::arpg::Place::Town {
        line(y, town_goal(g), Color32::from_rgba_unmultiplied(255, 226, 170, 215));
    }
}

/// A level's number, and how hard it is where that isn't Normal.
fn place_label(g: &GameFrame, l: &LevelView) -> String {
    match g.hero.as_ref().map(|h| h.hardness).filter(|h| *h != Hardness::Normal) {
        Some(h) => format!("{} · {}", l.label, t!(&format!("difficulty.{}", h.name()))),
        None => l.label.clone(),
    }
}

/// What to do in town.
fn town_goal(g: &GameFrame) -> String {
    t!("hud.goal.town", depth = g.inv.as_ref().map_or(1, |i| i.max_depth.max(1)))
}

/// A trial: its goal across the top, the time left as a draining bar, how far the player is,
/// and in a run how it goes.
fn trial_hud(p: &egui::Painter, t: &pav_core::arpg::trials::TrialView, screen: Rect, k: f32, touch: bool) {
    use pav_core::arpg::trials::{Goal, MISSES};
    // On a touch screen under the bars and the corner buttons, or between them where it is wide.
    let wide = screen.width() > screen.height();
    let room = match touch && wide {
        true => Rect::from_min_max(screen.min + EVec2::new(254.0 * k, 0.0), screen.max - EVec2::new(104.0 * k, 0.0)),
        false => screen,
    };
    let top = match (touch, wide) {
        (true, false) => screen.center_top() + EVec2::new(0.0, 112.0 * k),
        (true, true) => room.center_top() + EVec2::new(0.0, 26.0 * k),
        _ => screen.center_top() + EVec2::new(0.0, 38.0 * k),
    };
    let size = if touch && wide { 19.0 } else { 25.0 };
    banner(&p.with_clip_rect(room), top, &t.title(), size * k, Color32::from_rgb(255, 222, 160));
    let w = (screen.width() * 0.5).min(420.0 * k).min(room.width() - 16.0 * k);
    let bar = Rect::from_center_size(top + EVec2::new(0.0, 27.0 * k), EVec2::new(w, 9.0 * k));
    p.rect_filled(bar.expand(2.0), 4.0, Color32::from_black_alpha(210));
    let mut fill = bar;
    fill.set_width(w * (t.left / t.seconds.max(0.1)).clamp(0.0, 1.0));
    let urgent = t.left < (t.seconds * 0.3).min(8.0) && !t.over;
    p.rect_filled(fill, 3.0, if urgent { Color32::from_rgb(236, 92, 60) } else { Color32::from_rgb(240, 198, 112) });
    let count = match t.goal {
        // (Seconds lasted are what the bar shows, and a boss has its own.)
        Goal::Survive | Goal::Slay => String::new(),
        Goal::Most => t!("trial.count.most", count = t.score as i64, label = t.label()),
        _ => t!("trial.count", count = t.score as i64, target = t.target as i64, label = t.label()),
    };
    let under = bar.center_bottom() + EVec2::new(0.0, 6.0 * k);
    text(p, under, Align2::CENTER_TOP, count, FontId::proportional(16.0 * k), Color32::from_white_alpha(225));
    let Some(run) = t.run else { return };
    // The run: cleared so far, the most ever, and a shard for every miss still to spare.
    let at = screen.left_top() + EVec2::new(18.0, if touch { 58.0 } else { 14.0 }) * k;
    let name = text(p, at, Align2::LEFT_TOP, t!("plaza.trials"), crate::fonts::title(if touch { 15.0 } else { 21.0 } * k), GOLD);
    let line = t!("trial.run", count = run.cleared as i64);
    let at = name.left_bottom() + EVec2::new(1.0, 4.0 * k);
    let line = text(p, at, Align2::LEFT_TOP, line, FontId::proportional(15.0 * k), INK);
    if run.best > 0 {
        let (best, color) = match run.beaten {
            true => (t!("trial.run.beaten"), Color32::from_rgb(150, 240, 160)),
            false => (t!("trial.run.best", count = run.best as i64), Color32::from_white_alpha(170)),
        };
        let at = line.left_bottom() + EVec2::new(0.0, 3.0 * k);
        text(p, at, Align2::LEFT_TOP, best, FontId::proportional(14.0 * k), color);
    }
    for i in 0..MISSES {
        let c = name.right_center() + EVec2::new((22.0 + 17.0 * i as f32) * k, 0.0);
        let left = i < MISSES - run.missed.min(MISSES);
        let color = if left { Color32::from_rgb(130, 210, 255) } else { Color32::from_rgb(70, 66, 78) };
        let (hw, hh) = (5.0 * k, 9.0 * k);
        let pts = [EVec2::new(0.0, -hh), EVec2::new(hw, 0.0), EVec2::new(0.0, hh), EVec2::new(-hw, 0.0)];
        p.add(Shape::convex_polygon(
            pts.iter().map(|d| c + *d).collect(),
            color,
            Stroke::new(1.5, Color32::from_black_alpha(200)),
        ));
    }
    if run.over {
        let (c, _) = run_over_at(screen, k);
        let back =
            Rect::from_center_size(c + EVec2::new(0.0, 26.0 * k), EVec2::new((screen.width() - 24.0).min(560.0 * k), 170.0 * k));
        p.rect_filled(back, 12.0, Color32::from_black_alpha(170));
        banner(p, c, &t!("trial.run.over", count = run.cleared as i64), 38.0 * k, GOLD);
        if run.beaten {
            banner(p, c + EVec2::new(0.0, 30.0 * k), &t!("trial.run.beaten"), 20.0 * k, Color32::from_rgb(150, 240, 160));
        }
        // (By touch, two buttons: `touch`.)
        if !touch {
            rich(p, c + EVec2::new(0.0, 56.0 * k), Align2::CENTER_CENTER, &pav_core::t_rich!("trial.run.again"), 18.0 * k, INK);
        }
    } else if let Some(won) = t.outcome {
        let (line, color) = if won {
            (t!("trial.cleared"), Color32::from_rgb(150, 240, 160))
        } else {
            (t!("trial.missed"), Color32::from_rgb(255, 120, 96))
        };
        banner(p, screen.center() - EVec2::new(0.0, 70.0 * k), &line, 52.0 * k, color);
    }
}

/// Where the end of a run is written and, on a touch screen, its buttons: again, and leave.
pub fn run_over_at(screen: Rect, k: f32) -> (Pos2, [Rect; 2]) {
    let c = screen.center() - EVec2::new(0.0, 40.0 * k);
    let button = |side: f32| Rect::from_center_size(c + EVec2::new(side * 92.0 * k, 76.0 * k), EVec2::new(168.0, 46.0) * k);
    (c, [button(-1.0), button(1.0)])
}

/// Where a trial's goal is: a pulsing ring on each place in view, and an arrow at the screen's
/// edge toward each one out of it.
fn place_marks(p: &egui::Painter, piles: &[Vec3], proj: &Projector, inner: Rect, time: f32) {
    let gold = Color32::from_rgb(255, 210, 90);
    let pulse = 1.0 + 0.15 * (time * 6.0).sin();
    for &at in piles {
        match proj.to_screen(at).filter(|s| inner.contains(*s)) {
            Some(s) => {
                p.circle_stroke(s, 16.0 * pulse, Stroke::new(3.0, gold));
                p.circle_stroke(s, 16.0 * pulse, Stroke::new(6.0, Color32::from_rgba_unmultiplied(255, 210, 90, 50)));
            }
            None => {
                // Off screen: an arrow on the edge, pointing the way.
                let c = proj.vp * at.extend(1.0);
                let n = if c.w.abs() > 1e-3 { c.truncate() / c.w.abs() } else { c.truncate() };
                let dir = EVec2::new(n.x, -n.y);
                let Some(dir) = (dir.length() > 1e-4).then(|| dir.normalized()) else { continue };
                let half = inner.size() * 0.5;
                let t = (half.x / dir.x.abs().max(1e-4)).min(half.y / dir.y.abs().max(1e-4));
                let tip = inner.center() + dir * t;
                let side = EVec2::new(-dir.y, dir.x);
                let pts = vec![tip, tip - dir * 18.0 + side * 9.0, tip - dir * 18.0 - side * 9.0];
                p.add(egui::Shape::convex_polygon(pts, gold, Stroke::new(1.5, Color32::from_black_alpha(200))));
            }
        }
    }
}

/// A soft dark patch in the top left corner, gone by `size`.
fn corner_shade(p: &egui::Painter, size: EVec2) {
    let mut m = egui::Mesh::default();
    let (across, down) = ([(0.0, 1.0), (0.8, 0.9), (1.3, 0.0)], [(0.0, 1.0), (0.8, 0.9), (1.35, 0.0)]);
    for (y, b) in down {
        for (x, a) in across {
            let at = p.clip_rect().min + EVec2::new(size.x * x, size.y * y);
            m.colored_vertex(at, Color32::from_black_alpha((125.0 * a * b) as u8));
        }
    }
    for row in 0..2u32 {
        for col in 0..2u32 {
            let i = row * 3 + col;
            m.add_triangle(i, i + 1, i + 3);
            m.add_triangle(i + 1, i + 4, i + 3);
        }
    }
    p.add(m);
}

/// Until when a level's intro banner is up (seconds of the level): it makes way for the first fight.
pub(crate) fn intro_time(l: &LevelView, touch: bool) -> f32 {
    let most = if touch { 9.0 } else { 6.0 };
    l.fought_at.map_or(most, |t| most.min(t + 1.0))
}

/// The level: its card (top left), the intro banner, and the map (top right; M for a big one).
/// The map turns with the camera, shows only rooms the hero has been in, and marks shrines,
/// gates, chests, wells, totems, the portal and the way down.
fn level_hud(
    p: &egui::Painter,
    g: &GameFrame,
    l: &LevelView,
    proj: &Projector,
    screen: Rect,
    panels: &[Rect],
    big: bool,
    mut swipes: Option<&mut Swipes>,
) {
    let touch = swipes.is_some();
    let (k, m) = if touch { touch_scale(screen) } else { (1.0, 14.0) };
    // Where, and what to do there (on touch screens the place is under the bars and the
    // mechanics are in the banner).
    if !touch {
        // (A little dark behind it: ice and sand are as bright as the letters.)
        let rows = 2 + l.mechanics.len() + l.omen.is_some() as usize;
        corner_shade(p, EVec2::new(340.0, 72.0 + rows as f32 * 18.0));
        let tint = if l.endless { Color32::from_rgb(214, 190, 255) } else { GOLD };
        text(p, Pos2::new(18.0, 14.0), Align2::LEFT_TOP, &l.name, crate::fonts::title(21.0), tint);
        text(
            p,
            Pos2::new(19.0, 42.0),
            Align2::LEFT_TOP,
            place_label(g, l),
            FontId::proportional(13.0),
            Color32::from_white_alpha(170),
        );
        let (goal, color) = if l.exit_open || l.boss_name.is_empty() {
            (t!("hud.goal.exit"), INK)
        } else {
            (t!("hud.sealed", boss = &l.boss_name), Color32::from_rgb(255, 146, 112))
        };
        let y = 66.0;
        // (Not while the guardian's bar is up: that says it, and where the line would go.)
        if g.boss.is_none() {
            self::goal(p, Pos2::new(19.0, y), goal, 15.0, color);
        }
        // The bounty, and how far along it is.
        if let Some((what, done, need)) = g.hero.as_ref().and_then(|h| h.bounty.as_ref()) {
            let line = t!("bounty.goal", what = what.as_str(), done = *done, need = *need);
            text(
                p,
                Pos2::new(37.0, y + 23.0),
                Align2::LEFT_TOP,
                line,
                FontId::proportional(13.5),
                Color32::from_rgb(255, 214, 140),
            );
        }
        let y = y + 20.0;
        // The omen over it, for as long as it lasts.
        let y = match &l.omen {
            Some((name, about, color)) => {
                let color = Color32::from_hex(color).unwrap_or(GOLD);
                let line = t!("hud.mechanic", name = name, hint = about);
                text(p, Pos2::new(37.0, y + 22.0), Align2::LEFT_TOP, line, FontId::proportional(13.5), color);
                y + 19.0
            }
            None => y,
        };
        // What is special here, while the level is new (and on the big map).
        let a = if big { 1.0 } else { ((40.0 - l.time) / 3.0).clamp(0.0, 1.0) };
        if a > 0.0 {
            for (i, (name, hint)) in l.mechanics.iter().enumerate() {
                let at = Pos2::new(37.0, y + 24.0 + i as f32 * 18.0);
                let color = Color32::from_white_alpha((215.0 * a) as u8);
                text(p, at, Align2::LEFT_TOP, t!("hud.mechanic", name = name, hint = hint), FontId::proportional(13.0), color);
            }
        }
    }
    // Intro banner for the first seconds (touch screens: a little longer, with the level's
    // mechanics, and it swipes away).
    let shown = intro_time(l, touch);
    if l.time < shown {
        let a = ((shown - l.time) / 1.5).clamp(0.0, 1.0) * (l.time / 0.4).clamp(0.0, 1.0);
        let (title, sub_size) = if touch { (28.0 * k, 13.0 * k) } else { (42.0, 17.0) };
        // (On a phone clear of the hero in the middle and what stands around: under the map and a
        // message, or between the corners of a wide one.)
        let wide = screen.width() > screen.height();
        let top = match (touch, wide) {
            (false, _) => 224.0,
            (true, true) => screen.height() * 0.2 + 34.0 * k,
            (true, false) => (m + 144.0 * k).max(screen.height() * 0.2 + 16.0 * k) + 30.0 * k,
        };
        let mut c = screen.center_top() + EVec2::new(0.0, top);
        let mut q = p.clone();
        let rows = if touch { l.mechanics.len() as f32 } else { 0.0 };
        let rect = Rect::from_center_size(
            c + EVec2::new(0.0, 14.0 * k + rows * 8.0 * k),
            EVec2::new((screen.width() - 40.0).min(560.0 * k), 64.0 * k + rows * 16.0 * k),
        );
        let place = match swipes.as_deref_mut() {
            Some(s) => s.place(egui::Id::new("level_intro"), crate::touch::key((&l.name, &l.label)), rect),
            None => Some(crate::touch::Place { offset: EVec2::ZERO, alpha: 1.0 }),
        };
        if let Some(pl) = place {
            q.multiply_opacity(pl.alpha * a);
            c += pl.offset;
            banner(&q, c, &l.name, title, Color32::from_rgb(255, 220, 160));
            let sub = Color32::from_rgba_unmultiplied(235, 225, 210, 230);
            let width = (screen.width() - if touch && wide { 270.0 * k } else { 32.0 }).min(620.0 * k);
            let mut end = paragraph(&q, c + EVec2::new(0.0, title * 0.62), &l.about, sub_size, width, sub);
            if let Some((name, about, color)) = &l.omen {
                let line = t!("hud.mechanic", name = name, hint = about);
                let color = Color32::from_hex(color).unwrap_or(GOLD);
                end = paragraph(&q, Pos2::new(c.x, end + 3.0 * k), &line, sub_size, width, color);
            }
            if touch {
                for (i, (name, hint)) in l.mechanics.iter().enumerate() {
                    text(
                        &q,
                        Pos2::new(c.x, end + (i as f32 + 0.8) * 16.0 * k),
                        Align2::CENTER_CENTER,
                        t!("hud.mechanic", name = name, hint = hint),
                        FontId::proportional(11.5 * k),
                        Color32::from_white_alpha(190),
                    );
                }
            }
        }
    }
    // The map: turned like the camera (world axes projected around the hero). (On an upright phone its place is the
    // guardian's bar's, while they fight.)
    if touch && !big && g.boss.is_some() && screen.width() < screen.height() {
        return;
    }
    let Some(hero) = g.my_hero() else { return };
    let (Some(o), Some(ex), Some(ez)) =
        (proj.to_screen(hero.feet), proj.to_screen(hero.feet + Vec3::X), proj.to_screen(hero.feet + Vec3::Z))
    else {
        return;
    };
    let ax = (ex - o).normalized();
    let az = (ez - o).normalized();
    let (size, mut center) = if big {
        let s = (screen.height() * if touch { 0.82 } else { 0.7 }).min(screen.width() * 0.6);
        (s, screen.center())
    } else if touch {
        // Under the buttons in the top right, clear of the buttons round the corner below.
        let s = 100.0 * k;
        (s, Pos2::new(screen.right() - m - s * 0.5, screen.top() + m + 44.0 * k + s * 0.5))
    } else {
        let corner = Rect::from_center_size(Pos2::new(screen.right() - 125.0, 125.0), EVec2::splat(210.0));
        (210.0, Pos2::new(beside(corner, panels, screen), 125.0))
    };
    let mut p = p.clone();
    if let Some(s) = swipes {
        // The minimap swipes away (a map button brings it back); a tap opens the big map, and
        // the big map closes with a tap or a swipe.
        let id = egui::Id::new(if big { "big_map" } else { "minimap" });
        let Some(pl) = s.place(id, 0, Rect::from_center_size(center, EVec2::splat(size))) else { return };
        center += pl.offset;
        p.multiply_opacity(pl.alpha);
    }
    let p = &p;
    let area = Rect::from_center_size(center, EVec2::splat(size));
    p.rect_filled(area, 8.0, Color32::from_black_alpha(if big { 150 } else { 120 }));
    // Scale: the whole level fits the big map; the minimap shows 90 m around the hero.
    let (mut lo, mut hi) = (glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN));
    for r in &l.rooms {
        lo = lo.min(r.rect.min);
        hi = hi.max(r.rect.max);
    }
    let (focus, span) =
        if big { ((lo + hi) * 0.5, (hi - lo).max_element() * 1.05) } else { (glam::Vec2::new(hero.feet.x, hero.feet.z), 90.0) };
    let k = size / span.max(1.0);
    let to = |x: f32, z: f32| -> Pos2 { center + (ax * (x - focus.x) + az * (z - focus.y)) * k };
    let clip = p.with_clip_rect(area.shrink(2.0));
    let quad = |r: &pav_core::arpg::levelgen::Rect, fill: Color32, stroke: Stroke| {
        let pts = vec![to(r.min.x, r.min.y), to(r.max.x, r.min.y), to(r.max.x, r.max.y), to(r.min.x, r.max.y)];
        clip.add(Shape::convex_polygon(pts, fill, stroke));
    };
    for c in &l.corridors {
        quad(c, Color32::from_rgba_unmultiplied(150, 140, 120, 150), Stroke::NONE);
    }
    for r in l.rooms.iter().filter(|r| r.seen) {
        quad(&r.rect, Color32::from_rgba_unmultiplied(120, 110, 95, 140), Stroke::new(1.2, Color32::from_rgb(210, 190, 150)));
    }
    for m in &l.marks {
        let at = to(m.pos.x, m.pos.y);
        let (c, r) = match m.kind {
            MarkKind::Portal => (Color32::from_rgb(110, 200, 255), 4.5),
            MarkKind::Exit => {
                if m.active {
                    (Color32::from_rgb(255, 210, 110), 6.0)
                } else {
                    (Color32::from_rgb(230, 60, 50), 6.0)
                }
            }
            MarkKind::Shrine => (Color32::from_rgb(120, 255, 200), 3.5),
            MarkKind::Gate => (Color32::from_rgb(180, 120, 255), 4.0),
            MarkKind::Chest => (Color32::from_rgb(170, 90, 255), 4.0),
            MarkKind::Well => (Color32::from_rgb(255, 140, 60), 3.5),
            MarkKind::Totem => (Color32::from_rgb(150, 230, 90), 3.0),
        };
        let c = if m.active { c } else { c.gamma_multiply(0.35) };
        if m.kind == MarkKind::Exit {
            clip.add(Shape::convex_polygon(
                vec![at + EVec2::new(0.0, -r), at + EVec2::new(r, 0.0), at + EVec2::new(0.0, r), at + EVec2::new(-r, 0.0)],
                c,
                Stroke::new(1.0, Color32::BLACK),
            ));
        } else {
            clip.circle(at, r, c, Stroke::new(1.0, Color32::from_black_alpha(200)));
        }
    }
    // Monsters the hero is fighting, and the hero.
    for a in g.actors.iter().filter(|a| a.team == Team::Monster && !a.dead && a.aggro) {
        let r = if a.rarity >= Rarity::Rare { 2.6 } else { 1.6 };
        clip.circle_filled(to(a.feet.x, a.feet.z), r, Color32::from_rgb(230, 70, 60));
    }
    let h = to(hero.feet.x, hero.feet.z);
    clip.circle(h, 4.0, Color32::WHITE, Stroke::new(1.5, Color32::BLACK));
    p.rect_stroke(area, 8.0, Stroke::new(1.0, Color32::from_white_alpha(60)), egui::StrokeKind::Inside);
    if !big && !touch {
        rich(
            p,
            area.center_bottom() + EVec2::new(0.0, 4.0),
            Align2::CENTER_TOP,
            &pav_core::t_rich!("hud.map_key"),
            12.0,
            Color32::from_white_alpha(170),
        );
    }
}

/// How strong foes are, to choose from (pause menu): which it is, and what each asks and pays. Returns another one picked.
pub fn hardness_ui(ui: &mut egui::Ui, now: Hardness) -> Option<Hardness> {
    let percent = |k: f32| (k * 100.0).round() as i64;
    let (w, mut picked) = (ui.available_width(), None);
    for h in Hardness::ALL {
        let on = h == now;
        let (ink, small) =
            if on { (Color32::BLACK, Color32::from_black_alpha(200)) } else { (INK, Color32::from_white_alpha(170)) };
        let about = match h {
            Hardness::Normal => String::new(),
            _ => t!("difficulty.about", foes = percent(h.strength()), pays = percent(h.pays())),
        };
        // (Its name, and under it what it asks and pays, in the middle: a button's own words can't be of two sizes there.)
        let lay = |text: String, size: f32, color: Color32| {
            let mut job = egui::text::LayoutJob::simple(text, FontId::proportional(size), color, w - 20.0);
            job.halign = egui::Align::Center;
            ui.painter().layout_job(job)
        };
        let (name, about) = (lay(t!(&format!("difficulty.{}", h.name())), 20.0, ink), lay(about, 13.5, small));
        let under = if h == Hardness::Normal { 0.0 } else { about.size().y + 2.0 };
        let high = name.size().y + under;
        let button = egui::Button::new("").fill(if on { GOLD } else { ui.visuals().widgets.inactive.weak_bg_fill });
        let r = ui.add_sized([w, (high + 14.0).max(44.0)], button);
        let top = r.rect.center_top() + EVec2::new(0.0, (r.rect.height() - high) * 0.5);
        let below = top + EVec2::new(0.0, name.size().y + 2.0);
        ui.painter().galley(top, name, ink);
        if under > 0.0 {
            ui.painter().galley(below, about, small);
        }
        if r.clicked() && !on {
            picked = Some(h);
        }
    }
    picked
}
