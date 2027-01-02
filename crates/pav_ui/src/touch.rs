//! Touch screens: phones and tablets.
//!
//! - A thumb anywhere on the open game is the move stick. It is invisible until touched; while
//!   held a faint ring shows where it started, and it follows a thumb that runs past its edge.
//! - The other thumb has a fan of round buttons in the corner: skills (tap: at the nearest foe;
//!   drag: aim by hand and release to cast, drag back onto the button to cancel; hold: keep
//!   casting), dodge, potion, and a "use" button that appears only when something is in reach.
//! - Attacks are automatic: the first skill strikes the nearest foe in reach, and while the
//!   stick is still the hero steps in to one that is fighting it ([`pick_target`]).
//! - Temporary things on screen (messages, banners, notes, the minimap) are swiped away
//!   ([`Swipes`]); a tap on the open game closes windows, and so does a flick across a window
//!   (sideways, quick: the passive tree, which pans by dragging, keeps it).
//! - A touch that lands on a window goes to egui as its pointer.
//!
//! Positions are egui points (CSS pixels in the browser).

use std::collections::HashMap;

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2 as EVec2};
use glam::{Vec2, Vec3};
use pav_core::arpg::GameFrame;
use pav_core::arpg::combat::Team;
use pav_core::input::buttons;
use web_time::Instant;

/// Something on screen a finger can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    /// A skill slot (0 is the left mouse button's; auto-attack uses it).
    Skill(u8),
    Dodge,
    Potion,
    /// Talk, trade, travel, descend: shown when something is in reach.
    Use,
    /// The pavilion: jump, throw a bomb, crouch, get in and out of vehicles.
    Jump,
    Bomb,
    Crouch,
    Interact,
    /// The hero's panels, the pause menu and the map.
    Bag,
    Menu,
    Map,
    /// A run in the trials is over: another one, or out.
    Again,
    Leave,
}

const SLOT_BITS: [u32; 6] =
    [buttons::PRIMARY, buttons::SECONDARY, buttons::SKILL3, buttons::SKILL4, buttons::SKILL5, buttons::SKILL6];

/// Movement past this (points) turns a skill tap into aiming by hand.
const DRAG_DEAD: f32 = 18.0;
/// A skill held this long without aiming keeps casting.
const HOLD: f32 = 0.32;
/// The stick's reach in points (full speed at its edge).
const STICK_R: f32 = 56.0;
/// How far a skill drag goes for a ground skill's full range.
const AIM_DRAG: f32 = 110.0;
/// How far a drag of a point turns the view (radians): across half a phone, three quarters round.
const LOOK: f32 = 0.011;
/// A flick that sends a window away: this far sideways (points), within `FLICK_TIME` seconds.
const FLICK: f32 = 110.0;
const FLICK_TIME: f32 = 0.45;
/// A tap: shorter than this and moving less than `TAP_SLOP`.
const TAP_TIME: f32 = 0.3;
const TAP_SLOP: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    Stick,
    Control(Control),
    Swipe(egui::Id),
    Egui,
    World,
}

#[derive(Clone, Debug)]
struct Finger {
    owner: Owner,
    start: Pos2,
    pos: Pos2,
    /// The stick's centre: where the thumb landed, dragged along when it runs past the edge.
    anchor: Pos2,
    t0: Instant,
    /// Frames it has been down for (a slow frame should not turn a tap into a press).
    frames: u32,
    /// Furthest it has been from where it started.
    travel: f32,
    /// The window it landed on (egui's layer), if any.
    layer: Option<egui::LayerId>,
    /// It landed on a slider: moving sideways slides it, never flicks the window away.
    slides: bool,
    /// On a skill: held long enough to keep casting it (so letting go is no tap).
    casts: bool,
}

impl Finger {
    fn age(&self) -> f32 {
        self.t0.elapsed().as_secs_f32()
    }
    /// Short: under `TAP_TIME`, or seen by no more than a frame.
    fn quick(&self) -> bool {
        self.age() < TAP_TIME || self.frames <= 1
    }
    fn tap(&self) -> bool {
        self.quick() && self.travel < TAP_SLOP
    }
    /// Held long enough to count as holding (and seen held by a frame).
    fn holding(&self) -> bool {
        self.age() >= HOLD && self.frames >= 2
    }
}

/// A control as drawn this frame (touches test against the last frame's).
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub control: Control,
    pub rect: Rect,
    pub round: bool,
    /// Drawn above windows and pressed before them (the corner buttons).
    pub top: bool,
}

impl Placed {
    fn hit(&self, p: Pos2) -> bool {
        if self.round {
            // A little more forgiving than it looks.
            p.distance(self.rect.center()) <= self.rect.width() * 0.5 + 8.0
        } else {
            self.rect.expand(6.0).contains(p)
        }
    }
}

/// What the fingers want this frame.
#[derive(Clone, Debug, Default)]
pub struct Intent {
    /// Screen-space movement (x right, y up), length <= 1.
    pub move_axis: Vec2,
    /// World-space movement that overrides the stick (auto-attack stepping in).
    pub move_world: Option<Vec2>,
    pub held: u32,
    pub pressed: u32,
    /// Where skills aim this frame (None: straight ahead).
    pub aim: Option<Vec3>,
    /// A skill being aimed by hand: where it would land (for the marker on the ground).
    pub aiming: Option<Vec3>,
    /// Panels and menus asked for.
    pub ui: Vec<Control>,
    /// How far the view is turned (radians, x right, y up), in a game that has it so.
    pub look: Vec2,
    /// A tap on the open game (closes windows), and where: a game whose player points takes it as a click.
    pub world_tap: bool,
    pub tap_at: Option<Pos2>,
    /// A window flicked away sideways: the layer it was on.
    pub flicked: Option<egui::LayerId>,
}

/// What the controls show this frame.
pub struct View<'a> {
    pub game: Option<&'a GameFrame>,
    pub auto_attack: bool,
    /// The minimap was swiped away (a map button brings it back).
    pub map_hidden: bool,
    /// Unspent passive points (a badge on the bag).
    pub points: u32,
    /// The find on offer (`GameUi::on_offer`): the use button wears it while nothing is in reach.
    pub find: Option<crate::arpg_items::Find>,
    /// A window or menu covers the game: only the corner buttons show.
    pub covered: bool,
    /// The player is new to a touch screen: what each hand does is written beside it, until it
    /// has done it.
    pub hints: bool,
    /// A game of the hook: its own buttons (`hook_buttons`), and whether a drag on the right half
    /// turns its view.
    pub own: Option<Vec<(Control, String)>>,
    pub look: bool,
    /// The player points and nobody walks (`Screen::points`).
    pub points_only: bool,
}

/// Where Shardfall's bars (top left) and its buttons (bottom right) are.
pub fn covers(screen: Rect) -> Vec<Rect> {
    let (k, m) = crate::arpg_ui::touch_scale(screen);
    let bars = Rect::from_min_size(screen.min, EVec2::new(m + 205.0 * k, m + 92.0 * k));
    let fan = Rect::from_min_max(screen.max - EVec2::new(m + 205.0 * k, m + 215.0 * k), screen.max);
    vec![bars, fan]
}

