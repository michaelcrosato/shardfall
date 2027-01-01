//! What the copies of a shared world and a ghost race send each other (docs/AI_HUB.md): bytes in
//! base64 inside the hub's JSON. One packet holds 1,100 bytes of JSON; most of what is sent is
//! said again until it has been heard, so a lost packet holds nothing up.

use glam::{Vec2, Vec3};
use pav_core::InputFrame;
use pav_core::input::Raw;

/// Bytes that fit a packet: in base64, with the JSON around them, under 1,100.
pub const PACKET: usize = 780;

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.0.extend(v);
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// As text for the hub's JSON.
    pub fn text(&self) -> String {
        const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::with_capacity(self.0.len().div_ceil(3) * 4);
        for c in self.0.chunks(3) {
            let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..=c.len() {
                out.push(ABC[(v >> (18 - 6 * k)) as usize & 63] as char);
            }
        }
        out
    }
}

/// Reads what a `Writer` wrote; past the end, or from a broken message, zeros (`ok` says so).
pub struct Reader {
    data: Vec<u8>,
    at: usize,
    pub ok: bool,
}

impl Reader {
    pub fn new(text: &str) -> Reader {
        let mut data = Vec::with_capacity(text.len() * 3 / 4);
        let mut ok = true;
        for c in text.as_bytes().chunks(4) {
            let mut v = 0u32;
            for (k, b) in c.iter().enumerate() {
                let d = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'-' => 62,
                    b'_' => 63,
                    _ => {
                        ok = false;
                        0
                    }
                };
                v |= (d as u32) << (18 - 6 * k);
            }
            ok &= c.len() != 1;
            data.extend(&v.to_be_bytes()[1..c.len().max(1)]);
        }
        Reader { data, at: 0, ok }
    }
    /// Whether there is anything left.
    pub fn more(&self) -> bool {
        self.at < self.data.len()
    }
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0; N];
        match self.data.get(self.at..self.at + N) {
            Some(b) => out.copy_from_slice(b),
            None => self.ok = false,
        }
        self.at += N;
        out
    }
    /// All that is left.
    pub fn rest(&mut self) -> Vec<u8> {
        let rest = self.data.get(self.at..).unwrap_or(&[]).to_vec();
        self.at = self.data.len();
        rest
    }
    pub fn u8(&mut self) -> u8 {
        self.take::<1>()[0]
    }
    pub fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take())
    }
    pub fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take())
    }
    pub fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take())
    }
}

/// Aim travels in steps of 2 cm (the world is within 600 m of its middle).
const AIM: f32 = 50.0;

/// The view's turn travels in steps of 1/4096 radian.
const TURN: f32 = 4096.0;

/// An input with what every copy will apply: the stick in 1/127ths, the aim on the ground in
/// steps of 2 cm. A copy's own input goes through it too, so all run the same numbers. The aim
/// matters only while something is pressed or held. What a game of the hook reads of the devices
/// themselves (`InputFrame::raw`) goes along; Shardfall leaves it empty.
pub fn quantized(i: &InputFrame) -> InputFrame {
    let q = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() / 127.0;
    let aim = i.aim.filter(|_| i.held | i.pressed != 0).map(|a| {
        let q = |v: f32| (v * AIM).round().clamp(i16::MIN as f32, i16::MAX as f32) / AIM;
        Vec3::new(q(a.x), 0.0, q(a.z))
    });
    InputFrame {
        move_dir: Vec2::new(q(i.move_dir.x), q(i.move_dir.y)),
        vertical: 0.0,
        aim,
        held: i.held & 0xffff,
        pressed: i.pressed & 0xffff,
        cmd: i.cmd,
        raw: Raw {
            left: Vec2::new(q(i.raw.left.x), q(i.raw.left.y)),
            right: Vec2::new(q(i.raw.right.x), q(i.raw.right.y)),
            triggers: Vec2::new(q(i.raw.triggers.x), q(i.raw.triggers.y)),
            pointer: Vec2::new(q(i.raw.pointer.x), q(i.raw.pointer.y)),
            look: (i.raw.look * TURN).round().clamp(Vec2::splat(-32_000.0), Vec2::splat(32_000.0)) / TURN,
            ..i.raw
        },
    }
}

/// What an input becomes when nothing new comes: still held, nothing pressed.
pub use pav_core::games::players::{carried, joined};

