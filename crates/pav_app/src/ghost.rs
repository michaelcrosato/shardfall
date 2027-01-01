//! The other players of a ghost race (docs/AI_HUB.md): each copy says thirty times a second where
//! its hero is and how it stands, and shows the others' a moment late, so that late and lost
//! packets don't show: between two reports it is on the way from one to the next, and past the
//! last one it keeps going for a blink.

use std::collections::VecDeque;
use std::sync::Arc;

use glam::Vec3;
use pav_core::arpg::ahead::Pose;
use pav_core::puppet::{PuppetDef, PuppetState};
use serde_json::{Value, json};

/// How long a ghost keeps going past its last report (ms).
const COAST: f64 = 160.0;

/// Another player's hero, as last heard.
#[derive(Default)]
pub struct Ghost {
    pub name: String,
    pub color: egui::Color32,
    /// How it looks (said once).
    pub def: Option<Arc<PuppetDef>>,
    /// Reports: when they were sent (ms, on this copy's clock), the place they were in
    /// (`Place::code`) and how the hero stood.
    heard: VecDeque<(f64, u32, Pose)>,
    /// How late the last reports came (arrival, lateness), and how far behind now it is shown.
    late: VecDeque<(f64, f64)>,
    behind: f64,
    /// Where it is shown this frame.
    pub shown: Option<(u32, Pose)>,
}

/// Numbers to three decimals, zeros left out: a report fits a packet.
fn short(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter().map(|(k, v)| (k, short(v))).filter(|(_, v)| v.as_f64() != Some(0.0) && !v.is_null()).collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(short).collect()),
        Value::Number(n) => match n.as_f64() {
            Some(f) if !n.is_u64() && !n.is_i64() => {
                let r = (f * 1000.0).round();
                if r % 1000.0 == 0.0 { json!((r / 1000.0) as i64) } else { json!(r / 1000.0) }
            }
            _ => Value::Number(n),
        },
        v => v,
    }
}

/// A report of a hero standing so in `place`.
pub fn report(place: u32, p: &Pose) -> Value {
    let at = p.pos.to_array().map(|v| json!((v as f64 * 100.0).round() / 100.0));
    json!({ "g": place, "p": at, "o": (p.feet_offset as f64 * 1000.0).round() / 1000.0, "s": short(serde_json::to_value(p.state).unwrap_or_default()) })
}

impl Ghost {
    pub fn new(name: String, color: egui::Color32) -> Self {
        Self { name, color, ..Default::default() }
    }

    /// A report that arrived `now`, sent at `sent` (ms).
    pub fn hear(&mut self, now: f64, sent: f64, data: &Value) {
        let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let (Some(place), Some(p)) = (data["g"].as_u64(), data["p"].as_array()) else { return };
        let Ok(state) = serde_json::from_value::<PuppetState>(data["s"].clone()) else { return };
        if p.len() != 3 {
            return;
        }
        let pose = Pose {
            pos: Vec3::new(num(&p[0]), num(&p[1]), num(&p[2])),
            feet_offset: num(&data["o"]),
            state,
            rig: None,
            ride: None,
        };
        // (They may arrive out of order: each goes to its place.)
        let k = self.heard.partition_point(|h| h.0 <= sent);
        self.heard.insert(k, (sent, place as u32, pose));
        self.late.push_back((now, (now - sent).max(0.0)));
        while self.late.front().is_some_and(|l| l.0 < now - 3_000.0) {
            self.late.pop_front();
        }
    }