/// The buttons a game of the hook has on a touch screen: those its screen names, or its prompts.
pub fn hook_buttons(hud: &pav_core::frame::HudFrame) -> Option<Vec<(Control, String)>> {
    hud.play?;
    let of = |action: &str| {
        Some(match action {
            "jump" => (Control::Jump, "touch.jump"),
            "bomb" => (Control::Bomb, "touch.bomb"),
            "crouch" => (Control::Crouch, "touch.duck"),
            "interact" => (Control::Interact, "touch.use"),
            _ => return None,
        })
    };
    let named = hud.screen.iter().flat_map(|s| &s.touch);
    let mut own: Vec<_> = named.filter_map(|(a, word)| Some((of(a)?.0, word.clone()))).collect();
    if own.is_empty() {
        own = hud.prompts.iter().filter_map(|(a, _)| of(a)).map(|(c, l)| (c, pav_core::t!(l))).collect();
    }
    Some(own)
}

#[derive(Default)]
pub struct Touch {
    fingers: HashMap<u64, Finger>,
    /// The finger egui sees as its pointer.
    egui_finger: Option<u64>,
    placed: Vec<Placed>,
    /// This player has steered, and has used a skill (`View::hints`).
    pub moved: bool,
    pub cast: bool,
    /// Controls that went down, and ones tapped (pressed and let go quickly), since last frame.
    downs: Vec<Control>,
    taps: Vec<Control>,
    /// Skills let go after aiming by hand: the slot and the drag (points, screen axes).
    flicks: Vec<(u8, EVec2)>,
    world_tap: bool,
    tap_at: Option<Pos2>,
    /// The player only points (`View::points`): no finger is a stick.
    points: bool,
    flicked: Option<egui::LayerId>,
    /// Where the half of the screen begins whose drags turn the view, and how far they went.
    look_from: Option<f32>,
    turned: EVec2,
    pub swipes: Swipes,
    /// When a finger was last on the screen.
    touched: Option<Instant>,
}

/// Seconds without a finger on the screen after which nobody is playing: the hero stops striking by itself. (A phone
/// left lying would win challenges.)
const AWAY: f32 = 3.0;

impl Touch {
    /// A new finger. `layer` is the egui layer under it, if any. Returns true when egui should
    /// get this touch.
    pub fn down(&mut self, id: u64, pos: Pos2, layer: Option<egui::LayerId>) -> bool {
        let ui = layer.map(|l| l.order);
        let stick_free = !self.fingers.values().any(|f| f.owner == Owner::Stick);
        let owner = if let Some(p) = self.placed.iter().find(|p| p.top && p.hit(pos)) {
            self.downs.push(p.control);
            Owner::Control(p.control)
        } else if ui.is_some_and(|o| o >= egui::Order::Middle) {
            Owner::Egui
        } else if let Some(p) = self.placed.iter().rev().find(|p| p.hit(pos)) {
            self.downs.push(p.control);
            Owner::Control(p.control)
        } else if let Some(s) = self.swipes.hit(pos) {
            self.swipes.held = Some((s, EVec2::ZERO));
            Owner::Swipe(s)
        } else if ui.is_some() {
            Owner::Egui
        } else if stick_free && !self.points && self.look_from.is_none_or(|x| pos.x < x) {
            Owner::Stick
        } else {
            Owner::World
        };
        self.fingers.insert(
            id,
            Finger {
                owner,
                start: pos,
                pos,
                anchor: pos,
                t0: Instant::now(),
                frames: 0,
                travel: 0.0,
                layer,
                slides: false,
                casts: false,
            },
        );
        if owner == Owner::Egui && self.egui_finger.is_none() {
            self.egui_finger = Some(id);
        }
        owner == Owner::Egui
    }

    /// A finger moved. Returns true when egui should get it.
    /// The finger `id` landed on a slider (`padnav::slider_at`): no flick.
    pub fn on_slider(&mut self, id: u64) {
        if let Some(f) = self.fingers.get_mut(&id) {
            f.slides = true;
        }
    }

    pub fn moved(&mut self, id: u64, pos: Pos2) -> bool {
        let Some(f) = self.fingers.get_mut(&id) else { return false };
        let went = pos - f.pos;
        f.pos = pos;
        f.travel = f.travel.max(pos.distance(f.start));
        match f.owner {
            Owner::World if self.look_from.is_some() => self.turned += went,
            Owner::Stick => {
                // A thumb that runs past the edge drags the stick along.
                let d = pos - f.anchor;
                if d.length() > STICK_R {
                    f.anchor = pos - d.normalized() * STICK_R;
                }
            }
            Owner::Swipe(s) => self.swipes.held = Some((s, pos - f.start)),
            _ => {}
        }
        f.owner == Owner::Egui
    }

    /// A finger lifted (or the system took it). Returns true when egui should get it.
    pub fn up(&mut self, id: u64, pos: Pos2, cancelled: bool) -> bool {
        let Some(mut f) = self.fingers.remove(&id) else { return false };
        f.pos = pos;
        f.travel = f.travel.max(pos.distance(f.start));
        if self.egui_finger == Some(id) {
            self.egui_finger = None;
        }
        match f.owner {
            Owner::Control(c) if !cancelled => {
                let placed = self.placed.iter().find(|p| p.control == c).copied();
                match c {
                    Control::Skill(s) if f.travel >= DRAG_DEAD => {
                        // Dragged back onto the button: cancelled.
                        let back = placed.is_some_and(|p| pos.distance(p.rect.center()) < p.rect.width() * 0.3);
                        if !back {
                            self.flicks.push((s, pos - f.start));
                        }
                    }
                    Control::Skill(_) if f.casts => {}
                    _ if f.travel < TAP_SLOP * 2.0 => self.taps.push(c),
                    _ => {}
                }
            }
            Owner::Swipe(s) => self.swipes.release(s, pos - f.start, f.quick(), f.tap() && !cancelled),
            Owner::Stick | Owner::World if f.tap() && !cancelled => {
                self.world_tap = true;
                self.tap_at = Some(pos);
            }
            Owner::Egui if !cancelled && !f.slides && (f.age() < FLICK_TIME || f.frames <= 1) => {
                // A quick sideways flick across a window sends it away (quick: in time, or
                // within a frame, however slow the frame).
                let d = pos - f.start;
                if d.x.abs() > FLICK && d.x.abs() > 2.0 * d.y.abs() {
                    self.flicked = f.layer;
                }
            }
            _ => {}
        }
        f.owner == Owner::Egui
    }

    /// The finger egui should treat as its pointer (the first one that landed on a window).
    #[cfg(test)]
    fn is_egui_pointer(&self, id: u64) -> bool {
        self.egui_finger == Some(id)
    }

    /// The controls as drawn last frame.
    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// Lets go of everything (the window lost focus).
    pub fn clear(&mut self) {
        self.fingers.clear();
        self.egui_finger = None;
        self.downs.clear();
        self.swipes.held = None;
    }

    fn stick(&self) -> Option<&Finger> {
        self.fingers.values().find(|f| f.owner == Owner::Stick)
    }

    /// The stick: screen-space direction (x right, y up), length <= 1.
    pub fn stick_axis(&self) -> Vec2 {
        let Some(f) = self.stick() else { return Vec2::ZERO };
        let d = (f.pos - f.anchor) / STICK_R;
        let v = Vec2::new(d.x, -d.y);
        let l = v.length();
        // A small dead zone, then straight to full speed over the rest of the ring.
        if l < 0.12 { Vec2::ZERO } else { v / l * ((l - 0.12) / 0.7).min(1.0) }
    }

    fn held_control(&self, c: Control) -> Option<&Finger> {
        self.fingers.values().find(|f| f.owner == Owner::Control(c))
    }

