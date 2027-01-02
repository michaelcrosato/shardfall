//! Draws a game's own screen (`pav_core::games::screen`): its HUD and its menu.

use egui::{Align2, Color32, FontId, Rect, RichText, Shape, Stroke, Vec2 as EVec2};
use pav_core::games::screen::{Anchor, Draw, Menu, Place, Screen};

use crate::arpg_ui::{Projector, text};
use crate::pointing::{Pointing, Pointings};

const WHOLE: &str = "game_screen";

/// The part of the window a player's picture has: all of it, or beside others' (split screen).
pub struct Part {
    /// As they see it: its corner is at zero.
    rect: Rect,
    layer: egui::LayerId,
    /// Where that corner is in the window.
    corner: egui::Pos2,
}

impl Part {
    pub fn whole(ctx: &egui::Context) -> Self {
        Self { rect: ctx.content_rect(), layer: layer(WHOLE), corner: egui::Pos2::ZERO }
    }

    /// The `k`th player's, from 0, in pixels (`pav_render::renderer::parts`).
    pub fn of(ctx: &egui::Context, k: usize, pixels: [u32; 4]) -> Self {
        let [x, y, w, h] = pixels.map(|v| v as f32 / ctx.pixels_per_point());
        let layer = layer(&format!("game_screen_{k}"));
        ctx.set_transform_layer(layer, egui::emath::TSTransform::from_translation(EVec2::new(x, y)));
        Self { rect: Rect::from_min_size(egui::Pos2::ZERO, EVec2::new(w, h)), layer, corner: egui::pos2(x, y) }
    }

    fn painter(&self, ctx: &egui::Context) -> egui::Painter {
        ctx.layer_painter(self.layer).with_clip_rect(self.rect)
    }

    /// The first player's: all of the window, or in a split screen the part that is theirs.
    pub fn first(ctx: &egui::Context, beside: &[Beside]) -> Self {
        beside.first().map_or_else(|| Self::whole(ctx), |o| Self::of(ctx, 0, [0, 0, o.part[2], o.part[3]]))
    }

    /// The size of a point of a game's screen here: as 720 of them fill it from top to bottom, and 480 from side to side;
    /// in a quarter of a window a little larger, to be read.
    fn scale(&self) -> f32 {
        let k = (self.rect.height() / 720.0).min(self.rect.width() / 480.0);
        if self.layer == layer(WHOLE) { k } else { k.max(0.7) }
    }

    /// The middle of its upper edge in the window, and how wide it is.
    pub(crate) fn top(&self) -> (egui::Pos2, f32) {
        (self.corner + self.rect.center_top().to_vec2(), self.rect.width())
    }

    /// How points of the world get into it.
    pub fn projector(&self, vp: glam::Mat4) -> Projector {
        Projector { vp, size: self.rect.size() }
    }
}

fn layer(name: &str) -> egui::LayerId {
    egui::LayerId::new(egui::Order::Background, egui::Id::new(name))
}

/// A game's prompts (`Game::prompts`), in the device's own glyphs along the bottom of the first player's picture.
pub fn prompts(ctx: &egui::Context, part: &Part, prompts: &[(String, String)]) {
    let (device, style) = crate::controls::current();
    let all: Vec<crate::glyph::Prompt> = prompts
        .iter()
        .map(|(action, what)| crate::glyph::Prompt { glyphs: crate::controls::glyphs(action, device), label: what.clone() })
        .filter(|p| !p.glyphs.is_empty())
        .collect();
    if !all.is_empty() {
        let at = part.rect.center_bottom() - EVec2::new(0.0, 44.0);
        // (A line too long for the picture is made to fit it.)
        let size = 24.0 * (part.rect.width() / 560.0).min(1.0);
        crate::glyph::row(&part.painter(ctx), at, Align2::CENTER_BOTTOM, &all, size, style, Color32::WHITE);
    }
}

