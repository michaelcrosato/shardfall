//! What a game's own screen offers to take (`pav_core::games::screen::Button`): boxes on the screen or
//! beside a thing of the world, and spots on the ground. Here they are drawn, found under a mouse or a
//! finger, and gone through with the pad, which has no pointer: its stick and D-pad go to the nearest one
//! that way, and a ring shows where it is.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2 as EVec2};
use glam::{Vec2, Vec3};
use pav_core::games::screen::{Anchor, Button, Place, Screen};
use pav_core::input::{InputFrame, buttons};

use crate::Device;
use crate::arpg_ui::{GOLD, Projector};

/// How long the stick is held before it goes on to the next, and how long between the ones after.
const FIRST: f32 = 0.34;
const NEXT: f32 = 0.14;
/// The least a finger has to hit (points each way from the middle).
const FINGER: f32 = 24.0;

/// A button as it was drawn.
#[derive(Clone, Debug)]
struct Placed {
    id: u16,
    at: Pos2,
    /// A box, or the rim of a spot on the ground.
    rect: Rect,
    rim: Vec<Pos2>,
    /// Where that is in the world.
    ground: Option<Vec3>,
    shut: bool,
}

/// Where the others at this machine are on their screens, by seat: each goes about with a pad of their own.
pub type Pointings = BTreeMap<u32, Pointing>;

/// What a press fell on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Take(u16),
    /// Something that can't be taken now.
    Shut,
}

#[derive(Default)]
pub struct Pointing {
    placed: Vec<Placed>,
    /// Where the pad is, and where that was on the screen.
    on: u16,
    at: Pos2,
    seen: BTreeSet<u16>,
    /// Seconds until a held stick goes on.
    wait: Option<f32>,
    /// The arrow keys went to `on`, and the mouse hasn't moved since.
    keys: bool,
    mouse: Option<Pos2>,
}

impl Pointing {
    /// Whether there is anything to take.
    pub fn any(&self) -> bool {
        !self.placed.is_empty()
    }

    fn found(&self, p: Pos2, finger: bool) -> Option<&Placed> {
        let box_at = |b: &Placed| match finger {
            true => Rect::from_center_size(b.at, b.rect.size().max(EVec2::splat(2.0 * FINGER))),
            false => b.rect,
        };
        let near = |a: &&Placed, b: &&Placed| a.at.distance(p).total_cmp(&b.at.distance(p));
        // (A box lies over the ground.)
        let boxed = self.placed.iter().filter(|b| b.rim.is_empty() && box_at(b).contains(p)).min_by(near);
        boxed.or_else(|| self.placed.iter().filter(|b| !b.rim.is_empty() && within(&b.rim, p)).min_by(near))
    }

    /// What is under a place of the screen, as last drawn.
    pub fn press(&self, p: Pos2, finger: bool) -> Option<Hit> {
        self.found(p, finger).map(|b| if b.shut { Hit::Shut } else { Hit::Take(b.id) })
    }

    /// The id of what is there, shut or not (0: nothing).
    pub fn over(&self, p: Pos2) -> u16 {
        self.found(p, false).map_or(0, |b| b.id)
    }

    /// Where the pad is (0: nowhere), and what it would take.
    pub fn on(&self) -> u16 {
        self.on
    }

    pub fn take(&self) -> Option<Hit> {
        self.placed.iter().find(|b| b.id == self.on).map(|b| if b.shut { Hit::Shut } else { Hit::Take(b.id) })
    }

    /// Where a spot on the ground is in the world.
    pub fn ground(&self, id: u16) -> Option<Vec3> {
        self.placed.iter().find(|b| b.id == id)?.ground
    }

    /// Whether the player goes from one to the next (by pad, or by keys) instead of pointing.
    pub fn led(&self, device: Device) -> bool {
        device == Device::Gamepad || device == Device::KeyboardMouse && self.keys
    }