    /// This frame's game input from the fingers. `game` is the Shardfall frame with the hero's
    /// feet and facing; `to_world` turns a screen direction (x right, y up) into the ground's.
    pub fn intent(
        &mut self,
        game: Option<(&GameFrame, Vec3, f32)>,
        to_world: impl Fn(Vec2) -> Vec2,
        auto_attack: bool,
    ) -> Intent {
        if !self.fingers.is_empty() || !self.downs.is_empty() {
            self.touched = Some(Instant::now());
        }
        let here = self.touched.is_some_and(|t| t.elapsed().as_secs_f32() < AWAY);
        self.moved |= self.stick_axis().length() > 0.3;
        self.cast |= self.fingers.values().any(|f| matches!(f.owner, Owner::Control(Control::Skill(_))));
        // Skills that begin to be held: that is a press too, so a swing under way gives way.
        let mut begun = Vec::new();
        for f in self.fingers.values_mut() {
            f.frames += 1;
            if let Owner::Control(Control::Skill(s)) = f.owner
                && f.holding()
                && f.travel < DRAG_DEAD
                && !std::mem::replace(&mut f.casts, true)
            {
                begun.push(s);
            }
        }
        let mut it = Intent {
            move_axis: self.stick_axis(),
            look: Vec2::new(self.turned.x, -self.turned.y) * LOOK,
            world_tap: std::mem::take(&mut self.world_tap),
            tap_at: self.tap_at.take(),
            flicked: self.flicked.take(),
            ..Default::default()
        };
        self.turned = EVec2::ZERO;
        let downs = std::mem::take(&mut self.downs);
        let taps = std::mem::take(&mut self.taps);
        let flicks = std::mem::take(&mut self.flicks);
        let press = |it: &mut Intent, b: u32| {
            it.pressed |= b;
            it.held |= b;
        };
        // A button is pressed the moment a finger comes down on it, and held for as long as it stays: as a key is, for
        // what the game makes of either.
        const KEYS: [(Control, u32); 7] = [
            (Control::Dodge, buttons::DODGE),
            (Control::Potion, buttons::POTION),
            (Control::Use, buttons::INTERACT),
            (Control::Interact, buttons::INTERACT),
            (Control::Jump, buttons::JUMP),
            (Control::Crouch, buttons::CROUCH),
            (Control::Bomb, buttons::USE),
        ];
        for (c, b) in KEYS {
            if downs.contains(&c) {
                press(&mut it, b);
            }
            if self.held_control(c).is_some() {
                it.held |= b;
            }
        }
        for c in &taps {
            match c {
                Control::Bag | Control::Menu | Control::Map => it.ui.push(*c),
                Control::Again => press(&mut it, buttons::PRIMARY),
                Control::Leave => it.ui.push(Control::Menu),
                _ => {}
            }
        }
        let Some((g, feet, facing)) = game else { return it };
        let Some(hero) = g.hero.as_ref().filter(|h| !h.dead) else { return it };
        let foes = foes(g);
        let ahead = Vec3::new(facing.sin(), 0.0, facing.cos());
        let slot_of = |s: u8| hero.slots.get(s as usize).filter(|x| !x.key.is_empty());
        // Where a skill goes when tapped: the nearest foe it can reach (or the nearest at all
        // for missiles), else straight ahead.
        let auto_aim = |s: u8| -> Option<Vec3> {
            let sl = slot_of(s)?;
            let near = |limit: f32| {
                foes.iter()
                    .map(|f| (f, flat_dist(f.pos, feet) - f.radius))
                    .filter(|(_, d)| *d <= limit)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(f, _)| f.pos + Vec3::Y * 0.6)
            };
            near(sl.reach + 2.0).or_else(|| near(sl.reach.max(10.0))).or_else(|| Some(feet + ahead * sl.range.clamp(2.0, 6.0)))
        };
        // Where a hand-aimed skill lands for a drag.
        let hand_aim = |s: u8, drag: EVec2| -> Option<Vec3> {
            let sl = slot_of(s)?;
            let d = to_world(Vec2::new(drag.x, -drag.y).normalize_or_zero());
            let dir = Vec3::new(d.x, 0.0, d.y);
            let far = if sl.ground {
                sl.range * ((drag.length() - DRAG_DEAD * 0.5) / AIM_DRAG).clamp(0.1, 1.0)
            } else {
                sl.range.clamp(3.0, 12.0)
            };
            Some(assist_aim(feet, dir, feet + dir * far, &foes, sl.ground, sl.range))
        };
        // Skills.
        for s in 0..6u8 {
            let Some(sl) = slot_of(s) else { continue };
            let bit = SLOT_BITS[s as usize];
            if taps.contains(&Control::Skill(s)) && !sl.channel {
                press(&mut it, bit);
                it.aim = auto_aim(s);
            }
            if let Some(f) = self.held_control(Control::Skill(s)) {
                let drag = f.pos - f.start;
                if f.travel >= DRAG_DEAD {
                    it.aiming = hand_aim(s, drag);
                } else if sl.channel || f.holding() {
                    it.held |= bit;
                    if if sl.channel { downs.contains(&Control::Skill(s)) } else { begun.contains(&s) } {
                        it.pressed |= bit;
                    }
                    if it.aim.is_none() {
                        it.aim = auto_aim(s);
                    }
                }
            }
        }
        for (s, drag) in flicks {
            if let Some(a) = hand_aim(s, drag) {
                press(&mut it, SLOT_BITS[s as usize]);
                it.aim = Some(a);
            }
        }
        // Auto-attack with the first skill, but never in the way of one the player asks for.
        let others = SLOT_BITS[1..].iter().fold(0, |a, b| a | b);
        if auto_attack && here && (it.pressed | it.held) & others == 0 {
            if let Some(sl) = slot_of(0) {
                let stick = to_world(it.move_axis);
                match pick_target(feet, stick, &foes, sl.reach) {
                    Some((i, Engage::Strike)) => {
                        it.held |= buttons::PRIMARY;
                        it.aim.get_or_insert(foes[i].pos + Vec3::Y * 0.6);
                    }
                    Some((i, Engage::Approach)) => {
                        let d = flat(foes[i].pos - feet).normalize_or_zero();
                        it.move_world = Some(Vec2::new(d.x, d.z));
                    }
                    None => {}
                }
            }
        }
        it
    }

    /// Lays out and draws the controls for this frame (touches next frame test against them).
    pub fn draw(&mut self, ctx: &egui::Context, v: &View) {
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("touch_controls")));
        // The corner buttons stay above windows (and win over them).
        let top = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("touch_corner")));
        let (k, m) = crate::arpg_ui::touch_scale(screen);
        self.look_from = v.look.then_some(screen.center().x);
        self.points = v.points_only;
        let mut placed = Vec::new();
        let down = |c: Control| self.fingers.values().find(|f| f.owner == Owner::Control(c));
        // Top right: menu, the bag, the map when the minimap is away.
        let r = 19.0 * k;
        let mut at = Pos2::new(screen.right() - m - r, screen.top() + m + r);
        let mut corner = vec![Control::Menu];
        if let Some(g) = v.game {
            corner.push(Control::Bag);
            if v.map_hidden && g.level.is_some() {
                corner.push(Control::Map);
            }
        }
        for c in corner {
            round_button(&top, at, r, down(c).is_some(), 1.0);
            let ic = Color32::from_white_alpha(220);
            match c {
                Control::Menu => {
                    for dx in [-4.5, 4.5] {
                        let bar = Rect::from_center_size(at + EVec2::new(dx * k, 0.0), EVec2::new(4.0 * k, 14.0 * k));
                        top.rect_filled(bar, 1.5, ic);
                    }
                }
                Control::Bag => {
                    bag_icon(&top, at, r, ic);
                    // (Not in a trial: nobody studies the tree against the clock.)
                    if v.points > 0 && !v.game.is_some_and(|g| g.trial.is_some()) {
                        let b = at + EVec2::new(r * 0.75, -r * 0.75);
                        top.circle_filled(b, 8.0 * k, Color32::from_rgb(255, 200, 90));
                        let n = format!("{}", v.points.min(99));
                        top.text(b, Align2::CENTER_CENTER, n, FontId::proportional(10.0 * k), Color32::BLACK);
                    }
                }
                _ => map_icon(&top, at, r, ic),
            }
            placed.push(Placed { control: c, rect: Rect::from_center_size(at, EVec2::splat(r * 2.0)), round: true, top: true });
            at.x -= 46.0 * k;
        }
        if !v.covered {
            // The stick, only while a thumb is on it.
            if let Some(f) = self.stick() {
                let d = f.pos - f.anchor;
                let knob = f.anchor + if d.length() > STICK_R { d.normalized() * STICK_R } else { d };
                p.circle(f.anchor, STICK_R, Color32::from_black_alpha(28), Stroke::new(1.5, Color32::from_white_alpha(42)));
                p.circle_filled(knob, 22.0, Color32::from_white_alpha(46));
            }
            // New here: the left thumb's place, until it has been used.
            if v.hints && !v.points_only && !self.moved && self.stick().is_none() {
                let t = ctx.input(|i| i.time) as f32;
                ctx.request_repaint();
                let at = Pos2::new(screen.left() + (screen.width() * 0.25).min(130.0 * k), screen.bottom() - 120.0 * k);
                let push = EVec2::new((t * 1.6).sin(), -(t * 1.6).cos()) * STICK_R * 0.6;
                p.circle(at, STICK_R, Color32::from_black_alpha(50), Stroke::new(2.0, Color32::from_white_alpha(120)));
                p.circle_filled(at + push, 20.0, Color32::from_white_alpha(130));
                let below = at + EVec2::new(0.0, STICK_R + 8.0);
                crate::arpg_ui::text(
                    &p,
                    below,
                    Align2::CENTER_TOP,
                    pav_core::t!("touch.hint.move"),
                    FontId::proportional(16.0 * k),
                    Color32::WHITE,
                );
            }
            // The fan in the bottom right, round the big button in the corner.
            let c = Pos2::new(screen.right() - m - 40.0 * k, screen.bottom() - m - 40.0 * k);
            let fan = Fan { c, k };
            match v.game {
                // A run that is over waits for one of two answers.
                Some(g) if g.trial.as_ref().and_then(|t| t.run).is_some_and(|r| r.over) => {
                    let (_, buttons) = crate::arpg_ui::run_over_at(screen, k);
                    let labels = [pav_core::t!("trial.again"), pav_core::t!("trial.leave")];
                    for ((control, rect), label) in [Control::Again, Control::Leave].into_iter().zip(buttons).zip(labels) {
                        let first = control == Control::Again;
                        let shown = if down(control).is_some() { rect.shrink(2.0) } else { rect };
                        let (fill, ink) = match first {
                            true => (Color32::from_rgb(214, 150, 58), Color32::BLACK),
                            false => (Color32::from_black_alpha(170), Color32::from_white_alpha(230)),
                        };
                        let edge = Stroke::new(1.5, Color32::from_white_alpha(if first { 150 } else { 90 }));
                        top.rect(shown, 9.0 * k, fill, edge, egui::StrokeKind::Inside);
                        top.text(shown.center(), Align2::CENTER_CENTER, label, FontId::proportional(19.0 * k), ink);
                        placed.push(Placed { control, rect, round: false, top: false });
                    }
                }
                Some(g) => {
                    self.game_fan(&p, g, v, &fan, &mut placed);
                    if v.hints && !self.cast && self.moved {
                        // (Beside the fan: over it lies the map.)
                        let at = c - EVec2::new(182.0 * k, 66.0 * k);
                        let font = FontId::proportional(16.0 * k);
                        crate::arpg_ui::text(
                            &p,
                            at,
                            Align2::RIGHT_CENTER,
                            pav_core::t!("touch.hint.skills"),
                            font,
                            Color32::WHITE,
                        );
                    }
                }
                None => {
                    let word = |l: &str| pav_core::t!(l);
                    let buttons = v.own.clone().unwrap_or_else(|| {
                        vec![
                            (Control::Jump, word("touch.jump")),
                            (Control::Bomb, word("touch.bomb")),
                            (Control::Crouch, word("touch.duck")),
                            (Control::Interact, word("touch.use")),
                        ]
                    });
                    let places = [(c, 34.0), (fan.inner(180.0), 25.0), (fan.inner(225.0), 24.0), (fan.inner(270.0), 24.0)];
                    for ((ctl, label), (pos, r)) in buttons.into_iter().zip(places) {
                        let r = r * k;
                        round_button(&p, pos, r, down(ctl).is_some(), 1.0);
                        p.text(pos, Align2::CENTER_CENTER, label, FontId::proportional(11.0 * k), Color32::from_white_alpha(220));
                        placed.push(Placed {
                            control: ctl,
                            rect: Rect::from_center_size(pos, EVec2::splat(r * 2.0)),
                            round: true,
                            top: false,
                        });
                    }
                }
            }
        }
        self.placed = placed;
    }

    fn game_fan(&self, p: &egui::Painter, g: &GameFrame, v: &View, fan: &Fan, placed: &mut Vec<Placed>) {
        let Some(h) = &g.hero else { return };
        if h.dead {
            return;
        }
        let (c, k) = (fan.c, fan.k);
        let down = |c: Control| self.fingers.values().find(|f| f.owner == Owner::Control(c));
        let mut place = |ctl: Control, pos: Pos2, r: f32| {
            placed.push(Placed {
                control: ctl,
                rect: Rect::from_center_size(pos, EVec2::splat(r * 2.0)),
                round: true,
                top: false,
            });
        };
        // The big button in the corner dodges; with auto-attack off it attacks and the dodge
        // moves to the bottom row.
        let (dodge, row) = if v.auto_attack { (c, 0.0) } else { (c + EVec2::new(-150.0 * k, 18.0 * k), 55.0 * k) };
        let r = if v.auto_attack { 34.0 * k } else { 22.0 * k };
        let busy = h.dodge_cd > 0.0;
        round_button(p, dodge, r, down(Control::Dodge).is_some(), if busy { 0.5 } else { 1.0 });
        dodge_icon(p, dodge, r, Color32::from_white_alpha(if busy { 110 } else { 230 }));
        place(Control::Dodge, dodge, r);
        // Skills: three on an inner arc, two on an outer one (the first skill, with
        // auto-attack off, in the corner).
        let spots = [fan.inner(180.0), fan.inner(225.0), fan.inner(270.0), fan.outer(205.0), fan.outer(245.0)];
        let mut free = spots.iter();
        for (s, sl) in h.slots.iter().enumerate() {
            if sl.key.is_empty() || (s == 0 && v.auto_attack) {
                continue;
            }
            let (pos, r) = if s == 0 {
                (c, 34.0 * k)
            } else {
                match free.next() {
                    Some(p) => (*p, 24.0 * k),
                    None => break,
                }
            };
            let ctl = Control::Skill(s as u8);
            let finger = down(ctl);
            round_button(p, pos, r, finger.is_some(), 1.0);
            let rect = Rect::from_center_size(pos, EVec2::splat(r * 2.0));
            let col = if sl.spell { crate::arpg_ui::element_color(sl.element, 1.0) } else { Color32::from_rgb(235, 228, 210) };
            let icon = if sl.affordable { col } else { Color32::from_rgb(150, 70, 70) };
            crate::arpg_ui::skill_icon(p, rect.shrink(r * 0.15), &sl.key, icon);
            if sl.cooldown > 0.0 && sl.cooldown_max > 0.0 {
                crate::arpg_ui::pie(p, pos, r, (sl.cooldown / sl.cooldown_max).clamp(0.0, 1.0), Color32::from_black_alpha(150));
                let secs = format!("{:.0}", sl.cooldown.ceil());
                p.text(pos, Align2::CENTER_CENTER, secs, FontId::proportional(14.0 * k), Color32::WHITE);
            }
            // Aiming by hand: a knob shows the direction, the rim lights up.
            if let Some(f) = finger.filter(|f| f.travel >= DRAG_DEAD) {
                let d = f.pos - f.start;
                let knob = pos + if d.length() > r { d.normalized() * r } else { d };
                let gold = Color32::from_rgb(255, 220, 140);
                p.circle_stroke(pos, r + 3.0, Stroke::new(2.0, gold));
                p.circle_filled(knob, 7.0 * k, gold);
                if f.pos.distance(pos) < r * 0.3 {
                    p.text(
                        pos - EVec2::new(0.0, r + 12.0),
                        Align2::CENTER_CENTER,
                        pav_core::t!("touch.cancel"),
                        FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                }
            }
            place(ctl, pos, r);
        }
        // Potion, on the bottom row, with its charges.
        let pp = c + EVec2::new(-150.0 * k - row, 18.0 * k);
        let r = 20.0 * k;
        let none = h.potions == 0;
        round_button(p, pp, r, down(Control::Potion).is_some(), if none { 0.5 } else { 1.0 });
        flask_icon(p, pp, r, if none { Color32::from_rgb(90, 50, 50) } else { Color32::from_rgb(220, 50, 60) });
        let b = pp + EVec2::new(r * 0.7, r * 0.7);
        p.circle_filled(b, 8.0 * k, Color32::from_black_alpha(200));
        p.text(b, Align2::CENTER_CENTER, format!("{}", h.potions), FontId::proportional(10.0 * k), Color32::WHITE);
        place(Control::Potion, pp, r);
        // Use: only when something is in reach or there is a find to wear, named for what it does,
        // next on the row.
        use pav_core::arpg::SpotKind as K;
        let near = g.near.and_then(|i| g.spots.get(i)).map(|s| match s.kind {
            K::Vendor => pav_core::t!("spot.button.trade"),
            K::Stash => pav_core::t!("spot.button.stash"),
            K::Portal => pav_core::t!("spot.button.travel"),
            K::Exhibit => pav_core::t!("spot.button.examine"),
            K::Exit | K::Omen => pav_core::t!("spot.button.descend"),
            K::Gamble => pav_core::t!("spot.button.gamble"),
            K::Alchemist => pav_core::t!("spot.button.brew"),
            K::Chest => pav_core::t!("spot.button.chest"),
            K::Hero => pav_core::t!("spot.button.hero"),
            K::Gate => pav_core::t!("spot.button.gate"),
        });
        if let Some(what) = near.or_else(|| v.find.as_ref().map(|_| pav_core::t!("spot.button.wear"))) {
            let w = (pav_core::lines::width(&what) as f32 * 8.5 + 34.0) * k;
            let rect = Rect::from_center_size(pp + EVec2::new(-34.0 * k - w * 0.5, 0.0), EVec2::new(w, 38.0 * k));
            let alpha = if down(Control::Use).is_some() { 255 } else { 225 };
            p.rect_filled(rect, 19.0 * k, Color32::from_rgba_unmultiplied(255, 214, 140, alpha));
            p.text(rect.center(), Align2::CENTER_CENTER, what, FontId::proportional(15.0 * k), Color32::from_rgb(30, 22, 12));
            placed.push(Placed { control: Control::Use, rect, round: false, top: false });
            // (Over its button, what it is and what it gives, as far left as it has to go to be read whole, smaller if
            // there isn't the room.)
            for f in v.find.iter().filter(|_| g.near.is_none()) {
                let gives = f.gives.iter().rev().map(|l| (l, 12.5, crate::arpg_items::GIVES));
                for (i, (text, size, color)) in gives.chain([(&f.name, 14.0, f.color)]).enumerate() {
                    let up = 5.0 + 15.5 * i as f32;
                    let font = |fit: f32| FontId::proportional(size * k * fit);
                    let wide = p.layout_no_wrap(text.clone(), font(1.0), color).size().x;
                    let left = p.clip_rect().left() + 8.0;
                    let fit = ((p.clip_rect().right() - 8.0 - left) / wide.max(1.0)).min(1.0);
                    let at = Pos2::new(rect.right().max(left + wide * fit), rect.top() - up * k);
                    crate::arpg_ui::text(p, at, Align2::RIGHT_BOTTOM, text, font(fit), color);
                }
            }
        }
    }
}

