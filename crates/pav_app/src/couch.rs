//! Same-screen co-op (52in1 catalogue v1, "Playing together": `same-screen co-op 2-4`): up to
//! three more players, each on a controller of their own, join the hero on one screen. A pad
//! that is not the player's own shows "✕ Join" (every pad isn't where they have the keyboard: the pause
//! menu's "Play together", `menu::Together`); Cross or Options there adds a hero for it
//! (`Sim::join`, at the hero's level: Kestrel, Ysolde, then the Wanderer), and holding
//! Options a moment takes it out again. Each local hero plays as the game's own does (the party
//! of the shared world, `pav_core::arpg::party`): monsters go for the nearest, kills count for
//! whoever made them, travel takes everyone. The screen keeps everyone in view: the camera
//! frames the party and draws back as it spreads, and a player who strays too far is brought
//! back to the hero. Local players don't trade or open the hero's windows: they fight and level
//! up, spend their points and wear what is better by themselves, and the rest of what they find is
//! the hero's (`Game::look_after`). Online rounds (52in1 sessions) have the hub's modes instead.
//!
//! A game of the hook with seats for several (`Game::SEATS`) has it with nothing to write: a
//! controller joins the next seat and plays as the first does. The camera frames everyone, unless the
//! game has its own; or each has a picture of their own (`Screen::split`, `pav_view::split`). Where a game's screen has
//! things to take (`Screen::points`), each goes about among them with their own pad: on their picture, or on the first
//! player's with a ring in their colour (`pav_ui::pointing`).

use glam::{Vec2, Vec3};
use pav_core::InputFrame;
use pav_core::arpg::GameFrame;
use pav_core::arpg::combat::Team;
use pav_core::frame::RenderFrame;
use pav_core::input::buttons;
use pav_ui::glyph::{Glyph, Pad, PadStyle, Prompt};
use pav_view::camera::CameraRig;

use crate::input::ExtraPad;
use crate::simhost::SimHost;

/// The seats local players take (the game's own hero is seat 0) and who they play.
const SEATS: [(u32, &str); 3] = [(1, "kestrel"), (2, "ysolde"), (3, "wanderer")];
/// Farther than this from the hero, a local player is brought back beside them; and the farthest of them is when it would
/// take the camera more than so many times as far back as it stands to have everybody in the picture.
const LEASH: f32 = 15.0;
const BACK: f32 = 2.0;
/// Seconds the camera takes to draw back, or to come closer again.
const DRAW: f32 = 0.12;
/// Seconds Options is held to leave.
const LEAVE_HOLD: f32 = 1.2;

/// A local player.
pub struct Local {
    pub seat: u32,
    who: &'static str,
    /// Their controller (gilrs's id).
    pub pad: usize,
    leave: f32,
    /// Where they last aimed (a unit direction on the ground): kept while the right stick rests.
    aim: Vec2,
}

#[derive(Default)]
pub struct Couch {
    pub players: Vec<Local>,
    /// Controllers connected that have not joined.
    pub waiting: Vec<usize>,
    /// The camera's distance before the party spread it.
    base_distance: Option<f32>,
    /// Their own cameras, in a split screen.
    pub beside: pav_view::split::Beside,
    /// What their pads are on, of what a game's screen has to take.
    pub pointings: pav_ui::pointing::Pointings,
}

impl Couch {
    pub fn active(&self) -> bool {
        !self.players.is_empty()
    }