    /// The pad's stick, D-pad or the arrow keys, `push`ed right and up: goes on when it is time; whether it
    /// went.
    pub fn steer(&mut self, push: Vec2, dt: f32) -> bool {
        if push.length() < 0.5 {
            self.wait = None;
            return false;
        }
        let due = match &mut self.wait {
            None => {
                self.wait = Some(FIRST);
                true
            }
            Some(w) => {
                *w -= dt;
                let due = *w <= 0.0;
                if due {
                    *w = NEXT;
                }
                due
            }
        };
        due && self.go(EVec2::new(push.x, -push.y).normalized())
    }

    /// To the nearest one that way (right and down).
    fn go(&mut self, way: EVec2) -> bool {
        let from = self.at;
        let cost = |b: &Placed| {
            let to = b.at - from;
            let (ahead, aside) = (to.dot(way), (to.x * way.y - to.y * way.x).abs());
            (b.id != self.on && ahead > 2.0 && aside < ahead * 2.5).then_some(ahead + aside * 1.8)
        };
        let next = self.placed.iter().filter_map(|b| Some((cost(b)?, b.id, b.at))).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, id, at)) = next else { return false };
        (self.on, self.at, self.keys) = (id, at, true);
        true
    }

    /// The button a press of the pad or a key goes to by its own action or key, and the bits that were meant for
    /// it. `typed`: whether a key of that name went down, and the actions bound to it.
    pub fn by_key(&self, s: &Screen, pressed: u32, typed: impl Fn(&str) -> Option<u32>) -> Option<(Hit, u32)> {
        s.buttons.iter().filter(|b| !b.key.is_empty()).find_map(|b| {
            let bits = match bit(&b.key) {
                0 => typed(&b.key)?,
                bit => (bit & pressed != 0).then_some(bit)?,
            };
            Some((if b.shut { Hit::Shut } else { Hit::Take(b.id) }, bits))
        })
    }

    /// Another player's pad on this screen, for a frame: the stick and the D-pad (`push`, right and up) go from one to the
    /// next, Cross takes what it is on, and an action of a button's own that one. What it meant for the screen goes into
    /// `input.raw`, and is no longer a press in the world.
    pub fn by_pad(&mut self, s: &Screen, input: &mut InputFrame, push: Vec2, dt: f32) {
        let mut hit = self.by_key(s, input.pressed, |_| None);
        if s.points {
            self.steer(push.clamp_length_max(1.0), dt);
            if hit.is_none() && input.pressed & buttons::JUMP != 0 {
                hit = self.take().map(|h| (h, buttons::JUMP));
            }
            input.raw.over = self.on;
        }
        let Some((hit, bits)) = hit else { return };
        (input.held, input.pressed) = (input.held & !bits, input.pressed & !bits);
        if let Hit::Take(id) = hit {
            input.raw.taken = id;
        }
    }

    /// Another player's place among what `shown` has on the screen they share: a ring in their colour.
    pub fn mark(&mut self, p: &Painter, s: &Screen, shown: &Pointing, k: f32, nth: usize, color: Color32) {
        self.placed.clone_from(&shown.placed);
        self.settle(s, p.clip_rect().center());
        let Some(q) = self.placed.iter().find(|q| q.id == self.on) else { return };
        // (Two on the same one are both to be seen.)
        let out = (5.0 + 4.0 * nth as f32) * k;
        match q.rim.is_empty() {
            true => drop(p.rect_stroke(q.rect.expand(out), 8.0 * k + out, Stroke::new(3.0 * k, color), egui::StrokeKind::Middle)),
            false => {
                let rim = q.rim.iter().map(|c| *c + (*c - q.at).normalized() * out).collect();
                p.add(Shape::closed_line(rim, Stroke::new(3.0 * k, color)));
            }
        }
    }

    /// Draws them over the game's HUD, a point of it `k` of ours. `mouse`: where that is, if it is used. `pause`:
    /// how much of the top right corner a touch screen's pause button has.
    pub fn draw(&mut self, p: &Painter, s: &Screen, proj: &Projector, k: f32, mouse: Option<Pos2>, pause: f32) {
        let screen = p.clip_rect();
        self.placed.clear();
        for b in &s.buttons {
            let Some(at) = place(b.place, proj, screen) else { continue };
            match (b.ground, b.place) {
                (Some(reach), Place::World(w)) => {
                    if let Some(rim) = rim(w, reach, proj) {
                        let rect = Rect::from_points(&rim);
                        self.placed.push(Placed { id: b.id, at, rect, rim, ground: Some(w), shut: b.shut });
                    }
                }
                _ => {
                    let corner = matches!(b.place, Place::Screen(Anchor::TopRight, ..));
                    let at = at - EVec2::X * if corner { pause } else { 0.0 };
                    let mut rect = Rect::from_center_size(at + EVec2::new(b.off.0, b.off.1) * k, EVec2::new(b.w, b.h) * k);
                    // (Whole on the screen, whatever it stands beside.)
                    let inner = screen.shrink(6.0 * k);
                    let by = |lo: f32, hi: f32, a: f32, b: f32| if lo < a { a - lo } else { (b - hi).min(0.0) };
                    rect = rect.translate(EVec2::new(
                        by(rect.left(), rect.right(), inner.left(), inner.right()),
                        by(rect.top(), rect.bottom(), inner.top(), inner.bottom()),
                    ));
                    self.placed.push(Placed { id: b.id, at: rect.center(), rect, rim: Vec::new(), ground: None, shut: b.shut });
                }
            }
        }
        self.settle(s, screen.center());
        let (device, style) = crate::controls::current();
        if mouse != self.mouse {
            (self.mouse, self.keys) = (mouse, false);
        }
        // Where the pad is, or what the mouse points at.
        let led = s.points && self.led(device);
        let over = mouse.filter(|_| !led).map_or(0, |m| self.over(m));
        let on = if led { self.on } else { 0 };
        for q in self.placed.iter().filter(|q| !q.rim.is_empty() && (q.id == over || q.id == on)) {
            p.add(Shape::closed_line(q.rim.clone(), Stroke::new(6.0 * k, Color32::from_black_alpha(90))));
            p.add(Shape::closed_line(q.rim.clone(), Stroke::new(3.0 * k, GOLD)));
        }
        for q in self.placed.iter().filter(|q| q.rim.is_empty()) {
            let Some(b) = s.buttons.iter().find(|b| b.id == q.id) else { continue };
            boxed(p, b, q.rect, k, q.id == over || q.id == on);
            let glyphs = match (b.key.is_empty(), q.id == on) {
                (false, _) => crate::controls::glyphs(&b.key, device),
                (true, true) => crate::controls::glyphs("confirm", device),
                _ => Vec::new(),
            };
            if !glyphs.is_empty() && !b.shut {
                crate::glyph::draw_all(p, q.rect.left_top() + EVec2::new(-7.0, 2.0) * k, &glyphs, 22.0 * k, style);
            }
        }
    }

    /// The pad goes to one that asks for it as it appears, and to the nearest when its own is gone.
    fn settle(&mut self, s: &Screen, middle: Pos2) {
        let new = s.buttons.iter().find(|b| b.first && !self.seen.contains(&b.id));
        if let Some(q) = new.and_then(|b| self.placed.iter().find(|q| q.id == b.id)) {
            self.on = q.id;
        }
        self.seen = s.buttons.iter().map(|b| b.id).collect();
        let here = self.placed.iter().find(|q| q.id == self.on);
        let from = if self.at == Pos2::ZERO { middle } else { self.at };
        let near = |q: &&Placed| q.at.distance(from);
        match here.or_else(|| self.placed.iter().min_by(|a, b| near(a).total_cmp(&near(b)))) {
            Some(q) => (self.on, self.at) = (q.id, q.at),
            None => self.on = 0,
        }
    }
}

