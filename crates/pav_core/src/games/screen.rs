//! What a game shows on the screen and what it takes over, as data ([`super::Game::screen`]):
//! its HUD, its menus, the camera, the mouse. A game says it anew every tick; the window, the
//! captures and the `ui` tool draw the same from it, and agents read it as text (`play`, `ui`).
//!
//! Sizes and places are in points of a screen 720 high (and at least 480 wide): a phone, a
//! window and a television show the same share of the picture.
//!
//! ```ignore
//! fn screen(&self, sim: &Sim) -> Screen {
//!     let mut s = Screen::default();
//!     s.text(Anchor::TopLeft, 18.0, 14.0, 22.0, format!("Score {}", self.score)).title();
//!     s.bar(Anchor::BottomCenter, 0.0, -30.0, 260.0, 12.0, self.life).color("#d8453c");
//!     s.arrow(self.goal);
//!     if self.paused {
//!         s.menu("Paused", "", ["Go on", "Start again"]);
//!     }
//!     s
//! }
//! // In `pre`: `match input.raw.choice { 1 => self.paused = false, 2 => self.restart(sim), _ => {} }`
//! ```
//!
//! What can be clicked is a button, on the screen or over a thing of the world, or a spot on the
//! ground. The mouse, a finger, the pad, a key and the `bot` all take it alike: its number comes
//! as `input.raw.taken`, and as `raw.over` while it is pointed at.
//!
//! ```ignore
//! s.button(1, Anchor::BottomCenter, 0.0, -24.0, 210.0, 50.0, "Send the wave").about("+12 gold").key("jump");
//! for (i, at) in self.places.iter().enumerate() {
//!     s.spot(100 + i as u16, *at, 1.2);
//! }
//! if let Some(i) = self.chosen {
//!     s.button_at(2, self.places[i], 0.0, -90.0, 150.0, 60.0, "Bow 50g").shut(self.gold < 50).first();
//!     s.ring(self.places[i], self.reach).color("#ffffff66");
//! }
//! // In `pre`: `match input.raw.taken { 1 => self.send(), 2 => self.build(sim), n @ 100.. => self.chosen = Some(n as usize - 100), _ => {} }`
//! ```

use std::borrow::Cow;

use glam::Vec3;
use serde::Serialize;

/// What a game shows over its world, said anew each tick (`Game::screen`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// The HUD, drawn in this order (`hud()`'s lines and `prompts()` are drawn as well).
    pub items: Vec<Item>,
    /// What can be taken, drawn over the items (`button`, `button_at`, `spot`).
    pub buttons: Vec<Button>,
    /// Split screen: friends at one machine (`Game::SEATS`) each have a picture of their own, with the camera, the HUD
    /// and the mouse-look this says for them (`sim.me()`), instead of one that takes everybody in. Two side by side,
    /// three and four in quarters; on your own, and over the internet, nothing changes.
    pub split: bool,
    /// Nobody walks: the player points. The pad's stick and D-pad go from one button to the next and
    /// Cross takes it, a tap is a click there, and a touch screen has no stick. So it is by itself in a
    /// level with `player = false`.
    pub points: bool,
    /// A menu over the game. The pad, the keys, the mouse and a finger move through it as in
    /// the engine's own; what the player takes comes as `InputFrame::raw.choice` (1 the first).
    pub menu: Option<Menu>,
    /// The camera, instead of the one that follows the player. From inside a character's head (`Camera::look`)
    /// that one isn't seen, only its shadow.
    pub camera: Option<Camera>,
    /// Models in view that go with the camera: what is in hand in first person (`hold`).
    pub held: Vec<Held>,
    /// The mouse turns the view (`InputFrame::raw.look`) and is held and hidden, instead of
    /// pointing; on a touch screen a finger dragged on the right half does. A menu lets it go.
    pub mouse_look: bool,
    /// The buttons a touch screen has beside its stick: `jump`, `bomb`, `crouch` or `interact`,
    /// each with a word of your own on it ("Fire"), the big one first. None said: those your
    /// `prompts` name, in the engine's words.
    pub touch: Vec<(Cow<'static, str>, String)>,
    /// The game has its own pause: Esc and Options come as `InputFrame::raw.menu` instead of
    /// opening the engine's menu. (Give the player a way out of the game in yours.)
    pub own_menu: bool,
}

/// A word that rises from a point of the world and fades (`Sim::pop`).
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct Pop {
    pub at: Vec3,
    pub text: String,
    pub color: String,
    pub tick: u64,
}

