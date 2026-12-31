//! Graphics quality: how much of the screen's resolution the scene is drawn at and which costly
//! effects run. Low, Medium and High stay as chosen. Auto finds its own place on a ladder of
//! rungs, from everything down to half the resolution with the effects off, by how long frames
//! take: a gaming PC stays at the top, a laptop's or a phone's chip settles where it runs smoothly.

use pav_view::materials::MaterialDetail;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    Auto,
    Low,
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Auto, Quality::Low, Quality::Medium, Quality::High];

    /// The setting's name in the player's language.
    pub fn name(self) -> String {
        match self {
            Quality::Auto => pav_core::t!("menu.quality.auto"),
            Quality::Low => pav_core::t!("menu.quality.low"),
            Quality::Medium => pav_core::t!("menu.quality.medium"),
            Quality::High => pav_core::t!("menu.quality.high"),
        }
    }
}

/// Which costly effects run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effects {
    /// None of them, and materials keep one layer.
    Few,
    /// Bloom, halos and haze, and materials with their first layer; no bounced light or shafts.
    Most,
    All,
}

impl Effects {
    /// Turns off what these can't afford (on top of the scene's and the look's own settings).
    pub fn trim(self, v: &mut pav_view::ViewSettings) {
        if self < Effects::All {
            v.material_detail = v.material_detail.min(MaterialDetail::FirstLayer);
            v.gi = 0.0;
            v.shafts = 0.0;
        }
        if self < Effects::Most {
            v.haze = 0.0;
            v.halos = 0.0;
            v.bloom = 0.0;
            v.distortion = false;
        }
    }
}

/// What the next frame is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// Share of the target's width and height.
    pub scale: f32,
    /// Point lights that cast shadows.
    pub shadow_lights: usize,
    pub effects: Effects,
}

const fn plan(scale: f32, shadow_lights: usize, effects: Effects) -> Plan {
    Plan { scale, shadow_lights, effects }
}

/// Auto's ladder, the best first.
const LADDER: [Plan; 7] = [
    plan(1.0, pav_render::shadows::MAX_SHADOW_LIGHTS, Effects::All),
    plan(1.0, 2, Effects::Most),
    plan(0.85, 1, Effects::Most),
    plan(0.72, 1, Effects::Most),
    plan(0.62, 0, Effects::Most),
    plan(0.55, 0, Effects::Few),
    plan(0.45, 0, Effects::Few),
];
/// Where a phone or tablet starts, and the best it gets (its screen is small, its battery too).
const TOUCH_RUNG: usize = 1;
/// Where a chip that shares the computer's memory starts (`integrated`).
const INTEGRATED_RUNG: usize = 1;
/// The most pixels a touch screen draws (its own can be three to a point).
const TOUCH_PIXELS: f32 = 1.0e6;

/// Slower than this is not smooth (ms a frame, over a second); faster is, with room to spare.
const SLOW: f32 = 21.5;
const SMOOTH: f32 = 17.7;
/// Longer than this is not drawing: a hidden tab, a level being built.
const HITCH: f32 = 250.0;
/// How long frames are averaged over (ms): at first quickly, so that a slow chip isn't left
/// struggling through a player's first look, then with patience.
const WINDOW: (f32, f32) = (300.0, 1000.0);
const FIRST_SECONDS: f32 = 6.0;
/// Seconds of smooth frames before trying the next rung up, at first and at most.
const PATIENCE: (f32, f32) = (5.0, 160.0);

/// Follows how long frames take and says how the next is drawn.
pub struct Scaler {
    rung: usize,
    ms: f32,
    frames: u32,
    /// Seconds of smooth frames in a row.
    calm: f32,
    /// How many it takes to climb: doubled when a climb turns out too much.
    patience: f32,
    /// Seconds since the last climb, and since the first frame.
    climbed: f32,
    age: f32,
    /// A chip that shares the computer's memory: Auto starts a rung down.
    pub integrated: bool,
    started: bool,
    pub plan: Plan,
}

impl Default for Scaler {
    fn default() -> Self {
        Self {
            rung: 0,
            ms: 0.0,
            frames: 0,
            calm: 0.0,
            patience: PATIENCE.0,
            climbed: f32::INFINITY,
            age: 0.0,
            integrated: false,
            started: false,
            plan: LADDER[0],
        }
    }
}

impl Scaler {
    /// Called once per drawn frame with how long the last took (ms) and the target's size in
    /// pixels.
    pub fn update(&mut self, q: Quality, touch: bool, frame_ms: f32, size: (u32, u32)) -> Plan {
        let pixels = (size.0 as f32 * size.1 as f32).max(1.0);
        let within = |most: f32| (most / pixels).sqrt().min(1.0);
        let top = if touch { TOUCH_RUNG } else { 0 };
        let mut plan = match q {
            Quality::Low => plan(within(0.5e6), 0, Effects::Few),
            Quality::Medium => plan(within(1.0e6), 1, Effects::Most),
            Quality::High => LADDER[0],
            Quality::Auto => {
                if !self.started {
                    self.started = true;
                    self.rung = top.max(if self.integrated { INTEGRATED_RUNG } else { 0 });
                }
                self.follow(frame_ms, top);
                LADDER[self.rung]
            }
        };
        if touch && q != Quality::Low && q != Quality::Medium {
            // (High on a touch screen: twice Auto's pixels.)
            plan.scale *= within(if q == Quality::High { TOUCH_PIXELS * 2.0 } else { TOUCH_PIXELS });
        }
        plan.scale = plan.scale.clamp(0.2, 1.0);
        self.plan = plan;
        plan
    }

