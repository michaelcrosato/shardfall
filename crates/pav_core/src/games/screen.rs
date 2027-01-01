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

use std::borrow::Cow;

use glam::Vec3;
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// The HUD, drawn in this order (`hud()`'s lines and `prompts()` are drawn as well).
    pub items: Vec<Item>,
    /// A menu over the game. The pad, the keys, the mouse and a finger move through it as in
    /// the engine's own; what the player takes comes as `InputFrame::raw.choice` (1 the first).
    pub menu: Option<Menu>,
    /// The camera, instead of the one that follows the player.
    pub camera: Option<Camera>,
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

/// Where from: a corner, a side's middle or the centre. Offsets go right and down.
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

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Place {
    Screen(Anchor, f32, f32),
    /// Over a point of the world; not drawn while that is out of view.
    World(Vec3),
    /// The same, but kept at the screen's edge while it is out of view.
    Edge(Vec3),
}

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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub place: Place,
    pub draw: Draw,
    /// `#rrggbb` or `#rrggbbaa`.
    pub color: Cow<'static, str>,
}

impl Item {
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

impl Camera {
    pub fn new(eye: Vec3, at: Vec3) -> Self {
        Self { eye, at, roll: 0.0, fov: 60.0, cut: 0 }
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
    /// What it says, as text: its words and bars, and its menu's rows by number.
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
        if let Some(m) = &self.menu {
            out.push(format!("menu: {}", m.title));
            out.extend(m.items.iter().enumerate().map(|(n, c)| {
                let value = c.value.as_ref().map(|v| format!(": {v}")).unwrap_or_default();
                format!("{}. {}{value}{}", n + 1, c.label, if c.off { " (off)" } else { "" })
            }));
        }
        out
    }

    pub fn add(&mut self, place: Place, draw: Draw) -> &mut Item {
        self.items.push(Item { place, draw, color: "#ffffff".into() });
        self.items.last_mut().unwrap()
    }

    /// Text at an offset from an anchor; it grows away from that corner or side.
    pub fn text(&mut self, from: Anchor, x: f32, y: f32, size: f32, text: impl Into<String>) -> &mut Item {
        self.add(Place::Screen(from, x, y), Draw::Text { text: text.into(), size, title: false })
    }

    pub fn bar(&mut self, from: Anchor, x: f32, y: f32, w: f32, h: f32, value: f32) -> &mut Item {
        self.add(Place::Screen(from, x, y), Draw::Bar { w, h, value })
    }

    /// Text over a point of the world: a name, a number that floats up.
    pub fn label(&mut self, at: Vec3, size: f32, text: impl Into<String>) -> &mut Item {
        self.add(Place::World(at), Draw::Text { text: text.into(), size, title: false })
    }

    /// Where to go: a ring on the place, or an arrow toward it while it is out of view.
    pub fn arrow(&mut self, to: Vec3) -> &mut Item {
        self.add(Place::Edge(to), Draw::Arrow { size: 16.0 }).color("#ffd25a")
    }

    pub fn menu<C: Into<Choice>>(
        &mut self,
        title: impl Into<String>,
        about: impl Into<String>,
        items: impl IntoIterator<Item = C>,
    ) {
        self.menu = Some(Menu { title: title.into(), about: about.into(), items: items.into_iter().map(Into::into).collect() });
    }
}