impl Pop {
    /// Seconds one is seen.
    pub const LASTS: f32 = 0.9;

    /// Puts it on the screen as it is `age` seconds after it came.
    pub(crate) fn show(&self, s: &mut Screen, age: f32) {
        let gone = (age / Self::LASTS).clamp(0.0, 1.0);
        let seen = ((1.0 - gone * gone * gone) * 255.0) as u8;
        // (Up quickly at first, and a little larger as it comes.)
        let up = 1.1 * (1.0 - (1.0 - gone).powi(2));
        let size = 20.0 * (1.0 + 0.35 * (1.0 - age / 0.12).max(0.0));
        let color = format!("{}{seen:02x}", self.color.get(..7).unwrap_or("#ffffff"));
        s.label(self.at + Vec3::Y * up, size, self.text.as_str()).color(color);
    }
}

/// Where from: a corner, a side's middle or the centre. Offsets go right and down. Text, bars and boxes
/// grow away from it (at `TopRight` their top right corner is there); circles, arcs, lines and polygons are
/// drawn round the point, and a button's point is its middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    /// As shares of the screen (0..1 right, 0..1 down).
    pub fn share(self) -> (f32, f32) {
        let i = self as usize;
        ((i % 3) as f32 * 0.5, (i / 3) as f32 * 0.5)
    }
}

/// Where something is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Place {
    Screen(Anchor, f32, f32),
    /// Over a point of the world; not drawn while that is out of view.
    World(Vec3),
    /// The same, but kept at the screen's edge while it is out of view.
    Edge(Vec3),
}

/// What is drawn there. Sizes are points of a screen 720 high.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Draw {
    /// `title`: in the display face.
    Text {
        text: String,
        size: f32,
        title: bool,
    },
    /// Filled to `value` (0..1), dark behind.
    Bar {
        w: f32,
        h: f32,
        value: f32,
    },
    Box {
        w: f32,
        h: f32,
        round: f32,
    },
    Circle {
        r: f32,
    },
    /// A line round part of a circle: from and to in turns (0 up, 0.25 right).
    Arc {
        r: f32,
        from: f32,
        to: f32,
        width: f32,
    },
    /// To this offset from its place.
    Line {
        x: f32,
        y: f32,
        width: f32,
    },
    /// Corners, as offsets from its place (convex).
    Poly(Vec<(f32, f32)>),
    /// The button or key of an action on the player's device ("jump", "interact"...:
    /// `pav_ui::controls`).
    Button {
        action: Cow<'static, str>,
        size: f32,
    },
    /// A pointer: a ring on the thing, an arrow toward it from the screen's edge.
    Arrow {
        size: f32,
    },
    /// A circle on the ground round a point of the world: how far something reaches (metres).
    Ring {
        reach: f32,
        width: f32,
    },
}

/// Something the player can take. Its `id` (not 0) comes as `raw.taken`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Button {
    pub id: u16,
    pub place: Place,
    /// Its middle from there (points, right and down).
    pub off: (f32, f32),
    pub w: f32,
    pub h: f32,
    /// A round spot on the ground this far across its middle (metres), instead of a box.
    pub ground: Option<f32>,
    pub label: String,
    /// A smaller line under it ("" for none).
    pub about: String,
    /// Of its edge.
    pub color: Cow<'static, str>,
    /// What takes it as well (`Button::key`), "" for none.
    pub key: Cow<'static, str>,
    /// Shown, but can't be taken now.
    pub shut: bool,
    /// The pad goes to it when it appears (it begins at the one nearest the middle).
    pub first: bool,
}

impl Button {
    /// A smaller line under its label.
    pub fn about(&mut self, line: impl Into<String>) -> &mut Self {
        self.about = line.into();
        self
    }
    /// `#rrggbb` or `#rrggbbaa`.
    pub fn color(&mut self, hex: impl Into<Cow<'static, str>>) -> &mut Self {
        self.color = hex.into();
        self
    }
    /// What takes it too, drawn on it as the player's device has it: an action ("jump" is Space and Cross, "bomb"
    /// F and Square, "crouch" C and Circle, "crawl" Z and Triangle, "interact" E and the D-pad's right), or a key
    /// of the keyboard ("1", "q"; the pad goes to the button by its stick).
    pub fn key(&mut self, action: impl Into<Cow<'static, str>>) -> &mut Self {
        self.key = action.into();
        self
    }
    /// Shown, but not to be taken while `shut` (too dear, not yet).
    pub fn shut(&mut self, shut: bool) -> &mut Self {
        self.shut = shut;
        self
    }
    /// The pad goes to it when it appears.
    pub fn first(&mut self) -> &mut Self {
        self.first = true;
        self
    }
}