/// Another player's picture in a split screen: what is on it, through which camera, and where it is (pixels).
pub struct Beside<'a> {
    pub seat: u32,
    pub hud: &'a pav_core::frame::HudFrame,
    pub vp: glam::Mat4,
    pub part: [u32; 4],
}

/// The others' screens in a split screen, each with what their own pad is on, and the seams between all of them. (A menu
/// is the first player's to use, and only there.)
pub fn draw_beside(ctx: &egui::Context, others: &[Beside], pointings: &mut Pointings) {
    // (They play on pads, whatever the first has.)
    let (device, style) = crate::controls::current();
    crate::controls::set_current(crate::Device::Gamepad, style);
    for (k, o) in others.iter().enumerate() {
        let part = Part::of(ctx, k + 1, o.part);
        let (p, proj) = (part.painter(ctx), part.projector(o.vp));
        for (i, line) in o.hud.lines.iter().enumerate() {
            let at = egui::pos2(16.0, 14.0 + i as f32 * 24.0);
            text(&p, at, Align2::LEFT_TOP, line, FontId::monospace(18.0), Color32::WHITE);
        }
        if let Some(s) = &o.hud.screen {
            draw(ctx, &part, s, None, &proj, pointings.entry(o.seat).or_default(), None);
        }
    }
    crate::controls::set_current(device, style);
    let seams = ctx.layer_painter(layer("game_screen_seams"));
    for o in others {
        let [x, y, w, h] = o.part.map(|v| v as f32 / ctx.pixels_per_point());
        let r = Rect::from_min_size(egui::pos2(x, y), EVec2::new(w, h));
        for (a, b, there) in [(r.left_top(), r.left_bottom(), x > 0.0), (r.left_top(), r.right_top(), y > 0.0)] {
            if there {
                seams.line_segment([a, b], Stroke::new(4.0, Color32::BLACK));
            }
        }
    }
}

/// Where the others who play on the first player's screen are among its buttons: a ring each, in their colour.
pub fn marks(ctx: &egui::Context, part: &Part, s: &Screen, shown: &Pointing, others: &mut Pointings, color: fn(u32) -> Color32) {
    if s.points && s.menu.is_none() {
        let p = part.painter(ctx);
        others.iter_mut().enumerate().for_each(|(n, (seat, q))| q.mark(&p, s, shown, part.scale(), n, color(*seat)));
    }
}

