//! Draws a game's own screen (`pav_core::games::screen`): its HUD and its menu.

use egui::{Align2, Color32, FontId, Rect, RichText, Shape, Stroke, Vec2 as EVec2};
use pav_core::games::screen::{Anchor, Draw, Menu, Place, Screen};

use crate::arpg_ui::{Projector, text};
use crate::pointing::Pointing;

/// Draws it, with `of` for its menu (`Screen::menu`, or none where the game has no say in what
/// comes next: a round on 52in1); returns the row the player took (from 1) and which way they
/// turned it. Its buttons are `pointing`'s, `mouse` where that points.
pub fn draw(
    ctx: &egui::Context,
    s: &Screen,
    of: Option<&Menu>,
    proj: &Projector,
    pointing: &mut Pointing,
    mouse: Option<egui::Pos2>,
) -> Option<(u8, i8)> {
    let screen = ctx.content_rect();
    let k = (screen.height() / 720.0).min(screen.width() / 480.0);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("game_screen")));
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
                text(&p, at, align, t, font(size * k * fit), color);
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
    of.and_then(|m| menu(ctx, m, screen))
}

/// How far down the top centre is taken by a game's own words and bars (points): a message goes under them.
pub fn top_taken(ctx: &egui::Context, s: &Screen) -> f32 {
    let screen = ctx.content_rect();
    let k = (screen.height() / 720.0).min(screen.width() / 480.0);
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
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("game_screen"))).rect_filled(
        screen,
        0.0,
        Color32::from_black_alpha(120),
    );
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
