//! Room framework on the app side: info card + control guide on entering a room, room camera
//! defaults, the teleport menu, and hot reload of room files.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use web_time::Instant;

use egui::RichText;
use pav_core::frame::RoomInfo;
use pav_core::params;
use pav_core::room::Device as RoomDevice;
use pav_view::ViewSettings;

use crate::input::Device;

/// One entry of the teleport menu.
#[derive(Clone, Debug)]
pub struct RoomEntry {
    pub key: String,
    pub name: String,
    pub wing: String,
    pub about: String,
    /// The station guide's "ask for it" phrases (field guide).
    pub ask: Vec<String>,
}

pub enum TeleportTarget {
    Room(String),
    Hub,
    Wilderness,
}

/// The light on the way from one place's to the next's, as the player walks there.
#[derive(Default)]
pub struct Dusk {
    /// The look being left, and the seconds since.
    leaving: Option<(ViewSettings, f32)>,
}

impl Dusk {
    /// Seconds for the light to change.
    const SECONDS: f32 = 0.9;

    /// The place's look is about to change from what is shown now.
    pub fn leave(&mut self, shown: ViewSettings) {
        self.leaving = Some((shown, 0.0));
    }

    /// The look on screen: `view`, or on the way to it from the place just left.
    pub fn shown(&self, view: &ViewSettings) -> ViewSettings {
        match &self.leaving {
            Some((from, t)) => {
                let t = (t / Self::SECONDS).clamp(0.0, 1.0);
                from.blend(view, t * t * (3.0 - 2.0 * t))
            }
            None => view.clone(),
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some((_, t)) = &mut self.leaving {
            *t += dt;
            if *t >= Self::SECONDS {
                self.leaving = None;
            }
        }
    }
}

#[derive(Default)]
pub struct RoomHud {
    pub current: Option<RoomInfo>,
    pub card_until: Option<Instant>,
    pub teleport_open: bool,
    pub entries: Vec<RoomEntry>,
    pub errors: Vec<String>,
}

impl RoomHud {
    /// Call every frame with the room from the latest simulation frame.
    pub fn update(&mut self, room: &Option<RoomInfo>) {
        let now_id = room.as_ref().map(|r| (r.id, r.key.clone()));
        let prev_id = self.current.as_ref().map(|r| (r.id, r.key.clone()));
        if now_id == prev_id {
            if let (Some(c), Some(r)) = (&mut self.current, room) {
                c.def = r.def.clone(); // hot reload keeps the card fresh
            }
            return;
        }
        if let Some(r) = room {
            self.card_until = Some(Instant::now() + Duration::from_secs(14));
            log::info!("entered room '{}'", r.key);
        }
        self.current = room.clone();
    }

    pub fn card_visible(&self) -> bool {
        self.current.is_some() && self.card_until.is_some_and(|t| Instant::now() < t)
    }

    pub fn hide_card(&mut self) {
        self.card_until = None;
    }

    pub fn show_card(&mut self) {
        self.card_until = Some(Instant::now() + Duration::from_secs(30));
    }