    /// One frame: joins, leaves, each local player's input, and stragglers brought back.
    /// `allowed`: the game is being played here (no menu, no 52in1 round); `joining`: somebody can come in all the
    /// same (the menu's page for it is open). Returns what to tell the players.
    pub fn frame(
        &mut self,
        pads: &[ExtraPad],
        now: &RenderFrame,
        host: &SimHost,
        rig: &CameraRig,
        aspect: f32,
        dt: f32,
        allowed: bool,
        joining: bool,
    ) -> Vec<String> {
        let mut said = Vec::new();
        let game = now.game.as_deref();
        let most = seats(now);
        // Out of the game, into one with fewer seats, or a controller unplugged: those players leave.
        let room = |p: &&Local| most > 1 && p.seat < most;
        let gone: Vec<u32> =
            self.players.iter().filter(|p| !room(p) || !pads.iter().any(|x| x.id == p.pad)).map(|p| p.seat).collect();
        for seat in gone {
            self.remove(seat, host);
            said.push(pav_core::t!("couch.left", player = seat as i64 + 1));
        }
        self.waiting = pads.iter().map(|p| p.id).filter(|id| !self.players.iter().any(|p| p.pad == *id)).collect();
        if most < 2 {
            self.base_distance = None;
            return said;
        }
        // The world is another than they came into (a reset, another place of the pavilion's): they come along.
        let level = game.and_then(|g| g.hero.as_ref()).map_or(1, |h| h.level);
        for (seat, who) in self.players.iter().map(|p| (p.seat, p.who)).filter(|(s, _)| !now.seats.iter().any(|n| n.0 == *s)) {
            seat_in(host, seat, who, level);
        }
        // Joining. (The press that does it is no roll as well.)
        let mut joined = Vec::new();
        for pad in pads.iter().filter(|p| self.waiting.contains(&p.id)) {
            let wants = pad.taps.iter().any(|b| matches!(b, Pad::Cross | Pad::Options));
            let open = SEATS.iter().filter(|(s, _)| *s < most);
            let Some(&(seat, who)) = open.into_iter().find(|(s, _)| !self.players.iter().any(|p| p.seat == *s)) else {
                break;
            };
            if (allowed || joining) && wants {
                seat_in(host, seat, who, level);
                self.players.push(Local { seat, who, pad: pad.id, leave: 0.0, aim: Vec2::Y });
                joined.push(seat);
                said.push(pav_core::t!("couch.joined", player = seat as i64 + 1));
            }
        }
        self.waiting.retain(|id| !self.players.iter().any(|p| p.pad == *id));
        let hero = place(now, 0);
        // Who has gone too far for everybody to be in the picture.
        let standing = Self::standing(now);
        let feet: Vec<Vec3> = standing.iter().map(|s| s.1).collect();
        let most = self.base_distance.unwrap_or(rig.params.distance) * BACK;
        let wide = now.beside.is_empty() && self.picture(&feet, rig.target.y, rig, aspect).1 > most;
        let far = |f: Vec3| hero.map_or(0.0, |h| (f - h).length());
        let farthest = standing.iter().filter(|_| wide).max_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|s| s.0);
        let mut leaving = Vec::new();
        for p in self.players.iter_mut() {
            let Some(pad) = pads.iter().find(|x| x.id == p.pad) else { continue };
            let st = &pad.state;
            // Holding Options takes the player out.
            p.leave = if st.held.contains(&Pad::Options) { p.leave + dt } else { 0.0 };
            if p.leave >= LEAVE_HOLD {
                leaving.push(p.seat);
                continue;
            }
            let feet = place(now, p.seat);
            let seat = p.seat;
            let rig = self.beside.rig(seat).unwrap_or(rig);
            match allowed && !joined.contains(&seat) {
                true => {
                    let mut input = local_input(st, &pad.taps, rig, feet, &mut p.aim, game.is_some());
                    if game.is_none() {
                        input.raw.look = crate::input::turned(st.right, dt);
                        // (The D-pad is the way from one to the next.)
                        let own = now.beside.iter().find(|b| b.0 == seat).map_or(&now.hud.screen, |b| &b.1.hud.screen);
                        if let Some(s) = own.as_ref().filter(|s| s.menu.is_none()) {
                            let dpad = st.dpad();
                            if s.points && dpad != Vec2::ZERO {
                                (input.held, input.pressed) =
                                    (input.held & !buttons::INTERACT, input.pressed & !buttons::INTERACT);
                            }
                            self.pointings.entry(seat).or_default().by_pad(s, &mut input, dpad + st.left, dt);
                        }
                    }
                    host.shared.steer(seat, input);
                }
                false => host.shared.rest(seat),
            }
            // A straggler (or one left behind by the hero's travel) comes back beside the hero.
            // (In Shardfall: where a player may be is another game's own business.)
            let id = game.and_then(|g| hero_id(g, seat));
            if let (Some(id), Some(f), Some(h)) = (id, feet, hero) {
                if (f - h).length() > LEASH || farthest == Some(seat) {
                    let at = h + Vec3::new(((seat as f32) - 2.0) * 1.2, 0.0, 1.0);
                    host.exec(move |sim| {
                        sim.set_position(id, at);
                    });
                }
            }
        }
        for seat in leaving {
            self.remove(seat, host);
            said.push(pav_core::t!("couch.left", player = seat as i64 + 1));
        }
        said
    }

    fn remove(&mut self, seat: u32, host: &SimHost) {
        self.players.retain(|p| p.seat != seat);
        self.pointings.remove(&seat);
        host.shared.rest(seat);
        host.exec(move |sim| sim.leave(seat));
    }

    /// The first player wants a controller, and every one of them is somebody's: who came last gives theirs up, and leaves.
    pub fn give_up_one(&mut self, host: &SimHost) {
        if let Some(seat) = self.players.last().map(|p| p.seat).filter(|_| self.waiting.is_empty()) {
            self.remove(seat, host);
        }
    }

    /// The feet of everybody to be in the picture, by seat: who is up.
    fn standing(now: &RenderFrame) -> Vec<(u32, Vec3)> {
        let up = |id| now.game.as_ref().is_none_or(|g| g.actors.iter().any(|a| a.id == id && !a.dead));
        now.seats.iter().filter(|s| up(s.1)).filter_map(|s| Some((s.0, place(now, s.0)?))).collect()
    }

    /// Where the camera looks, and from how far, to have them all in its picture (`CameraRig::take_in`).
    fn picture(&self, feet: &[Vec3], height: f32, rig: &CameraRig, aspect: f32) -> (Vec3, f32) {
        let mid = feet.iter().copied().sum::<Vec3>() / feet.len().max(1) as f32;
        rig.take_in(feet, Vec3::new(mid.x, height, mid.z), self.base_distance.unwrap_or(rig.params.distance), aspect)
    }

    /// The camera: on the party's middle, and back and aside as it takes to have everyone in the picture.
    pub fn camera(&mut self, now: &RenderFrame, focus: Vec3, rig: &mut CameraRig, aspect: f32, dt: f32) -> Vec3 {
        if !self.active() || !now.beside.is_empty() {
            if let Some(d) = self.base_distance.take() {
                rig.params.distance = d;
            }
            return focus;
        }
        let base = *self.base_distance.get_or_insert(rig.params.distance);
        let feet: Vec<Vec3> = Self::standing(now).into_iter().map(|s| s.1).collect();
        if feet.is_empty() {
            return focus;
        }
        let (at, far) = self.picture(&feet, focus.y, rig, aspect);
        // (A game that lets them go anywhere gets no map of it.)
        let far = far.min(base * BACK * 2.0);
        rig.params.distance += (far - rig.params.distance) * (1.0 - (-dt / DRAW).exp());
        at
    }

    /// Each local player's name over their character, in Shardfall their card too (top left,
    /// under the place and the goal); the waiting controllers' "join" prompt.
    pub fn hud(
        &self,
        ctx: &egui::Context,
        now: &RenderFrame,
        proj: &pav_ui::arpg_ui::Projector,
        style: PadStyle,
        allowed: bool,
        touch: bool,
    ) {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("couch")));
        let screen = ctx.content_rect();
        let cards = now.game.as_deref().map_or(54.0, |g| pav_ui::arpg_ui::card_end(screen, g, touch));
        // (In a split screen each has a picture of their own, and no name over themselves.)
        for (k, pl) in self.players.iter().enumerate().filter(|_| now.beside.is_empty()) {
            let color = crate::round::seat_color(pl.seat);
            let name = pav_core::t!("couch.player", player = pl.seat as i64 + 1);
            let actor = now.game.as_ref().and_then(|g| hero_id(g, pl.seat).and_then(|id| g.actors.iter().find(|a| a.id == id)));
            if let Some(a) = actor {
                let top = egui::pos2(14.0, cards + k as f32 * 40.0);
                p.circle_filled(top + egui::vec2(8.0, 10.0), 7.0, color);
                p.text(
                    top + egui::vec2(22.0, 0.0),
                    egui::Align2::LEFT_TOP,
                    pav_core::t!("couch.card", player = name.as_str(), level = a.level as i64),
                    egui::FontId::proportional(16.0),
                    egui::Color32::WHITE,
                );
                let bar = egui::Rect::from_min_size(top + egui::vec2(22.0, 21.0), egui::vec2(150.0, 7.0));
                p.rect_filled(bar.expand(1.5), 3.0, egui::Color32::from_black_alpha(200));
                let mut fill = bar;
                fill.set_width(bar.width() * if a.dead { 0.0 } else { a.life });
                p.rect_filled(fill, 2.0, egui::Color32::from_rgb(200, 40, 40));
            }
            let head = place(now, pl.seat).and_then(|f| proj.to_screen(f + Vec3::Y * (actor.map_or(1.75, |a| a.height) + 0.5)));
            if let Some(at) = head {
                let font = egui::FontId::proportional(15.0);
                let dark = egui::Color32::from_black_alpha(200);
                p.text(at + egui::vec2(1.0, 1.0), egui::Align2::CENTER_BOTTOM, &name, font.clone(), dark);
                p.text(at, egui::Align2::CENTER_BOTTOM, &name, font, color);
            }
        }
        if allowed && !self.waiting.is_empty() && self.players.len() + 1 < seats(now) as usize {
            let prompts = [Prompt { glyphs: vec![Glyph::Pad(Pad::Cross)], label: pav_core::t!("couch.join") }];
            pav_ui::glyph::row(
                &p,
                screen.right_bottom() - egui::vec2(18.0, 18.0),
                egui::Align2::RIGHT_BOTTOM,
                &prompts,
                24.0,
                style,
                egui::Color32::from_white_alpha(220),
            );
        }
    }
}