/// Something drawn, and its colour.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub place: Place,
    pub draw: Draw,
    /// `#rrggbb` or `#rrggbbaa`.
    pub color: Cow<'static, str>,
}

impl Item {
    /// `#rrggbb` or `#rrggbbaa`.
    pub fn color(&mut self, hex: impl Into<Cow<'static, str>>) -> &mut Self {
        self.color = hex.into();
        self
    }
    /// Text in the display face.
    pub fn title(&mut self) -> &mut Self {
        if let Draw::Text { title, .. } = &mut self.draw {
            *title = true;
        }
        self
    }
}

/// A menu over the game, a row to a choice (`Screen::menu`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Menu {
    pub title: String,
    /// Under the title ("" for none).
    pub about: String,
    pub items: Vec<Choice>,
}

/// A row of a menu. With a `value` it is turned left and right too (`raw.turn` -1 or 1).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Choice {
    pub label: String,
    pub value: Option<String>,
    /// Shown, but can't be taken.
    pub off: bool,
}

impl<S: Into<String>> From<S> for Choice {
    fn from(label: S) -> Self {
        Self { label: label.into(), ..Default::default() }
    }
}

/// A camera of the game's own. Between ticks the picture moves from one to the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Camera {
    pub eye: Vec3,
    /// A point it looks at.
    pub at: Vec3,
    /// Leaning (degrees, clockwise).
    pub roll: f32,
    /// The height of the view (degrees); on a screen taller than wide, its width.
    pub fov: f32,
    /// Another number than a tick ago: cut to the new view instead of moving there.
    pub cut: u32,
}

/// A model in view that goes with the camera (`Screen::hold`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Held {
    pub asset: String,
    /// Metres right of the eye, up and ahead.
    pub at: Vec3,
    /// Degrees: to the right, up, and over clockwise. Unturned, its front (+z) points ahead.
    pub turn: Vec3,
}

impl Camera {
    /// From `eye` toward `at`, 60 degrees high.
    pub fn new(eye: Vec3, at: Vec3) -> Self {
        Self { eye, at, roll: 0.0, fov: 60.0, cut: 0 }
    }

    /// Through somebody's eyes, 75 degrees high: `yaw` (radians) from north (-z) to the right, `pitch` up. Keep
    /// both in your state and turn them in `pre` by the mouse or the right stick (`Screen::mouse_look`):
    /// `self.yaw += input.raw.look.x; self.pitch = (self.pitch + input.raw.look.y).clamp(-1.4, 1.4);`
    pub fn look(eye: Vec3, yaw: f32, pitch: f32) -> Self {
        let ahead = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
        Self { fov: 75.0, ..Self::new(eye, eye + ahead) }
    }

    /// The direction it looks in: a shot is `sim.raycast(c.eye, c.ahead(), 60.0, None)`.
    pub fn ahead(&self) -> Vec3 {
        (self.at - self.eye).normalize_or(Vec3::NEG_Z)
    }

    pub fn toward(&self, o: &Camera, t: f32) -> Camera {
        if self.cut != o.cut {
            return *o;
        }
        let l = |a: f32, b: f32| a + (b - a) * t;
        Camera {
            eye: self.eye.lerp(o.eye, t),
            at: self.at.lerp(o.at, t),
            roll: l(self.roll, o.roll),
            fov: l(self.fov, o.fov),
            cut: o.cut,
        }
    }
}

impl Screen {
    /// Holds a model in view, as in first person: `at` metres right of the eye, up and ahead, `turn`ed so many
    /// degrees to the right, up, and over. Say it anew each tick; where it goes between two is drawn smoothly.
    /// `s.hold("GAME/mygame/bow", Vec3::new(0.25, -0.22, 0.6), Vec3::new(-4.0, 2.0 + 20.0 * self.kick, 0.0))`.
    /// A model with a `grip` is held by it, another by its origin. It goes into no wall and casts no shadow.
    pub fn hold(&mut self, asset: impl Into<String>, at: Vec3, turn: Vec3) {
        self.held.push(Held { asset: asset.into(), at, turn });
    }