/// Draws it into `part`, with `of` for its menu (`Screen::menu`, or none where the game has no say in what
/// comes next: a round on 52in1); returns the row the player took (from 1) and which way they
/// turned it. Its buttons are `pointing`'s, `mouse` where that points.
pub fn draw(
    ctx: &egui::Context,
    part: &Part,
    s: &Screen,
    of: Option<&Menu>,
    proj: &Projector,
    pointing: &mut Pointing,
    mouse: Option<egui::Pos2>,
) -> Option<(u8, i8)> {
    let (screen, k) = (part.rect, part.scale());
    let p = part.painter(ctx);
    let (device, style) = crate::controls::current();
    // (A touch screen's pause button has the top right corner.)
    let pause = if device == crate::Device::Touch { 60.0 * crate::arpg_ui::touch_scale(screen).0 } else { 0.0 };
    for i in &s.items {
        let color = Color32::from_hex(&i.color).unwrap_or(Color32::WHITE);
        // Where, and which way what is drawn grows from there.
        let (at, align, beyond) = match i.place {
            Place::Screen(a, x, y) => {
                let (u, v) = a.share();
                let clear = EVec2::new(if a == Anchor::TopRight { -pause } else { 0.0 }, 0.0);
                (screen.min + screen.size() * EVec2::new(u, v) + EVec2::new(x, y) * k + clear, align(a), None)
            }
            Place::World(w) => match proj.to_screen(w) {
                Some(at) => (at, Align2::CENTER_BOTTOM, None),
                None => continue,
            },
            Place::Edge(w) => {
                let inner = screen.shrink(34.0 * k);
                match proj.to_screen(w).filter(|a| inner.contains(*a)) {
                    Some(at) => (at, Align2::CENTER_BOTTOM, None),
                    None => {
                        let c = proj.vp * w.extend(1.0);
                        let n = if c.w.abs() > 1e-3 { c.truncate() / c.w.abs() } else { c.truncate() };
                        let dir = EVec2::new(n.x * inner.width(), -n.y * inner.height());
                        let Some(dir) = (dir.length() > 1e-4).then(|| dir.normalized()) else { continue };
                        let half = inner.size() * 0.5;
                        let t = (half.x / dir.x.abs().max(1e-4)).min(half.y / dir.y.abs().max(1e-4));
                        (inner.center() + dir * t, Align2::CENTER_CENTER, Some(dir))
                    }
                }
            }
        };
        let boxed = |w: f32, h: f32| align.anchor_size(at, EVec2::new(w, h) * k);
        let off = |(x, y): (f32, f32)| at + EVec2::new(x, y) * k;
        match &i.draw {
            Draw::Text { text: t, size, title } => {
                let font = |size: f32| if *title { crate::fonts::title(size) } else { FontId::proportional(size) };
                // (A line too long for the screen is made to fit it.)
                let wide = ctx.fonts_mut(|f| f.layout_no_wrap(t.clone(), font(size * k), color).size().x);
                let fit = (screen.width() * 0.96 / wide.max(1.0)).min(1.0);
                let (font, mut at) = (font(size * k * fit), at);
                // (What is said of something in the picture is in the picture, all of it; of something outside it nothing is.)
                if matches!(i.place, Place::World(_)) {
                    if !screen.contains(at) {
                        continue;
                    }
                    let size = ctx.fonts_mut(|f| f.layout_no_wrap(t.clone(), font.clone(), color).size());
                    let r = align.anchor_size(at, size);
                    at += crate::arpg_ui::inside(r, screen.shrink(4.0)).min - r.min;
                }
                text(&p, at, align, t, font, color);
            }
            Draw::Bar { w, h, value } => {
                let r = boxed(*w, *h);
                let round = r.height() * 0.4;
                p.rect_filled(r.expand(2.0 * k), round + 2.0, Color32::from_black_alpha(190));
                let mut full = r;
                full.set_width(r.width() * value.clamp(0.0, 1.0));
                p.rect_filled(full, round, color);
            }
            Draw::Box { w, h, round } => drop(p.rect_filled(boxed(*w, *h), round * k, color)),
            Draw::Circle { r } => drop(p.circle_filled(at, r * k, color)),
            Draw::Arc { r, from, to, width } => {
                let n = (((to - from).abs() * 64.0).ceil() as usize).max(2);
                let points = (0..=n)
                    .map(|i| {
                        let a = (from + (to - from) * i as f32 / n as f32) * std::f32::consts::TAU;
                        at + EVec2::new(a.sin(), -a.cos()) * (r * k)
                    })
                    .collect();
                p.add(Shape::line(points, Stroke::new(width * k, color)));
            }
            Draw::Line { x, y, width } => drop(p.line_segment([at, off((*x, *y))], Stroke::new(width * k, color))),
            Draw::Poly(c) => {
                p.add(Shape::convex_polygon(c.iter().map(|c| off(*c)).collect(), color, Stroke::NONE));
            }
            Draw::Button { action, size } => {
                let glyphs = crate::controls::glyphs(action, device);
                if !glyphs.is_empty() {
                    crate::glyph::draw_all(&p, at, &glyphs, size * k, style);
                }
            }
            Draw::Ring { reach, width } => {
                if let (Place::World(w), width) = (i.place, width * k)
                    && let Some(rim) = crate::pointing::rim(w, *reach, proj)
                {
                    p.add(Shape::closed_line(rim, Stroke::new(width, color)));
                }
            }
            Draw::Arrow { size } => match beyond {
                None => {
                    p.circle_stroke(at, size * k, Stroke::new(5.0 * k, Color32::from_black_alpha(120)));
                    p.circle_stroke(at, size * k, Stroke::new(3.0 * k, color));
                }
                Some(d) => {
                    let (l, side) = (size * k * 1.2, EVec2::new(-d.y, d.x) * (size * k * 0.6));
                    let points = vec![at + d * l * 0.5, at - d * l * 0.5 + side, at - d * l * 0.5 - side];
                    p.add(Shape::convex_polygon(points, color, Stroke::new(1.5, Color32::from_black_alpha(200))));
                }
            },
        }
    }
    // (Under a menu nothing else can be taken.)
    let mouse = mouse.filter(|_| of.is_none());
    pointing.draw(&p, s, proj, k, mouse, pause);
    of.and_then(|m| menu(ctx, m, ctx.content_rect()))
}