/// Where the buttons round the corner go.
struct Fan {
    c: Pos2,
    k: f32,
}

impl Fan {
    fn inner(&self, deg: f32) -> Pos2 {
        self.c + EVec2::angled(deg.to_radians()) * 92.0 * self.k
    }
    fn outer(&self, deg: f32) -> Pos2 {
        self.c + EVec2::angled(deg.to_radians()) * 158.0 * self.k
    }
}

/// A round, see-through button.
fn round_button(p: &egui::Painter, c: Pos2, r: f32, down: bool, alpha: f32) {
    let r = if down { r * 0.94 } else { r };
    let (fill, rim) = if down { (150.0, 120.0) } else { (105.0, 55.0) };
    p.circle(
        c,
        r,
        Color32::from_black_alpha((fill * alpha) as u8),
        Stroke::new(1.5, Color32::from_white_alpha((rim * alpha) as u8)),
    );
}

fn dodge_icon(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    // A roll: an arc with an arrowhead and two speed lines.
    let s = r * 0.42;
    let pts: Vec<Pos2> = (0..=14)
        .map(|i| {
            let a = 3.6 + 4.2 * i as f32 / 14.0;
            c + EVec2::angled(a) * s
        })
        .collect();
    let tip = *pts.last().unwrap();
    p.add(Shape::line(pts, Stroke::new(3.0, col)));
    p.add(Shape::convex_polygon(
        vec![tip + EVec2::new(4.0, -6.0), tip + EVec2::new(5.0, 6.0), tip + EVec2::new(-5.0, 2.0)],
        col,
        Stroke::NONE,
    ));
    for dy in [-0.35, 0.35] {
        p.line_segment([c + EVec2::new(-s * 1.9, dy * s), c + EVec2::new(-s * 1.25, dy * s)], Stroke::new(2.0, col));
    }
}