/// Puts a local player into the world, unless they are there.
fn seat_in(host: &SimHost, seat: u32, who: &'static str, level: u32) {
    host.exec(move |sim| {
        if !sim.seated(seat) {
            sim.join(seat, who);
            sim.set_party_level(seat, level);
        }
    });
}

/// How many can play here on one screen: Shardfall's party (not in a trial), or as many as a
/// game of the hook seats.
pub fn seats(now: &RenderFrame) -> u32 {
    match (&now.game, now.hud.play) {
        (Some(g), _) if g.trial.is_some() => 1,
        (Some(_), _) => 1 + SEATS.len() as u32,
        (None, Some(key)) => pav_core::games::find(key).map_or(1, |g| g.seats).min(1 + SEATS.len() as u32),
        _ => 1,
    }
}

/// Where a seat's character stands.
fn place(now: &RenderFrame, seat: u32) -> Option<Vec3> {
    let first = || now.player.filter(|_| seat == 0 && now.seats.is_empty());
    let id = now.seats.iter().find(|s| s.0 == seat).map(|s| s.1).or_else(first)?;
    let o = now.objects.iter().find(|o| o.id == id)?;
    Some(o.pos - Vec3::Y * o.puppet.as_ref().map_or(0.0, |p| p.feet_offset))
}