/// How far down the top centre is taken by a game's own words and bars (points): a message goes under them.
pub fn top_taken(part: &Part, s: &Screen) -> f32 {
    let k = part.scale();
    let end = |i: &pav_core::games::screen::Item| match (i.place, &i.draw) {
        (Place::Screen(Anchor::TopCenter, x, y), d) if x.abs() < 200.0 && y < 200.0 => match d {
            Draw::Text { size, .. } => y + size * 1.3,
            Draw::Bar { h, .. } | Draw::Box { h, .. } => y + h,
            _ => 0.0,
        },
        _ => 0.0,
    };
    s.items.iter().map(end).fold(0.0, f32::max) * k
}

fn align(a: Anchor) -> Align2 {
    match a {
        Anchor::TopLeft => Align2::LEFT_TOP,
        Anchor::TopCenter => Align2::CENTER_TOP,
        Anchor::TopRight => Align2::RIGHT_TOP,
        Anchor::Left => Align2::LEFT_CENTER,
        Anchor::Center => Align2::CENTER_CENTER,
        Anchor::Right => Align2::RIGHT_CENTER,
        Anchor::BottomLeft => Align2::LEFT_BOTTOM,
        Anchor::BottomCenter => Align2::CENTER_BOTTOM,
        Anchor::BottomRight => Align2::RIGHT_BOTTOM,
    }
}

fn menu(ctx: &egui::Context, m: &Menu, screen: Rect) -> Option<(u8, i8)> {
    ctx.layer_painter(layer("game_screen_dark")).rect_filled(screen, 0.0, Color32::from_black_alpha(120));
    let w = (screen.width() - 32.0).min(440.0);
    let mut taken = None;
    egui::Window::new("game_menu")
        .title_bar(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .min_width(w)
        .max_width(w)
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(&m.title).font(crate::fonts::title(30.0)).color(crate::arpg_ui::GOLD));
                if !m.about.is_empty() {
                    ui.label(RichText::new(&m.about).size(16.0));
                }
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(screen.height() - 140.0).show(ui, |ui| {
                for (n, c) in m.items.iter().enumerate() {
                    let n = n as u8 + 1;
                    let button = |t: &str, size: f32| egui::Button::new(RichText::new(t).size(size));
                    ui.add_enabled_ui(!c.off, |ui| match &c.value {
                        None => {
                            if ui.add_sized([w, 46.0], button(&c.label, 20.0)).clicked() {
                                taken = Some((n, 0));
                            }
                        }
                        Some(v) => {
                            ui.horizontal(|ui| {
                                let space = ui.spacing().item_spacing.x;
                                if ui.add_sized([44.0, 46.0], button("‹", 24.0)).clicked() {
                                    taken = Some((n, -1));
                                }
                                let middle = button(&format!("{}: {v}", c.label), 18.0);
                                if ui.add_sized([w - 88.0 - 2.0 * space, 46.0], middle).clicked() {
                                    taken = Some((n, 0));
                                }
                                if ui.add_sized([44.0, 46.0], button("›", 24.0)).clicked() {
                                    taken = Some((n, 1));
                                }
                            });
                        }
                    });
                }
            });
        });
    taken
}