fn flask_icon(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let s = r * 0.5;
    p.circle_filled(c + EVec2::new(0.0, s * 0.35), s * 0.75, col);
    p.rect_filled(Rect::from_center_size(c + EVec2::new(0.0, -s * 0.55), EVec2::new(s * 0.5, s * 0.7)), 1.0, col);
    p.circle_filled(c + EVec2::new(-s * 0.25, s * 0.15), s * 0.18, Color32::from_white_alpha(90));
}

fn bag_icon(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let s = r * 0.5;
    p.rect_filled(Rect::from_center_size(c + EVec2::new(0.0, s * 0.25), EVec2::new(s * 1.6, s * 1.3)), 3.0, col);
    p.circle_stroke(c + EVec2::new(0.0, -s * 0.5), s * 0.42, Stroke::new(2.0, col));
}

fn map_icon(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let s = r * 0.5;
    let pts = vec![
        c + EVec2::new(-s, -s * 0.7),
        c + EVec2::new(-s * 0.33, -s),
        c + EVec2::new(s * 0.33, -s * 0.7),
        c + EVec2::new(s, -s),
        c + EVec2::new(s, s * 0.7),
        c + EVec2::new(s * 0.33, s),
        c + EVec2::new(-s * 0.33, s * 0.7),
        c + EVec2::new(-s, s),
        c + EVec2::new(-s, -s * 0.7),
    ];
    p.add(Shape::line(pts, Stroke::new(2.0, col)));
}