/// A seat's hero in the game frame.
fn hero_id(g: &GameFrame, seat: u32) -> Option<pav_core::EntityId> {
    match g.heroes.iter().find(|(s, _)| *s == seat) {
        Some((_, id)) => Some(*id),
        // Outside a shared world the game's own hero has no seat listed: the first hero actor.
        None if seat == 0 => g.actors.iter().find(|a| a.team == Team::Hero).map(|a| a.id),
        None => None,
    }
}

/// A local player's input from their pad: the game's layout (`pav_ui::controls`), moving and
/// aiming as the camera sees it, and for a game of the hook the sticks and triggers as they are.
/// In Shardfall use (D-pad right) is the hero's alone.
fn local_input(
    st: &crate::input::PadState,
    taps: &[Pad],
    rig: &CameraRig,
    feet: Option<Vec3>,
    aim: &mut Vec2,
    shardfall: bool,
) -> InputFrame {
    let table = if shardfall { pav_ui::controls::GAME_PAD } else { pav_ui::controls::ROOM_PAD };
    let bit = |b: &Pad| table.iter().find(|(p, _)| p == b).map(|(_, bit)| *bit).unwrap_or(0);
    let mut held = st.held.iter().map(bit).fold(0, |a, b| a | b);
    let mut pressed = taps.iter().map(bit).fold(0, |a, b| a | b);
    if shardfall {
        held &= !buttons::INTERACT;
        pressed &= !buttons::INTERACT;
    }
    let move_dir = rig.relative_move(st.left);
    if st.right.length() > 0.2 {
        *aim = rig.relative_move(st.right).normalize_or(*aim);
    } else if move_dir.length() > 0.3 {
        *aim = move_dir.normalize_or(*aim);
    }
    let raw = pav_core::input::Raw { left: st.left, right: st.right, triggers: Vec2::new(st.l2, st.r2), ..Default::default() };
    InputFrame {
        move_dir,
        held: held | pressed,
        pressed,
        aim: feet.map(|f| f + Vec3::new(aim.x, 0.0, aim.y) * 5.0),
        raw: if shardfall { Default::default() } else { raw },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_pad_plays_the_games_layout_but_never_trades() {
        let rig = CameraRig::default();
        let st = crate::input::PadState { held: vec![Pad::Square, Pad::Right], ..Default::default() };
        let mut aim = Vec2::Y;
        let i = local_input(&st, &[Pad::Cross, Pad::Right], &rig, Some(Vec3::ZERO), &mut aim, true);
        assert_eq!(i.pressed, buttons::DODGE, "Cross dodges; use is the hero's");
        assert_ne!(i.held & buttons::PRIMARY, 0, "Square is the basic attack");
        assert_eq!(i.held & buttons::INTERACT, 0);
        assert!(i.aim.is_some());
    }

    /// Two more controllers in the starter game: they join, walk, and go.
    #[test]
    fn pads_join_a_hook_game_with_seats() {
        let host = SimHost::start(pav_core::Sim::new("starter", 1).unwrap());
        let (mut couch, rig) = (Couch::default(), CameraRig::default());
        let pad = |id, taps: &[Pad], left| ExtraPad {
            id,
            taps: taps.to_vec(),
            state: crate::input::PadState { left, ..Default::default() },
        };
        let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
        couch.frame(&[pad(7, &[], Vec2::ZERO)], &now(&host), &host, &rig, 1.78, 0.1, true, false);
        assert_eq!((couch.players.len(), couch.waiting.len()), (0, 1), "it asks first");
        couch.frame(
            &[pad(7, &[Pad::Cross], Vec2::ZERO), pad(8, &[Pad::Cross], Vec2::ZERO)],
            &now(&host),
            &host,
            &rig,
            1.78,
            0.1,
            true,
            false,
        );
        assert_eq!(couch.players.len(), 2);
        let walk = [pad(7, &[], Vec2::X), pad(8, &[], Vec2::ZERO)];
        let from = place(&now(&host), 1).unwrap();
        for _ in 0..30 {
            couch.frame(&walk, &now(&host), &host, &rig, 1.78, 1.0 / 60.0, true, false);
            let others = host.shared.others();
            host.exec(move |sim| {
                others.iter().for_each(|(seat, i)| sim.steer(*seat, *i));
                sim.step(&InputFrame::default());
            });
        }
        let f = now(&host);
        assert!(place(&f, 1).unwrap().distance(from) > 1.0, "the first of them walks");
        assert_eq!(f.seats.len(), 3);
        // Unplugged: they go.
        couch.frame(&walk[..1], &f, &host, &rig, 1.78, 0.1, true, false);
        assert_eq!(now(&host).seats.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1]);
    }
    /// The world starts over under them (Reset scene, another place): they are in it again, and no more than once.
    #[test]
    fn a_reset_does_not_lose_who_plays_along() {
        for scene in ["town", "starter"] {
            let host = SimHost::start(pav_core::Sim::new(scene, 1).unwrap());
            let (mut couch, rig) = (Couch::default(), CameraRig::default());
            let pad = |taps: &[Pad]| [ExtraPad { id: 7, taps: taps.to_vec(), state: Default::default() }];
            let seats = |host: &SimHost| host.query(|sim| sim.frame()).unwrap().seats.iter().map(|s| s.0).collect::<Vec<_>>();
            let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
            couch.frame(&pad(&[Pad::Cross]), &now(&host), &host, &rig, 1.78, 0.1, true, false);
            assert_eq!(seats(&host), [0, 1], "{scene}");
            host.exec(|sim| sim.reset().unwrap());
            let empty = now(&host);
            (0..3).for_each(|_| drop(couch.frame(&pad(&[]), &empty, &host, &rig, 1.78, 0.1, true, false)));
            assert_eq!(seats(&host), [0, 1], "{scene}: back, and once");
        }
    }

    /// A game where nobody walks, two at one screen: the second's own pad goes among the stones and turns one.
    #[test]
    fn a_second_pad_takes_what_it_is_on() {
        let host = SimHost::start(pav_core::Sim::new("pairs", 1).unwrap());
        let (mut couch, mut rig) = (Couch::default(), CameraRig::default());
        let pad = |taps: &[Pad], held: &[Pad]| {
            [ExtraPad { id: 7, taps: taps.to_vec(), state: crate::input::PadState { held: held.to_vec(), ..Default::default() } }]
        };
        let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
        let ctx = egui::Context::default();
        pav_ui::fonts::install_embedded(&ctx, "en", &[]);
        let mut first = pav_ui::pointing::Pointing::default();
        let mut frame = |couch: &mut Couch, taps: &[Pad], held: &[Pad]| {
            let f = now(&host);
            couch.frame(&pad(taps, held), &f, &host, &rig, 1.78, 0.1, true, false);
            rig.snap(f.focus);
            let vp = rig.view_proj(1.78);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let (ctx, s) = (ui.ctx().clone(), f.hud.screen.as_ref().unwrap());
                let part = pav_ui::screen::Part::whole(&ctx);
                pav_ui::screen::draw(&ctx, &part, s, None, &part.projector(vp), &mut first, None);
                pav_ui::screen::marks(&ctx, &part, s, &first, &mut couch.pointings, crate::round::seat_color);
            });
            out.textures_delta.clear();
            let others = host.shared.others();
            host.exec(move |sim| {
                others.iter().for_each(|(seat, i)| sim.steer(*seat, *i));
                sim.step(&InputFrame::default());
            });
        };
        frame(&mut couch, &[Pad::Cross], &[]);
        (0..2).for_each(|_| frame(&mut couch, &[], &[]));
        let on = couch.pointings[&1].on();
        frame(&mut couch, &[], &[Pad::Right]);
        frame(&mut couch, &[], &[]);
        let to = couch.pointings[&1].on();
        assert!(to != on && to >= 10, "from {on} to {to}");
        frame(&mut couch, &[Pad::Cross], &[]);
        let up = host.query(|sim| sim.play().unwrap().status(sim)["up"].clone()).unwrap();
        assert_eq!(up, serde_json::json!([to - 10]), "the stone they were on is turned");
    }

    /// With the only controller a friend's, who takes one in hand themselves takes that.
    #[test]
    fn a_controller_goes_back_to_the_first() {
        let host = SimHost::start(pav_core::Sim::new("town", 1).unwrap());
        let (mut couch, rig) = (Couch::default(), CameraRig::default());
        let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
        let mut pads = vec![ExtraPad { id: 4, taps: vec![Pad::Cross], state: Default::default() }];
        couch.frame(&pads, &now(&host), &host, &rig, 1.78, 0.1, true, false);
        assert_eq!(couch.players.len(), 1);
        pads[0].taps.clear();
        couch.frame(&pads, &now(&host), &host, &rig, 1.78, 0.1, true, false);
        couch.give_up_one(&host);
        assert!(couch.players.is_empty());
        // One that nobody has is theirs, and nobody has to go.
        pads[0].taps = vec![Pad::Cross];
        pads.push(ExtraPad { id: 5, taps: Vec::new(), state: Default::default() });
        couch.frame(&pads, &now(&host), &host, &rig, 1.78, 0.1, true, false);
        couch.give_up_one(&host);
        assert_eq!(couch.players.len(), 1);
    }

    /// Into a game with fewer seats come as many as it has; the others' controllers wait to join again.
    #[test]
    fn a_smaller_game_takes_whom_it_has_room_for() {
        let host = SimHost::start(pav_core::Sim::new("town", 1).unwrap());
        let (mut couch, rig) = (Couch::default(), CameraRig::default());
        let pads = |tap: &[Pad]| [7, 8, 9].map(|id| ExtraPad { id, taps: tap.to_vec(), state: Default::default() });
        let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
        couch.frame(&pads(&[Pad::Cross]), &now(&host), &host, &rig, 1.78, 0.1, true, false);
        assert_eq!(couch.players.len(), 3);
        let mut small = now(&host);
        (small.game, small.hud.play) = (None, Some("starter"));
        let most = seats(&small);
        couch.players.push(Local { seat: most, who: "x", pad: 9, leave: 0.0, aim: Vec2::Y });
        couch.frame(&pads(&[]), &small, &host, &rig, 1.78, 0.1, true, false);
        assert!(couch.players.iter().all(|p| p.seat < most), "{:?}", couch.players.iter().map(|p| p.seat).collect::<Vec<_>>());
    }

    /// Somebody comes in from the menu's page for it, and from no other.
    #[test]
    fn a_friend_joins_from_the_menu() {
        let host = SimHost::start(pav_core::Sim::new("town", 1).unwrap());
        let (mut couch, rig) = (Couch::default(), CameraRig::default());
        let pad = [ExtraPad { id: 7, taps: vec![Pad::Cross], state: Default::default() }];
        let now = host.query(|sim| sim.frame()).unwrap();
        couch.frame(&pad, &now, &host, &rig, 1.78, 0.1, false, false);
        assert!(couch.players.is_empty(), "behind a menu nobody does");
        couch.frame(&pad, &now, &host, &rig, 1.78, 0.1, false, true);
        assert_eq!(couch.players.iter().map(|p| p.seat).collect::<Vec<_>>(), [1]);
    }

    /// Friends who go apart are all in the picture, as far as it draws back; who goes farther is back beside the hero.
    #[test]
    fn friends_on_one_screen_are_all_in_its_picture() {
        let host = SimHost::start(pav_core::Sim::new("town", 1).unwrap());
        let (mut couch, mut rig) = (Couch::default(), CameraRig::default());
        let pad = |id, taps: &[Pad]| ExtraPad { id, taps: taps.to_vec(), state: Default::default() };
        let now = |host: &SimHost| host.query(|sim| sim.frame()).unwrap();
        couch.frame(&[pad(7, &[Pad::Cross]), pad(8, &[Pad::Cross])], &now(&host), &host, &rig, 1.78, 0.1, true, false);
        let pads = [pad(7, &[]), pad(8, &[])];
        let put = |z: [f32; 2]| {
            host.exec(move |sim| {
                let hero = sim.feet(sim.state.player.unwrap()).unwrap();
                let ids: Vec<_> = sim.state.game.as_ref().unwrap().party.iter().filter_map(|m| m.id).collect();
                for (id, z) in ids.into_iter().zip(z) {
                    sim.set_position(id, hero + Vec3::new(0.0, 0.0, z));
                }
            })
        };
        let apart = |host: &SimHost| {
            let f = now(host);
            [1, 2].map(|s| (place(&f, s).unwrap().z - place(&f, 0).unwrap().z).round() as i32)
        };
        put([-11.0, 11.0]);
        for _ in 0..90 {
            let f = now(&host);
            couch.frame(&pads, &f, &host, &rig, 1.78, 1.0 / 60.0, true, false);
            let at = couch.camera(&f, place(&f, 0).unwrap() + Vec3::Y * 0.9, &mut rig, 1.78, 1.0 / 60.0);
            rig.update(at, 1.0 / 60.0);
        }
        assert_eq!(apart(&host), [-11, 11], "there is room for them");
        let (f, to_screen) = (now(&host), rig.view_proj(1.78));
        for seat in 0..3 {
            let at = to_screen.project_point3(place(&f, seat).unwrap() + Vec3::Y);
            assert!(at.x.abs() < 0.9 && at.y.abs() < 0.9, "player {seat} is at {at}");
        }
        put([-13.5, 14.5]);
        couch.frame(&pads, &now(&host), &host, &rig, 1.78, 1.0 / 60.0, true, false);
        assert_eq!(apart(&host).map(|z| z.abs() < 2), [false, true], "too far to have both: the farther one is back");
    }
}