/// The input bit of an action a button can name.
fn bit(action: &str) -> u32 {
    match action {
        "jump" => buttons::JUMP,
        "bomb" => buttons::USE,
        "crouch" => buttons::CROUCH,
        "crawl" => buttons::CRAWL,
        "interact" => buttons::INTERACT,
        "alt" => buttons::FOCUS,
        _ => 0,
    }
}

fn place(at: Place, proj: &Projector, screen: Rect) -> Option<Pos2> {
    match at {
        Place::Screen(a, x, y) => {
            let (u, v) = a.share();
            Some(screen.min + screen.size() * EVec2::new(u, v) + EVec2::new(x, y))
        }
        Place::World(w) | Place::Edge(w) => proj.to_screen(w),
    }
}

/// A circle on the ground as it looks from the camera (None behind it).
pub(crate) fn rim(at: Vec3, reach: f32, proj: &Projector) -> Option<Vec<Pos2>> {
    const N: usize = 48;
    (0..N)
        .map(|i| {
            let (s, c) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            proj.anywhere(at + Vec3::new(c * reach, 0.04, s * reach))
        })
        .collect()
}

/// Whether a point is inside a ring of points.
fn within(rim: &[Pos2], p: Pos2) -> bool {
    let (mut inside, mut last) = (false, rim[rim.len() - 1]);
    for &c in rim {
        if (c.y > p.y) != (last.y > p.y) && p.x < (last.x - c.x) * (p.y - c.y) / (last.y - c.y) + c.x {
            inside = !inside;
        }
        last = c;
    }
    inside
}