const MOVE: u8 = 1;
const HELD: u8 = 2;
const PRESSED: u8 = 4;
const AIMED: u8 = 8;
const AIMLESS: u8 = 16;
const CMD: u8 = 32;
const RAW: u8 = 64;

/// Writes (quantized) `i` as what differs from `before` carried on.
pub fn put_input(w: &mut Writer, i: &InputFrame, before: &InputFrame) {
    let c = carried(before);
    let mut flags = 0;
    flags |= if i.move_dir != c.move_dir { MOVE } else { 0 };
    flags |= if i.held != c.held { HELD } else { 0 };
    flags |= if i.pressed != 0 { PRESSED } else { 0 };
    flags |= match (i.aim, c.aim) {
        (a, b) if a == b => 0,
        (Some(_), _) => AIMED,
        (None, _) => AIMLESS,
    };
    let cmd = i.cmd.and_then(|c| serde_json::to_vec(&c).ok()).filter(|c| c.len() < 256);
    flags |= if cmd.is_some() { CMD } else { 0 };
    flags |= if i.raw != c.raw { RAW } else { 0 };
    w.u8(flags);
    if flags & MOVE != 0 {
        for v in [i.move_dir.x, i.move_dir.y] {
            w.u8((v * 127.0).round() as i8 as u8);
        }
    }
    if flags & HELD != 0 {
        w.u16(i.held as u16);
    }
    if flags & PRESSED != 0 {
        w.u16(i.pressed as u16);
    }
    if let (true, Some(a)) = (flags & AIMED != 0, i.aim) {
        for v in [a.x, a.z] {
            w.u16((v * AIM).round() as i16 as u16);
        }
    }
    if let Some(cmd) = cmd {
        w.u8(cmd.len() as u8);
        w.0.extend(cmd);
    }
    if flags & RAW != 0 {
        put_raw(w, &i.raw, &c.raw);
    }
}

/// The devices: which of their parts are new (sticks, triggers, pointer, turn, menu), and those.
fn put_raw(w: &mut Writer, r: &Raw, c: &Raw) {
    let sticks = [(r.left, c.left), (r.right, c.right), (r.triggers, c.triggers), (r.pointer, c.pointer)];
    let new = sticks.iter().enumerate().fold(0u8, |m, (k, (a, b))| m | ((a != b) as u8) << k);
    let menu = r.menu || r.choice != 0 || r.turn != 0;
    let button = r.taken != 0 || r.over != c.over;
    w.u8(new | ((r.look != Vec2::ZERO) as u8) << 4 | (menu as u8) << 5 | (button as u8) << 6);
    for (v, _) in sticks.iter().filter(|(a, b)| a != b) {
        w.u8((v.x * 127.0).round() as i8 as u8);
        w.u8((v.y * 127.0).round() as i8 as u8);
    }
    if r.look != Vec2::ZERO {
        w.u16((r.look.x * TURN).round() as i16 as u16);
        w.u16((r.look.y * TURN).round() as i16 as u16);
    }
    if menu {
        w.u8(r.menu as u8);
        w.u8(r.choice);
        w.u8(r.turn as u8);
    }
    if button {
        w.u16(r.taken);
        w.u16(r.over);
    }
}

fn get_raw(r: &mut Reader, mut raw: Raw) -> Raw {
    let new = r.u8();
    for (k, v) in [&mut raw.left, &mut raw.right, &mut raw.triggers, &mut raw.pointer].into_iter().enumerate() {
        if new >> k & 1 == 1 {
            let mut n = || r.u8() as i8 as f32 / 127.0;
            *v = Vec2::new(n(), n());
        }
    }
    if new & 16 != 0 {
        let mut n = || r.u16() as i16 as f32 / TURN;
        raw.look = Vec2::new(n(), n());
    }
    if new & 32 != 0 {
        (raw.menu, raw.choice, raw.turn) = (r.u8() != 0, r.u8(), r.u8() as i8);
    }
    if new & 64 != 0 {
        (raw.taken, raw.over) = (r.u16(), r.u16());
    }
    raw
}