    /// A window at a time: slow frames go down a rung (very slow ones two), and a while of smooth
    /// ones tries the next up. A climb that proves too much comes straight back down, and the
    /// next waits twice as long, so the picture doesn't pump.
    fn follow(&mut self, frame_ms: f32, top: usize) {
        if frame_ms > HITCH {
            return;
        }
        self.ms += frame_ms;
        self.frames += 1;
        self.age += frame_ms / 1000.0;
        if self.ms < if self.age < FIRST_SECONDS { WINDOW.0 } else { WINDOW.1 } {
            return;
        }
        let avg = self.ms / self.frames as f32;
        let secs = self.ms / 1000.0;
        (self.ms, self.frames) = (0.0, 0);
        self.climbed += secs;
        if avg > SLOW {
            if self.climbed < 6.0 {
                self.patience = (self.patience * 2.0).min(PATIENCE.1);
            }
            self.climbed = f32::INFINITY;
            self.calm = 0.0;
            self.rung = (self.rung + if avg > SLOW * 2.0 { 2 } else { 1 }).min(LADDER.len() - 1);
        } else if avg < SMOOTH {
            self.calm += secs;
            if self.calm >= self.patience && self.rung > top {
                self.rung -= 1;
                self.calm = 0.0;
                self.climbed = 0.0;
            }
        } else {
            self.calm = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: (u32, u32) = (1920, 1080);

    fn seconds(s: &mut Scaler, q: Quality, touch: bool, ms: f32, secs: f32, size: (u32, u32)) -> Plan {
        let mut p = s.plan;
        for _ in 0..(secs * 1000.0 / ms) as usize {
            p = s.update(q, touch, ms, size);
        }
        p
    }

    #[test]
    fn a_gaming_pc_draws_everything() {
        let mut s = Scaler::default();
        assert_eq!(seconds(&mut s, Quality::Auto, false, 16.7, 60.0, (3840, 2160)), LADDER[0]);
    }

    /// A chip that needs 40 ms for a full frame settles on a rung it can keep, and does not
    /// spend its time going up and down.
    #[test]
    fn a_slow_chip_settles() {
        let mut s = Scaler::default();
        // Its time follows the pixels (16.7 at best: the screen's own rate).
        let cost = |p: Plan| (40.0 * p.scale * p.scale * if p.effects == Effects::All { 1.0 } else { 0.8 }).max(16.7);
        let (mut changes, mut last, mut slow) = (0, s.plan, 0.0);
        let mut t = 0.0;
        while t < 300.0 {
            let ms = cost(s.plan);
            let p = s.update(Quality::Auto, false, ms, HD);
            t += ms / 1000.0;
            if p != last {
                changes += 1;
                last = p;
            }
            if t > 30.0 && ms > SLOW {
                slow += ms / 1000.0;
            }
        }
        assert!(cost(s.plan) <= SLOW, "{:?}", s.plan);
        assert!(changes <= 16, "{changes} changes in five minutes");
        assert!(slow < 15.0, "{slow} s of slow frames after it settled");
    }

    #[test]
    fn a_phone_draws_about_a_megapixel() {
        let mut s = Scaler::default();
        let phone = (2532, 1170);
        let p = s.update(Quality::Auto, true, 16.0, phone);
        assert!((0.55..0.6).contains(&p.scale), "{p:?}");
        assert_eq!(p.effects, Effects::Most);
        let low = seconds(&mut s, Quality::Auto, true, 30.0, 5.0, phone);
        assert!(low.scale < p.scale * 0.9);
        let back = seconds(&mut s, Quality::Auto, true, 16.0, 300.0, phone);
        assert_eq!(back.scale, p.scale, "and climbs back once it can");
    }

    #[test]
    fn a_choice_stays_as_chosen_and_a_hidden_tab_changes_nothing() {
        let mut s = Scaler::default();
        assert_eq!(seconds(&mut s, Quality::High, false, 50.0, 10.0, HD), LADDER[0]);
        for _ in 0..20 {
            s.update(Quality::Auto, false, 5000.0, HD);
        }
        assert_eq!(s.plan, LADDER[0]);
        s = Scaler { integrated: true, ..Default::default() };
        assert_eq!(s.update(Quality::Auto, false, 16.7, HD), LADDER[INTEGRATED_RUNG]);
        let mut v = pav_view::ViewSettings { gi: 0.5, bloom: 0.5, ..Default::default() };
        Effects::All.trim(&mut v);
        assert_eq!((v.gi, v.material_detail), (0.5, MaterialDetail::Full));
        Effects::Most.trim(&mut v);
        assert_eq!((v.gi, v.bloom, v.material_detail), (0.0, 0.5, MaterialDetail::FirstLayer));
        Effects::Few.trim(&mut v);
        assert_eq!(v.bloom, 0.0);
    }
}