    /// Moves on to `now` (ms); `dt` in seconds.
    pub fn step(&mut self, now: f64, dt: f64) {
        // As far behind as the latest of late reports was, and one more in case the next is
        // lost; there bit by bit, so its pace barely changes.
        let want = self.late.iter().map(|l| l.1).fold(0.0, f64::max) + 40.0;
        if self.shown.is_none() {
            self.behind = want;
        } else {
            self.behind += (want - self.behind).clamp(-60.0 * dt, 250.0 * dt);
        }
        let at = now - self.behind;
        while self.heard.len() > 2 && self.heard[1].0 <= at {
            self.heard.pop_front();
        }
        let Some(a) = self.heard.front() else { return };
        self.shown = Some(match self.heard.get(1) {
            // On the way from one report to the next.
            Some(b) if b.1 == a.1 => (a.1, a.2.toward(&b.2, ((at - a.0) / (b.0 - a.0).max(1.0)).clamp(0.0, 1.0) as f32)),
            Some(b) if at >= b.0 => (b.1, b.2.clone()),
            _ => {
                // Nothing newer: on as it was going, for a blink.
                let on = (at - a.0).clamp(0.0, COAST) as f32 / 1000.0;
                let mut p = a.2.clone();
                p.pos += Vec3::new(p.state.facing.sin(), 0.0, p.state.facing.cos()) * p.state.speed * on;
                (a.1, p)
            }
        });
        // (The last two reports behind keep the way between them.)
        if self.heard.len() == 2 && self.heard[1].0 <= at {
            self.heard.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pav_core::rng::Rng;

    #[test]
    fn a_report_fits_a_packet_and_comes_back() {
        let mut sim = pav_core::arpg::round::round_sim(3, "ysolde");
        let id = sim.state.player.unwrap();
        for k in 0..90 {
            let input = pav_core::InputFrame {
                move_dir: glam::Vec2::new(1.0, 0.3),
                pressed: if k == 80 { pav_core::input::buttons::PRIMARY } else { 0 },
                ..Default::default()
            };
            sim.step(&input);
        }
        let pose = sim.ahead(id).unwrap().pose();
        let text = report(101, &pose).to_string();
        assert!(text.len() < 900, "{} bytes: {text}", text.len());
        let mut g = Ghost::default();
        g.hear(100.0, 0.0, &serde_json::from_str(&text).unwrap());
        g.step(200.0, 0.016);
        let (place, shown) = g.shown.unwrap();
        assert_eq!(place, 101);
        assert!((shown.state.phase - pose.state.phase).abs() < 0.001 && shown.state.act_kind == pose.state.act_kind);
    }

    #[test]
    fn a_ghost_moves_on_every_frame_over_a_poor_network() {
        // A hero running a circle, thirty reports a second, 100 to 200 ms late, one in twenty
        // lost; shown at 60 frames a second.
        let mut rng = Rng::new(5);
        let place = |t: f64| Vec3::new((t * 1.2).cos() as f32 * 5.0, 0.0, (t * 1.2).sin() as f32 * 5.0);
        let (mut wire, mut g) = (Vec::new(), Ghost::default());
        let (mut next, mut last, mut still, mut frames, mut jumps) = (0.0, None::<Vec3>, 0, 0, 0);
        let mut worst = 0.0f32;
        for f in 0..60 * 20 {
            let t = f as f64 / 60.0;
            while next <= t {
                if rng.f32() > 0.05 {
                    let facing = {
                        let d = place(next + 0.01) - place(next);
                        d.x.atan2(d.z)
                    };
                    let state = PuppetState { speed: 6.0, facing, ..Default::default() };
                    let p = Pose { pos: place(next), feet_offset: 0.9, state, rig: None, ride: None };
                    wire.push((next + 0.1 + rng.f32() as f64 * 0.1, next, report(101, &p)));
                }
                next += 1.0 / 30.0;
            }
            wire.retain(|(at, sent, r)| {
                if *at <= t {
                    g.hear(t * 1000.0, sent * 1000.0, r);
                }
                *at > t
            });
            g.step(t * 1000.0, 1.0 / 60.0);
            let Some((_, p)) = &g.shown else { continue };
            if let Some(l) = last.filter(|_| t > 2.0) {
                let v = p.pos.distance(l) * 60.0;
                frames += 1;
                still += (v < 0.6) as u32;
                jumps += (v > 18.0) as u32;
                // How far off its owner's path, that much earlier.
                worst = worst.max((p.pos.length() - 5.0).abs());
            }
            last = Some(p.pos);
        }
        println!("still {still} of {frames}, {jumps} jumps, behind {:.0} ms, {worst:.2} m off the path", g.behind);
        assert!(still * 50 < frames && jumps == 0, "still {still} of {frames}, {jumps} jumps");
        assert!(g.behind < 300.0 && worst < 0.5);
    }
}