fn boxed(p: &Painter, b: &Button, r: Rect, k: f32, lit: bool) {
    let edge = Color32::from_hex(&b.color).unwrap_or(GOLD);
    let round = 8.0 * k;
    let fill =
        if lit { Color32::from_rgba_unmultiplied(58, 50, 66, 238) } else { Color32::from_rgba_unmultiplied(24, 21, 30, 222) };
    if lit {
        p.rect_filled(r.expand(4.0 * k), round + 4.0 * k, GOLD.gamma_multiply(0.45));
    }
    p.rect_filled(r, round, fill);
    let edge = if b.shut { edge.gamma_multiply(0.4) } else { edge };
    p.rect_stroke(r, round, Stroke::new(2.0 * k, edge), egui::StrokeKind::Inside);
    let ink = |a: u8| Color32::from_white_alpha(if b.shut { a / 2 } else { a });
    let line = |text: &str, y: f32, size: f32, font: fn(f32) -> FontId, color: Color32| {
        // (Made to fit: another language says it longer.)
        let wide = p.layout_no_wrap(text.to_string(), font(size), color).size().x;
        let fit = ((r.width() - 14.0 * k) / wide.max(1.0)).min(1.0);
        p.text(Pos2::new(r.center().x, r.top() + r.height() * y), Align2::CENTER_CENTER, text, font(size * fit), color);
    };
    // (On a phone as large as the button takes, and never too small to read.)
    let size = |share: f32, least: f32, most: f32| (r.height() * share).min(most * k).max(least);
    if b.about.is_empty() {
        line(&b.label, 0.5, size(0.42, 12.0, 24.0), crate::fonts::title, ink(245));
    } else {
        line(&b.label, 0.34, size(0.34, 12.0, 21.0), crate::fonts::title, ink(245));
        line(&b.about, 0.72, size(0.27, 10.5, 16.0), FontId::proportional, ink(210));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looking straight down from 10 m on a screen of 1000 by 500, 20 by 10 m of ground.
    fn above() -> Projector {
        use glam::camera::rh::{proj::directx::orthographic, view::look_at_mat4};
        let view = look_at_mat4(Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO, Vec3::NEG_Z);
        Projector { vp: orthographic(-10.0, 10.0, -5.0, 5.0, 0.1, 50.0) * view, size: EVec2::new(1000.0, 500.0) }
    }

    fn drawn(q: &mut Pointing, s: &Screen) {
        drawn_beside(q, s, 0.0);
    }

    fn drawn_beside(q: &mut Pointing, s: &Screen, pause: f32) {
        let ctx = egui::Context::default();
        crate::fonts::install_embedded(&ctx, "en", &[]);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, EVec2::new(1000.0, 500.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            let p = ui.ctx().layer_painter(egui::LayerId::background());
            q.draw(&p, s, &above(), 1.0, None, pause);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn a_press_finds_a_box_before_the_ground_and_the_pad_goes_the_way_it_is_pushed() {
        let mut s = Screen { points: true, ..Default::default() };
        for (id, x, z) in [(10, -6.0, 0.0), (11, 0.0, 0.0), (12, 6.0, 0.5), (13, 0.0, 3.0)] {
            s.spot(id, Vec3::new(x, 0.0, z), 1.0);
        }
        s.button(1, Anchor::BottomCenter, 0.0, -60.0, 200.0, 40.0, "Go");
        let mut q = Pointing::default();
        drawn(&mut q, &s);
        // A metre is 50 points here; the middle of the ground is the middle of the screen.
        assert_eq!(q.press(Pos2::new(200.0, 250.0), false), Some(Hit::Take(10)));
        assert_eq!(q.press(Pos2::new(200.0, 310.0), false), None, "beside it");
        assert_eq!(q.press(Pos2::new(500.0, 430.0), false), Some(Hit::Take(1)), "the box, though a spot is there");
        assert_eq!(q.ground(12), Some(Vec3::new(6.0, 0.0, 0.5)));
        // By pad it begins nearest the middle. To the left; to the right, and once more; down to the spot below,
        // then the box.
        assert_eq!(q.on(), 11);
        let push = |q: &mut Pointing, x: f32, y: f32| {
            q.steer(Vec2::ZERO, 0.1);
            q.steer(Vec2::new(x, y), 0.016);
            q.on()
        };
        assert_eq!(push(&mut q, -1.0, 0.0), 10);
        assert_eq!([push(&mut q, 1.0, 0.0), push(&mut q, 1.0, 0.0), push(&mut q, 1.0, 0.0)], [11, 12, 12]);
        assert_eq!([push(&mut q, -1.0, 0.0), push(&mut q, 0.0, -1.0), push(&mut q, 0.0, -1.0)], [11, 13, 1]);
        // Held, it goes on after a moment, not at once.
        q.steer(Vec2::ZERO, 0.1);
        q.steer(Vec2::Y, 0.016);
        assert_eq!((q.on(), q.steer(Vec2::Y, 0.1)), (13, false));
        assert!(q.steer(Vec2::Y, 0.3));
        assert_eq!(q.on(), 11);
    }

    /// Another's pad goes about a screen it shares by itself: what it takes is theirs, and no press in the world.
    #[test]
    fn everybody_goes_about_with_their_own_pad() {
        let mut s = Screen { points: true, ..Default::default() };
        for (id, x) in [(10, -6.0), (11, 0.0), (12, 6.0)] {
            s.spot(id, Vec3::new(x, 0.0, 0.0), 1.0);
        }
        s.button(1, Anchor::BottomCenter, 0.0, -60.0, 200.0, 40.0, "Go").key("bomb");
        let (mut first, mut theirs) = (Pointing::default(), Pointing::default());
        drawn(&mut first, &s);
        let ctx = egui::Context::default();
        theirs.mark(&ctx.debug_painter(), &s, &first, 1.0, 0, Color32::RED);
        let press = |bits| InputFrame { held: bits | buttons::CROUCH, pressed: bits, ..Default::default() };
        let mut frame = |push: Vec2, bits: u32| {
            let mut input = press(bits);
            theirs.by_pad(&s, &mut input, push, 0.016);
            (input.raw.over, input.raw.taken, input.held, input.pressed)
        };
        assert_eq!(frame(Vec2::X, 0), (12, 0, buttons::CROUCH, 0), "to the right");
        assert_eq!(frame(Vec2::ZERO, buttons::JUMP), (12, 12, buttons::CROUCH, 0), "Cross takes it, and doesn't jump as well");
        assert_eq!(frame(Vec2::ZERO, buttons::USE).1, 1, "a button's own key");
        assert_eq!(first.on(), 11, "the first player's stays where it was");
    }

    /// A button's own key takes it: an action's, or one of the keyboard; and in the top right corner it stands
    /// clear of a touch screen's pause button.
    #[test]
    fn a_key_takes_its_button_and_the_pause_button_has_its_corner() {
        let mut s = Screen::default();
        s.button(1, Anchor::TopRight, -60.0, 30.0, 100.0, 40.0, "Faster").key("jump");
        s.button(2, Anchor::BottomCenter, 0.0, -60.0, 100.0, 40.0, "Bow").key("q");
        s.button(3, Anchor::BottomCenter, 120.0, -60.0, 100.0, 40.0, "Mortar").key("2").shut(true);
        let mut q = Pointing::default();
        drawn(&mut q, &s);
        let typed = |want: &'static str| move |name: &str| (name == want).then_some(buttons::USE);
        assert_eq!(q.by_key(&s, buttons::JUMP, typed("")), Some((Hit::Take(1), buttons::JUMP)));
        assert_eq!(q.by_key(&s, 0, typed("q")), Some((Hit::Take(2), buttons::USE)), "and not what Q does besides");
        assert_eq!(q.by_key(&s, 0, typed("2")).map(|h| h.0), Some(Hit::Shut));
        assert_eq!(q.by_key(&s, buttons::CROUCH, typed("w")), None);
        assert_eq!(crate::controls::glyphs("q", Device::KeyboardMouse).len(), 1);
        assert!(crate::controls::glyphs("q", Device::Gamepad).is_empty());
        let corner = Pos2::new(980.0, 30.0);
        assert_eq!(q.press(corner, false), Some(Hit::Take(1)));
        drawn_beside(&mut q, &s, 60.0);
        assert_eq!((q.press(corner, false), q.press(Pos2::new(900.0, 30.0), false)), (None, Some(Hit::Take(1))));
    }

    #[test]
    fn what_appears_can_ask_for_the_pad_and_what_goes_gives_it_back() {
        let mut s = Screen { points: true, ..Default::default() };
        s.spot(10, Vec3::new(-6.0, 0.0, 0.0), 1.0);
        s.spot(11, Vec3::new(6.0, 0.0, 0.0), 1.0);
        let mut q = Pointing::default();
        drawn(&mut q, &s);
        q.steer(Vec2::X, 0.016);
        drawn(&mut q, &s);
        assert_eq!(q.on(), 11);
        let mut with = s.clone();
        with.button_at(2, Vec3::new(6.0, 0.0, 0.0), 0.0, -70.0, 120.0, 40.0, "Build").first().shut(true);
        drawn(&mut q, &with);
        assert_eq!((q.on(), q.take()), (2, Some(Hit::Shut)));
        drawn(&mut q, &s);
        assert_eq!(q.on(), 11, "back to where it came up");
        // A button at the edge stays whole, and one a finger can hardly hit is easier for it.
        let mut edge = Screen::default();
        edge.button(3, Anchor::TopLeft, 0.0, 0.0, 30.0, 20.0, "x");
        drawn(&mut q, &edge);
        assert!(q.press(Pos2::new(34.0, 24.0), false) == Some(Hit::Take(3)) && q.press(Pos2::new(38.0, 36.0), false).is_none());
        assert_eq!(q.press(Pos2::new(38.0, 36.0), true), Some(Hit::Take(3)));
    }
}