// ------------------------------------------------------------------------------ auto-attack

/// A foe as targeting sees it.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub pos: Vec3,
    pub radius: f32,
    /// Fighting the hero.
    pub aggro: bool,
}

fn foes(g: &GameFrame) -> Vec<Foe> {
    // (Where the goal is to break things, those are what one strikes at.)
    let breaking = g.trial.as_ref().is_some_and(|t| t.goal == pav_core::arpg::trials::Goal::Break);
    g.actors
        .iter()
        .filter(|a| !a.dead && (a.team == Team::Monster || breaking && a.team == Team::Neutral))
        .map(|a| Foe { pos: a.feet, radius: a.radius, aggro: a.aggro })
        .collect()
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn flat_dist(a: Vec3, b: Vec3) -> f32 {
    flat(a - b).length()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engage {
    Strike,
    /// Step in toward it (a foe fighting the hero, just out of reach, while the stick is still).
    Approach,
}

/// Which foe auto-attack goes for, if any. `stick` is the world direction the player steers
/// (zero when the stick is still) and `reach` the first skill's.
///
/// - Something in reach is struck, unless the player is running away from it. (Well in reach: a blow that
///   falls short would be struck again and again.)
/// - With the stick still, a foe fighting the hero a step or two beyond reach is closed in on.
pub fn pick_target(me: Vec3, stick: Vec2, foes: &[Foe], reach: f32) -> Option<(usize, Engage)> {
    let still = stick.length() < 0.15;
    let steer = Vec3::new(stick.x, 0.0, stick.y).normalize_or_zero();
    let mut best: Option<(usize, f32, Engage)> = None;
    for (i, f) in foes.iter().enumerate() {
        let to = flat(f.pos - me);
        let gap = to.length() - f.radius;
        let engage = if gap <= (reach - 0.1).max(0.2) {
            // Running away from it: let the player go.
            if !still && to.normalize_or_zero().dot(steer) < -0.25 {
                continue;
            }
            Engage::Strike
        } else if still && f.aggro && gap <= reach + 3.0 {
            Engage::Approach
        } else {
            continue;
        };
        // Something in reach beats anything to walk to; then the nearest.
        let score = gap + if engage == Engage::Approach { 100.0 } else { 0.0 };
        if best.is_none_or(|b| score < b.1) {
            best = Some((i, score, engage));
        }
    }
    best.map(|(i, _, e)| (i, e))
}

// --------------------------------------------------------------------------------- swipes

/// Aim assist for a skill aimed by hand: a foe close to where the thumb points takes it. A
/// missile turns onto a foe within about 15 degrees of the drag (in its range); a ground skill
/// lands on a foe within 2.5 m of where it would have. Otherwise the aim is the thumb's.
pub fn assist_aim(feet: Vec3, dir: Vec3, aim: Vec3, foes: &[Foe], ground: bool, range: f32) -> Vec3 {
    foes.iter()
        .filter_map(|f| {
            let to = flat(f.pos - feet);
            let dist = to.length();
            if dist < 0.1 {
                return None;
            }
            if ground {
                let off = flat_dist(f.pos, aim) - f.radius;
                (off < 2.5).then_some((f, off))
            } else {
                let angle = to.normalize().dot(flat(dir).normalize_or_zero()).clamp(-1.0, 1.0).acos();
                (angle < 0.26 && dist - f.radius <= range.max(10.0)).then_some((f, angle))
            }
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(f, _)| if ground { Vec3::new(f.pos.x, aim.y, f.pos.z) } else { f.pos + Vec3::Y * 0.6 })
        .unwrap_or(aim)
}

/// Temporary things on screen that a finger can swipe away. Each one asks [`Swipes::place`]
/// where to draw itself every frame; once swiped it stays away until its content changes.
#[derive(Default)]
pub struct Swipes {
    prev: Vec<(egui::Id, Rect, u64)>,
    now: Vec<(egui::Id, Rect, u64)>,
    /// The one under a finger and how far it has been dragged.
    held: Option<(egui::Id, EVec2)>,
    /// Swiped away: which version of it (its key), when, and how it flew.
    gone: HashMap<egui::Id, (u64, Instant, EVec2)>,
    /// Tapped (not swiped) since last frame.
    tapped: Vec<egui::Id>,
}

/// Where a swipeable thing is drawn this frame: shifted by the finger and faded.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub offset: EVec2,
    pub alpha: f32,
}

impl Swipes {
    pub fn begin_frame(&mut self) {
        self.prev = std::mem::take(&mut self.now);
    }

    /// `id` is about to draw in `rect` (`key` names its content: new content comes back after
    /// a swipe). None once it has been swiped away.
    pub fn place(&mut self, id: egui::Id, key: u64, rect: Rect) -> Option<Place> {
        if let Some((k, t, fly)) = self.gone.get(&id) {
            if *k == key {
                let a = t.elapsed().as_secs_f32() / 0.22;
                if a >= 1.0 {
                    return None;
                }
                let dir = fly.normalized();
                return Some(Place { offset: *fly + dir * 420.0 * a * a, alpha: (1.0 - a) * 0.8 });
            }
            self.gone.remove(&id);
        }
        let offset = match self.held {
            Some((h, d)) if h == id => d,
            _ => EVec2::ZERO,
        };
        self.now.push((id, rect.translate(offset), key));
        Some(Place { offset, alpha: (1.0 - offset.length() / 240.0).clamp(0.25, 1.0) })
    }

    /// Whether `id` (with this content) was swiped away.
    pub fn is_gone(&self, id: egui::Id, key: u64) -> bool {
        self.gone.get(&id).is_some_and(|(k, t, _)| *k == key && t.elapsed().as_secs_f32() >= 0.22)
    }

    /// Brings `id` back.
    pub fn restore(&mut self, id: egui::Id) {
        self.gone.remove(&id);
    }

    /// Whether `id` was tapped since the last call.
    pub fn take_tap(&mut self, id: egui::Id) -> bool {
        let n = self.tapped.len();
        self.tapped.retain(|t| *t != id);
        self.tapped.len() != n
    }

    fn hit(&self, p: Pos2) -> Option<egui::Id> {
        self.prev.iter().rev().find(|(_, r, _)| r.expand(4.0).contains(p)).map(|(id, _, _)| *id)
    }

    fn release(&mut self, id: egui::Id, d: EVec2, quick: bool, tap: bool) {
        self.held = None;
        if tap {
            self.tapped.push(id);
            return;
        }
        let flick = quick && d.length() > 26.0;
        if d.length() > 72.0 || flick {
            let key = self.prev.iter().find(|(i, _, _)| *i == id).map(|x| x.2).unwrap_or(0);
            self.gone.insert(id, (key, Instant::now(), d));
        }
    }
}

/// An egui area that a finger can swipe away (on touch screens, when `swipes` is given). `key`
/// names its content: swiped-away content stays away, new content shows.
#[allow(clippy::too_many_arguments)]
pub fn swipe_area(
    ctx: &egui::Context,
    swipes: Option<&mut Swipes>,
    id: &str,
    key: u64,
    anchor: Align2,
    offset: EVec2,
    order: egui::Order,
    add: impl FnOnce(&mut egui::Ui),
) {
    let area = egui::Id::new(id);
    let mut off = offset;
    let mut alpha = 1.0;
    if let Some(s) = swipes {
        let rect = ctx.memory(|m| m.area_rect(area)).unwrap_or(Rect::NOTHING);
        let Some(pl) = s.place(area, key, rect) else { return };
        off += pl.offset;
        alpha = pl.alpha;
    }
    egui::Area::new(area).anchor(anchor, off).order(order).interactable(false).show(ctx, |ui| {
        ui.multiply_opacity(alpha);
        add(ui);
    });
}

/// A key for swipeable content.
pub fn key(x: impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod assist_tests {
    use super::*;

    #[test]
    fn a_thumb_close_to_a_foe_aims_at_it_and_a_wide_one_does_not() {
        let foe = |x: f32, z: f32| Foe { pos: Vec3::new(x, 0.0, z), radius: 0.5, aggro: false };
        let foes = [foe(8.0, 1.0), foe(0.0, -6.0)];
        let east = Vec3::X;
        // A missile dragged east: the foe 7 degrees off takes it.
        let a = assist_aim(Vec3::ZERO, east, east * 10.0, &foes, false, 12.0);
        assert!((a.x - 8.0).abs() < 0.01 && (a.z - 1.0).abs() < 0.01, "{a:?}");
        // Dragged north-east, 45 degrees from both: the thumb's own aim.
        let ne = Vec3::new(1.0, 0.0, 1.0).normalize();
        assert_eq!(assist_aim(Vec3::ZERO, ne, ne * 10.0, &foes, false, 12.0), ne * 10.0);
        // A ground skill landing 2 m from a foe lands on it.
        let g = assist_aim(Vec3::ZERO, east, Vec3::new(7.0, 0.0, 2.5), &foes, true, 12.0);
        assert!((g.x - 8.0).abs() < 0.01 && (g.z - 1.0).abs() < 0.01, "{g:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foe(x: f32, z: f32, aggro: bool) -> Foe {
        Foe { pos: Vec3::new(x, 0.0, z), radius: 0.5, aggro }
    }

    #[test]
    fn auto_attack_strikes_the_nearest_foe_in_reach() {
        let foes = [foe(4.0, 0.0, true), foe(0.0, 2.0, false), foe(-2.5, 0.0, true)];
        // The second (gap 1.5) is nearer than the third (gap 2.0); the first is out of reach.
        assert_eq!(pick_target(Vec3::ZERO, Vec2::ZERO, &foes, 2.2), Some((1, Engage::Strike)));
        // Nothing in reach, the stick still: step in to the one fighting the hero.
        let foes = [foe(5.0, 0.0, true), foe(0.0, 4.5, false)];
        assert_eq!(pick_target(Vec3::ZERO, Vec2::ZERO, &foes, 2.2), Some((0, Engage::Approach)));
        // Moving: no stepping in, only striking what is in reach.
        assert_eq!(pick_target(Vec3::ZERO, Vec2::X, &foes, 2.2), None);
        // Far away: nothing.
        assert_eq!(pick_target(Vec3::ZERO, Vec2::ZERO, &[foe(20.0, 0.0, true)], 2.2), None);
    }

    /// A finger on a skill: the hero does that, whatever the auto-attack could strike, and a short touch is
    /// a tap, a long one a press that stays down.
    #[test]
    fn a_skill_held_by_hand_comes_before_the_auto_attack() {
        let mut sim = pav_core::Sim::new("arena", 3).unwrap();
        let g = sim.state.game.as_mut().unwrap();
        (g.arena, g.hero.level) = (None, 20);
        let feet = sim.feet(sim.state.player.unwrap()).unwrap();
        sim.spawn_monster("ghoul", 1, pav_core::arpg::combat::Rarity::Normal, feet + Vec3::X * 1.5, 7).unwrap();
        sim.run(3, &Default::default());
        let frame = sim.frame().game.unwrap();
        let mut t = Touch::default();
        let round = |control, x| Placed {
            control,
            rect: Rect::from_center_size(Pos2::new(x, 300.0), EVec2::splat(50.0)),
            round: true,
            top: false,
        };
        t.placed = vec![round(Control::Skill(1), 700.0)];
        let look = |t: &mut Touch| {
            let it = t.intent(Some((&frame, feet, 0.0)), |v| v, true);
            (it.held & buttons::PRIMARY != 0, it.held & buttons::SECONDARY != 0, it.pressed & buttons::SECONDARY != 0)
        };
        assert_eq!(look(&mut t), (false, false, false), "nobody is there");
        t.touched = Some(Instant::now());
        assert_eq!(look(&mut t), (true, false, false), "no finger on it for a moment: it strikes by itself");
        t.down(1, Pos2::new(700.0, 300.0), None);
        look(&mut t);
        let long = Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap();
        t.fingers.get_mut(&1).unwrap().t0 = long;
        assert_eq!(look(&mut t), (false, true, true), "held: the skill, and it begins as a press");
        assert_eq!(look(&mut t), (false, true, false));
        t.up(1, Pos2::new(700.0, 300.0), false);
        assert_eq!(look(&mut t), (true, false, false), "let go: no tap on top");
        t.down(2, Pos2::new(700.0, 300.0), None);
        t.up(2, Pos2::new(700.0, 300.0), false);
        assert_eq!(look(&mut t), (false, true, true), "a tap is a press");
    }

    /// A button is to the game what a key is: pressed once, held while the finger stays (a blaster goes on firing, a
    /// runner who ducks rolls).
    #[test]
    fn a_button_is_pressed_and_held_as_a_key_is() {
        for (c, bit) in [(Control::Bomb, buttons::USE), (Control::Crouch, buttons::CROUCH), (Control::Jump, buttons::JUMP)] {
            let rect = Rect::from_center_size(Pos2::new(700.0, 300.0), EVec2::splat(50.0));
            let mut t = Touch { placed: vec![Placed { control: c, rect, round: true, top: false }], ..Default::default() };
            t.down(1, rect.center(), None);
            let look = |t: &mut Touch| {
                let it = t.intent(None, |v| v, false);
                (it.pressed & bit != 0, it.held & bit != 0)
            };
            assert_eq!([look(&mut t), look(&mut t), look(&mut t)], [(true, true), (false, true), (false, true)], "{c:?}");
            t.up(1, rect.center(), false);
            assert_eq!(look(&mut t), (false, false), "{c:?}");
        }
    }

    /// Where kegs are to be blown up, a thumb's strike goes for them; anywhere else they are left alone.
    #[test]
    fn what_is_to_be_broken_is_aimed_at() {
        let aims = |scene: &str| foes(&pav_core::Sim::new(scene, 2).unwrap().frame().game.unwrap()).len();
        assert!(aims("trial/keg-chain") >= 3);
        let mut sim = pav_core::Sim::new("level/2", 2).unwrap();
        let g = sim.frame().game.unwrap();
        assert!(g.actors.iter().any(|a| a.team == Team::Neutral), "there are kegs");
        assert_eq!(foes(&g).len(), g.actors.iter().filter(|a| a.team == Team::Monster && !a.dead).count());
    }

    #[test]
    fn running_away_is_not_slowed_by_auto_attack() {
        let foes = [foe(2.0, 0.0, true)];
        assert_eq!(pick_target(Vec3::ZERO, Vec2::new(-1.0, 0.0), &foes, 2.2), None);
        // Strafing past it still strikes.
        assert_eq!(pick_target(Vec3::ZERO, Vec2::new(0.0, 1.0), &foes, 2.2), Some((0, Engage::Strike)));
        assert_eq!(pick_target(Vec3::ZERO, Vec2::new(1.0, 0.0), &foes, 2.2), Some((0, Engage::Strike)));
    }

    #[test]
    fn fingers_find_their_jobs() {
        let mut t = Touch {
            placed: vec![Placed {
                control: Control::Dodge,
                rect: Rect::from_center_size(Pos2::new(700.0, 340.0), EVec2::splat(60.0)),
                round: true,
                top: false,
            }],
            ..Default::default()
        };
        // A thumb on the open game is the stick; it follows the thumb past its edge.
        assert!(!t.down(1, Pos2::new(100.0, 300.0), None));
        t.moved(1, Pos2::new(100.0 + STICK_R * 3.0, 300.0));
        let a = t.stick_axis();
        assert!((a.x - 1.0).abs() < 1e-4 && a.y.abs() < 1e-4, "{a}");
        // A second thumb on the dodge button presses it the moment it lands.
        assert!(!t.down(2, Pos2::new(705.0, 345.0), None));
        let it = t.intent(None, |v| v, true);
        assert!(it.pressed & buttons::DODGE != 0);
        // A window under a finger: egui gets it.
        assert!(t.down(3, Pos2::new(400.0, 200.0), Some(egui::LayerId::new(egui::Order::Middle, egui::Id::new("w")))));
        assert!(t.is_egui_pointer(3));
        assert!(t.up(3, Pos2::new(400.0, 200.0), false));
        // A quick tap on the open game (the stick lifted at once) closes windows.
        t.up(1, Pos2::new(100.0, 300.0), false);
        assert!(!t.down(4, Pos2::new(300.0, 100.0), None));
        t.up(4, Pos2::new(301.0, 100.0), false);
        assert!(t.intent(None, |v| v, true).world_tap);
    }

    #[test]
    fn three_fingers_at_once_and_a_flick_sends_a_window_away() {
        let button = |c, x: f32| Placed {
            control: c,
            rect: Rect::from_center_size(Pos2::new(x, 340.0), EVec2::splat(50.0)),
            round: true,
            top: false,
        };
        let mut t = Touch { placed: vec![button(Control::Potion, 600.0), button(Control::Dodge, 700.0)], ..Default::default() };
        // The stick, the potion and the dodge, three fingers in the same frame.
        assert!(!t.down(1, Pos2::new(100.0, 300.0), None));
        t.moved(1, Pos2::new(100.0, 300.0 - STICK_R));
        assert!(!t.down(2, Pos2::new(600.0, 340.0), None));
        assert!(!t.down(3, Pos2::new(700.0, 340.0), None));
        let it = t.intent(None, |v| v, true);
        assert!(it.move_axis.y > 0.9, "the stick pushes up: {}", it.move_axis);
        assert!(it.pressed & buttons::DODGE != 0 && it.pressed & buttons::POTION != 0, "both buttons");
        for id in 1..=3 {
            t.up(id, Pos2::new(0.0, 0.0), true);
        }
        // A quick sideways flick across a window sends it away...
        let w = egui::LayerId::new(egui::Order::Middle, egui::Id::new("inventory"));
        assert!(t.down(4, Pos2::new(400.0, 200.0), Some(w)));
        t.moved(4, Pos2::new(560.0, 210.0));
        t.up(4, Pos2::new(560.0, 210.0), false);
        assert_eq!(t.intent(None, |v| v, true).flicked, Some(w));
        // ...a drag down it (scrolling the bag) does not, nor does a slide along a slider.
        assert!(t.down(5, Pos2::new(400.0, 200.0), Some(w)));
        t.up(5, Pos2::new(410.0, 360.0), false);
        assert_eq!(t.intent(None, |v| v, true).flicked, None);
        assert!(t.down(6, Pos2::new(400.0, 200.0), Some(w)));
        t.on_slider(6);
        t.up(6, Pos2::new(560.0, 200.0), false);
        assert_eq!(t.intent(None, |v| v, true).flicked, None);
    }

    #[test]
    fn swiped_things_stay_away_until_they_change() {
        let mut s = Swipes::default();
        let id = egui::Id::new("toast");
        let r = Rect::from_min_size(Pos2::new(100.0, 100.0), EVec2::new(200.0, 40.0));
        assert!(s.place(id, 1, r).is_some());
        s.begin_frame();
        let hit = s.hit(Pos2::new(150.0, 120.0)).unwrap();
        s.held = Some((hit, EVec2::new(90.0, 0.0)));
        assert!(s.place(id, 1, r).unwrap().offset.x > 80.0);
        s.release(hit, EVec2::new(90.0, 0.0), false, false);
        s.gone.get_mut(&id).unwrap().1 = Instant::now() - std::time::Duration::from_secs(1);
        assert!(s.place(id, 1, r).is_none());
        assert!(s.is_gone(id, 1));
        // New content shows again.
        assert!(s.place(id, 2, r).is_some());
        // A short drag springs back.
        s.begin_frame();
        s.release(id, EVec2::new(20.0, 0.0), false, false);
        assert!(s.place(id, 2, r).is_some());
    }
}

#[cfg(test)]
mod egui_taps {
    use egui::{Event, Pos2, RawInput, Rect};

    fn frame(ctx: &egui::Context, events: Vec<Event>, clicked: &mut bool) {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 400.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            egui::Window::new("w").fixed_pos([100.0, 100.0]).vscroll(true).max_height(300.0).show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_exact_size(egui::vec2(50.0, 50.0), egui::Sense::click());
                *clicked |= r.clicked();
                ui.allocate_exact_size(egui::vec2(50.0, 500.0), egui::Sense::hover());
            });
        });
        out.textures_delta.clear();
    }

    #[test]
    fn a_quick_tap_clicks() {
        let ctx = egui::Context::default();
        let mut clicked = false;
        frame(&ctx, vec![], &mut clicked);
        frame(&ctx, vec![], &mut clicked);
        let pos = Pos2::new(130.0, 150.0);
        let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(7), phase, pos, force: None };
        let button =
            |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(
            &ctx,
            vec![
                touch(egui::TouchPhase::Start),
                Event::PointerMoved(pos),
                button(true),
                touch(egui::TouchPhase::End),
                button(false),
                Event::PointerGone,
            ],
            &mut clicked,
        );
        frame(&ctx, vec![], &mut clicked);
        assert!(clicked, "press and release in one frame");
        // Press in one frame, release in a later one.
        clicked = false;
        frame(&ctx, vec![touch(egui::TouchPhase::Start), Event::PointerMoved(pos), button(true)], &mut clicked);
        frame(&ctx, vec![], &mut clicked);
        frame(&ctx, vec![touch(egui::TouchPhase::End), button(false), Event::PointerGone], &mut clicked);
        frame(&ctx, vec![], &mut clicked);
        assert!(clicked, "press and release in different frames");
    }
}