    /// Info card + control guide for the room (top-left). Returns true when "How it works"
    /// was clicked.
    pub fn card(&mut self, ctx: &egui::Context, last_device: Device) -> bool {
        let Some(room) = &self.current else { return false };
        let mut open_guide = false;
        let def = &room.def;
        let mut open = true;
        egui::Window::new(if def.name.is_empty() { room.key.clone() } else { def.name.clone() })
            .id(egui::Id::new("room_card"))
            .open(&mut open)
            .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
            .resizable(false)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                if !def.about.is_empty() {
                    ui.label(&def.about);
                }
                if !def.learn.is_empty()
                    && ui
                        .button(RichText::new("How it works (H) »").strong())
                        .on_hover_text("How it works, the pads, live settings, where games use it, how to ask for it, the code")
                        .clicked()
                {
                    open_guide = true;
                }
                if !def.try_list.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Try").strong());
                    for t in &def.try_list {
                        ui.label(format!("• {t}"));
                    }
                }
                let primary = match def.primary_device {
                    RoomDevice::KeyboardMouse => Device::KeyboardMouse,
                    RoomDevice::Gamepad => Device::Gamepad,
                };
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Controls").strong());
                    ui.label(
                        RichText::new(format!(
                            "designed for {}",
                            if primary == Device::Gamepad { "gamepad" } else { "keyboard + mouse" }
                        ))
                        .small()
                        .weak(),
                    );
                });
                if primary != last_device {
                    ui.label(RichText::new("(you're using the other device: best-effort mapping)").small().weak());
                }
                egui::Grid::new("room_guide").spacing([12.0, 6.0]).show(ui, |ui| {
                    // The room's own words are written for keys; a controller or a touch screen
                    // sees the pavilion's controls in its own glyphs.
                    if def.controls.is_empty() || last_device != Device::KeyboardMouse {
                        for (glyphs, what) in crate::input::room_rows(last_device) {
                            crate::menu::glyph_cell(ui, &glyphs, 20.0, pav_ui::controls::current().1);
                            ui.label(what);
                            ui.end_row();
                        }
                    } else {
                        for [a, k] in &def.controls {
                            ui.label(a);
                            ui.label(RichText::new(k).monospace());
                            ui.end_row();
                        }
                    }
                });
                if let Some(m) = def.movement_model {
                    ui.label(RichText::new(format!("Movement model: {}", params::ChoiceParam::name(m))).small());
                }
                ui.label(RichText::new("H how it works · F2 rooms · F4 leave · F5 reset room").small().weak());
            });
        if !open || open_guide {
            self.card_until = None;
        }
        open_guide
    }

    /// The teleport menu (F2). Returns where to go.
    pub fn teleport_menu(&mut self, ctx: &egui::Context) -> Option<TeleportTarget> {
        if !self.teleport_open {
            return None;
        }
        let mut target = None;
        let mut open = true;
        egui::Window::new("Go to")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if ui.button("Pavilion plaza").clicked() {
                    target = Some(TeleportTarget::Hub);
                }
                if ui.button("Wilderness (somewhere far)").clicked() {
                    target = Some(TeleportTarget::Wilderness);
                }
                ui.separator();
                let mut wing = String::new();
                for e in &self.entries {
                    if e.wing != wing {
                        wing = e.wing.clone();
                        ui.label(RichText::new(format!("{} wing", wing)).strong());
                    }
                    ui.horizontal(|ui| {
                        if ui.button(&e.name).clicked() {
                            target = Some(TeleportTarget::Room(e.key.clone()));
                        }
                        ui.label(RichText::new(&e.about).small());
                    });
                }
                if !self.errors.is_empty() {
                    ui.separator();
                    for e in &self.errors {
                        ui.label(RichText::new(e).color(egui::Color32::LIGHT_RED).small());
                    }
                }
            });
        if !open || target.is_some() {
            self.teleport_open = false;
        }
        target
    }

    /// Room-file errors (hot reload) stay on screen until fixed.
    pub fn error_panel(&self, ctx: &egui::Context) {
        if self.errors.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("room_errors")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0]).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(egui::Color32::from_rgb(70, 20, 20)).show(ui, |ui| {
                ui.label(RichText::new("Room file errors (fix the file; it reloads automatically)").strong());
                for e in &self.errors {
                    ui.label(RichText::new(e).monospace().small());
                }
            });
        });
    }
}

/// Watches the rooms directory; `poll` returns true once changes have settled.
#[cfg(not(target_arch = "wasm32"))]
pub struct RoomWatcher {
    _watcher: notify::RecommendedWatcher,
    rx: Receiver<()>,
    dirty_since: Option<Instant>,
    pub dir: std::path::PathBuf,
}

/// No files to watch in the browser (rooms are built in).
#[cfg(target_arch = "wasm32")]
pub struct RoomWatcher {
    pub dir: std::path::PathBuf,
}

#[cfg(target_arch = "wasm32")]
impl RoomWatcher {
    pub fn start() -> Option<Self> {
        None
    }

    pub fn poll(&mut self) -> bool {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl RoomWatcher {
    pub fn start() -> Option<Self> {
        use notify::Watcher;
        let dir = pav_core::room::rooms_dir()?;
        let (tx, rx) = channel();
        let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                // Reading files (our own reload) produces access events: ignore those.
                if matches!(ev.kind, notify::EventKind::Access(_)) {
                    return;
                }
                if ev.paths.iter().any(|p| p.extension().is_some_and(|x| x == "toml")) {
                    let _ = tx.send(());
                }
            }
        })
        .map_err(|e| log::warn!("room hot reload unavailable: {e}"))
        .ok()?;
        w.watch(&dir, notify::RecursiveMode::NonRecursive).map_err(|e| log::warn!("cannot watch {}: {e}", dir.display())).ok()?;
        log::info!("hot reload: watching {}", dir.display());
        Some(Self { _watcher: w, rx, dirty_since: None, dir })
    }

    pub fn poll(&mut self) -> bool {
        while self.rx.try_recv().is_ok() {
            self.dirty_since = Some(Instant::now());
        }
        match self.dirty_since {
            Some(t) if t.elapsed() > Duration::from_millis(250) => {
                self.dirty_since = None;
                true
            }
            _ => false,
        }
    }
}