    /// What it says, as text: its words and bars, its buttons and its menu's rows by number.
    pub fn read(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .items
            .iter()
            .filter_map(|i| match &i.draw {
                Draw::Text { text, .. } => Some(text.clone()),
                Draw::Bar { value, .. } => Some(format!("[bar {:.0}%]", value * 100.0)),
                _ => None,
            })
            .collect();
        let shut = |b: &Button| if b.shut { " (shut)" } else { "" };
        out.extend(self.buttons.iter().filter(|b| b.ground.is_none()).map(|b| {
            let about = if b.about.is_empty() { String::new() } else { format!(": {}", b.about) };
            format!("[{}] {}{about}{}", b.id, b.label, shut(b))
        }));
        let spots: Vec<_> = self.buttons.iter().filter(|b| b.ground.is_some()).map(|b| format!("{}{}", b.id, shut(b))).collect();
        if !spots.is_empty() {
            out.push(format!("spots: {}", spots.join(" ")));
        }
        if let Some(m) = &self.menu {
            out.push(format!("menu: {}", m.title));
            out.extend(m.items.iter().enumerate().map(|(n, c)| {
                let value = c.value.as_ref().map(|v| format!(": {v}")).unwrap_or_default();
                format!("{}. {}{value}{}", n + 1, c.label, if c.off { " (off)" } else { "" })
            }));
        }
        out
    }

    /// Draws anything anywhere.
    pub fn add(&mut self, place: Place, draw: Draw) -> &mut Item {
        self.items.push(Item { place, draw, color: "#ffffff".into() });
        self.items.last_mut().unwrap()
    }

    /// Text at an offset from an anchor; it grows away from that corner or side.
    pub fn text(&mut self, from: Anchor, x: f32, y: f32, size: f32, text: impl Into<String>) -> &mut Item {
        self.add(Place::Screen(from, x, y), Draw::Text { text: text.into(), size, title: false })
    }

    /// A bar filled to `value` (0..1).
    pub fn bar(&mut self, from: Anchor, x: f32, y: f32, w: f32, h: f32, value: f32) -> &mut Item {
        self.add(Place::Screen(from, x, y), Draw::Bar { w, h, value })
    }

    /// Text over a point of the world: a name, a number that floats up.
    pub fn label(&mut self, at: Vec3, size: f32, text: impl Into<String>) -> &mut Item {
        self.add(Place::World(at), Draw::Text { text: text.into(), size, title: false })
    }

    /// Something to take, with its middle at an offset from an anchor (a button at the screen's edge
    /// stays whole).
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, id: u16, from: Anchor, x: f32, y: f32, w: f32, h: f32, label: impl Into<String>) -> &mut Button {
        self.take(id, Place::Screen(from, 0.0, 0.0), (x, y), (w, h), label.into())
    }

    /// The same beside a point of the world (its middle this far right of and below that).
    #[allow(clippy::too_many_arguments)]
    pub fn button_at(&mut self, id: u16, at: Vec3, x: f32, y: f32, w: f32, h: f32, label: impl Into<String>) -> &mut Button {
        self.take(id, Place::World(at), (x, y), (w, h), label.into())
    }

    /// A place on the ground to take, this far (m) from its middle to its edge.
    pub fn spot(&mut self, id: u16, at: Vec3, reach: f32) -> &mut Button {
        let b = self.take(id, Place::World(at), (0.0, 0.0), (0.0, 0.0), String::new());
        b.ground = Some(reach);
        b
    }

    fn take(&mut self, id: u16, place: Place, off: (f32, f32), (w, h): (f32, f32), label: String) -> &mut Button {
        debug_assert!(id != 0, "a button's id is 1 or more: 0 is none");
        self.buttons.push(Button {
            id,
            place,
            off,
            w,
            h,
            ground: None,
            label,
            about: String::new(),
            color: "#c9a45a".into(),
            key: "".into(),
            shut: false,
            first: false,
        });
        self.buttons.last_mut().unwrap()
    }

    /// How far something reaches: a circle on the ground (metres).
    pub fn ring(&mut self, at: Vec3, reach: f32) -> &mut Item {
        self.add(Place::World(at), Draw::Ring { reach, width: 2.5 })
    }

    /// Where to go: a ring on the place, or an arrow toward it while it is out of view.
    pub fn arrow(&mut self, to: Vec3) -> &mut Item {
        self.add(Place::Edge(to), Draw::Arrow { size: 16.0 }).color("#ffd25a")
    }

    /// Opens a menu: its rows by number come back as `raw.choice`.
    pub fn menu<C: Into<Choice>>(
        &mut self,
        title: impl Into<String>,
        about: impl Into<String>,
        items: impl IntoIterator<Item = C>,
    ) {
        self.menu = Some(Menu { title: title.into(), about: about.into(), items: items.into_iter().map(Into::into).collect() });
    }
}