/// Reads an input written after `before`.
pub fn get_input(r: &mut Reader, before: &InputFrame) -> InputFrame {
    let mut i = carried(before);
    let flags = r.u8();
    if flags & MOVE != 0 {
        let mut v = || r.u8() as i8 as f32 / 127.0;
        i.move_dir = Vec2::new(v(), v());
    }
    if flags & HELD != 0 {
        i.held = r.u16() as u32;
    }
    if flags & PRESSED != 0 {
        i.pressed = r.u16() as u32;
    }
    if flags & AIMED != 0 {
        let mut v = || r.u16() as i16 as f32 / AIM;
        i.aim = Some(Vec3::new(v(), 0.0, v()));
    } else if flags & AIMLESS != 0 {
        i.aim = None;
    }
    if flags & CMD != 0 {
        let n = r.u8() as usize;
        let bytes: Vec<u8> = (0..n).map(|_| r.u8()).collect();
        i.cmd = serde_json::from_slice(&bytes).ok();
    }
    if flags & RAW != 0 {
        i.raw = get_raw(r, i.raw);
    }
    i
}

/// Messages a second of a shared world's copies (the hub asks for thirty and takes sixty) and
/// of a ghost race's (it takes thirty).
pub const SHARED: f64 = 32.0;
pub const GHOST: f64 = 30.0;

/// How often something goes out, whatever the frame rate.
#[derive(Clone, Debug, Default)]
pub struct Pace(f64);

impl Pace {
    /// How many messages are due after `dt` seconds more, at `rate` a second.
    pub fn due(&mut self, dt: f64, rate: f64) -> usize {
        self.0 += dt * rate;
        let n = self.0.floor();
        self.0 -= n;
        // (A long frame sends what it can at once, never a flood.)
        (n as usize).min(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pav_core::arpg::GameCmd;

    #[test]
    fn bytes_come_back_from_text() {
        for n in 0..40u8 {
            let mut w = Writer::default();
            (0..n).for_each(|k| w.u8(k.wrapping_mul(37) ^ 0xa5));
            let mut r = Reader::new(&w.text());
            assert!((0..n).all(|k| r.u8() == k.wrapping_mul(37) ^ 0xa5) && r.ok, "{n} bytes");
            r.u8();
            assert!(!r.ok, "past the end");
        }
        assert!(!Reader::new("a b!").ok);
    }

    #[test]
    fn inputs_travel_as_what_changed() {
        let walk = quantized(&InputFrame { move_dir: Vec2::new(0.707, -0.707), ..Default::default() });
        let swing = quantized(&InputFrame {
            move_dir: Vec2::new(0.707, -0.707),
            held: 64,
            pressed: 64,
            aim: Some(Vec3::new(12.345, 0.7, -7.891)),
            cmd: Some(GameCmd::Pickup(7)),
            ..Default::default()
        });
        let run = [InputFrame::default(), walk, walk, swing, carried(&swing), walk, InputFrame::default()];
        let mut w = Writer::default();
        let mut sizes = Vec::new();
        for (k, i) in run.iter().enumerate() {
            let at = w.len();
            put_input(&mut w, i, if k == 0 { &run[0] } else { &run[k - 1] });
            sizes.push(w.len() - at);
        }
        let mut r = Reader::new(&w.text());
        let mut last = InputFrame::default();
        for i in &run {
            last = get_input(&mut r, &last);
            assert_eq!(last, *i);
        }
        assert!(r.ok);
        assert_eq!((sizes[2], sizes[4]), (1, 1), "nothing new is one byte: {sizes:?}");
        // What a copy applies is what it sent.
        assert_eq!(quantized(&swing), swing);
        assert!(walk.aim.is_none(), "an idle aim stays at home");
    }

    #[test]
    fn the_devices_go_along_for_a_game_that_reads_them() {
        let raw = |k: f32| Raw { left: Vec2::new(0.3, -0.9) * k, look: Vec2::new(0.02, -0.013) * k, ..Default::default() };
        let turn = quantized(&InputFrame { raw: raw(1.0), ..Default::default() });
        let choose = quantized(&InputFrame {
            raw: Raw { menu: true, choice: 2, turn: -1, taken: 107, over: 9, ..raw(0.5) },
            ..Default::default()
        });
        let run = [turn, turn, carried(&turn), choose, carried(&choose), InputFrame::default()];
        let (mut w, mut before) = (Writer::default(), InputFrame::default());
        for i in &run {
            put_input(&mut w, i, &before);
            before = *i;
        }
        let (mut r, mut last) = (Reader::new(&w.text()), InputFrame::default());
        for i in &run {
            last = get_input(&mut r, &last);
            assert_eq!(last, *i);
        }
        assert!(r.ok);
        assert_eq!(quantized(&choose), choose);
        assert_eq!(carried(&turn).raw.look, Vec2::ZERO, "a turn is one tick's");
    }
}
