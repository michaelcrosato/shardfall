//! The game window: owns graphics, UI, input, the simulation thread and the camera.

use std::sync::Arc;

use web_time::Instant;

use anyhow::{Result, anyhow};
use glam::{Mat4, Quat, Vec2, Vec3};
use pav_core::params::{ParamVisitor, Tunable, nested};
use pav_core::prop_preview::StudioMode;
use pav_core::{InputFrame, Sim, SimConfig};
use pav_render::gpu::BackendChoice;
use pav_render::scene::{MeshInstance, MeshKey, Style, flags as rflags};
use pav_view::{CameraParams, CameraRig, ViewBuilder, ViewSettings};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::boot::{self, stage};
use crate::edit::Editor;
use crate::gfx::Gfx;
use crate::hud::{CameraDirector, FeelOverlay, FeelSettings, HudCtx, Latency, LatencySample, PhysicsOverlay};
use crate::input::{Device, Input};
use crate::panel::{Panel, PanelAction};
use crate::rooms::{RoomEntry, RoomHud, RoomWatcher, TeleportTarget};
use crate::settings::Settings;
use crate::simhost::SimHost;
use crate::ui::{self, MenuAction};
use crate::uiinput::UiInput;

#[cfg(not(target_arch = "wasm32"))]
pub fn run(settings: Settings) -> Result<()> {
    let event_loop = stage("event loop", || Ok((EventLoop::new()?, String::new())))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(settings);
    event_loop.run_app(&mut app)?;
    match app.fatal.take() {
        Some(e) => Err(anyhow!(e)),
        None => Ok(()),
    }
}

/// In the browser the event loop runs from the page's animation frames; this returns at once.
/// It polls only until the graphics are set up (`about_to_wait`).
#[cfg(target_arch = "wasm32")]
pub fn run(settings: Settings) -> Result<()> {
    use winit::platform::web::EventLoopExtWebSys;
    let event_loop = stage("event loop", || Ok((EventLoop::new()?, String::new())))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.spawn_app(App::new(settings));
    Ok(())
}

/// App-level tunables (the "app" group in the panel).
#[derive(Clone, Debug, PartialEq)]
pub struct AppSettings {
    pub vsync: bool,
    pub smoothing: bool,
    pub show_stats: bool,
    pub show_guide: bool,
    pub aim_marker: bool,
}

impl Tunable for AppSettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.bool("vsync", &mut self.vsync, "Wait for the display refresh (off = lowest latency, may tear)");
        v.bool("smoothing", &mut self.smoothing, "Interpolate between simulation ticks");
        v.bool("show_stats", &mut self.show_stats, "FPS / tick overlay");
        v.bool("show_guide", &mut self.show_guide, "Control guide overlay");
        v.bool("aim_marker", &mut self.aim_marker, "Show where bombs will land");
    }
}

/// Sound settings (the "audio" group).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioSettings {
    pub master: f32,
    pub sfx: f32,
    pub music: f32,
    pub footsteps: bool,
}

impl Tunable for AudioSettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("master", &mut self.master, 0.0, 2.0, "Master volume");
        v.float("sfx", &mut self.sfx, 0.0, 2.0, "Sound effects volume");
        v.float("music", &mut self.music, 0.0, 2.0, "Music volume");
        v.bool("footsteps", &mut self.footsteps, "Footstep sounds");
    }
}

struct Root<'a> {
    sim: &'a mut SimConfig,
    camera: &'a mut CameraParams,
    view: &'a mut ViewSettings,
    app: &'a mut AppSettings,
    audio: &'a mut AudioSettings,
}

impl Tunable for Root<'_> {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        self.sim.visit_groups(v);
        nested(v, "camera", self.camera);
        nested(v, "view", self.view);
        nested(v, "audio", self.audio);
        nested(v, "app", self.app);
    }
}

#[derive(Default)]
struct Mouse {
    right_down: bool,
    pos: Vec2,
}

struct Fps {
    frames: u32,
    since: Instant,
    fps: f32,
    frame_ms: f32,
}

pub struct App {
    settings: Settings,
    gfx: Option<Gfx>,
    egui_ctx: egui::Context,
    egui_state: Option<UiInput>,
    host: Option<SimHost>,
    rig: CameraRig,
    view: ViewSettings,
    /// View settings before the room's `[view]` table and pad overrides were applied, and
    /// which room / pad state they belong to.
    /// The camera and the look of the place the player is in, and the light on the way there.
    place: pav_view::place::Place,
    placed: bool,
    dusk: crate::rooms::Dusk,
    /// The player is in the plaza's rift: they went through it once, and come out before it
    /// takes them again.
    in_rift: bool,
    sim_config: SimConfig,
    app_settings: AppSettings,
    builder: ViewBuilder,
    input: Input,
    panel: Panel,
    menu_open: bool,
    paused_before_menu: bool,
    show_boot: bool,
    boot_done_at: Option<Instant>,
    started: Instant,
    last: Instant,
    fps: Fps,
    mouse: Mouse,
    screenshot_requested: bool,
    scene_name: String,
    toast: Option<(String, Instant)>,
    hud: RoomHud,
    watcher: Option<RoomWatcher>,
    editor: Editor,
    audio: Option<pav_audio::AudioOut>,
    /// Whose sounds it has: the `games` game being played, or none.
    bank_of: Option<&'static str>,
    audio_settings: AudioSettings,
    /// Tick at which the app last pushed its config (the sim's copy is adopted after that).
    config_push_tick: u64,
    latency: Latency,
    director: CameraDirector,
    feel: FeelOverlay,
    physics: PhysicsOverlay,
    quit: bool,
    /// The Look & Filters window and the look layer over `view`.
    look_ui: crate::look_ui::LookUi,
    animation_ui: crate::animation_ui::AnimationUi,
    studio_mode: StudioMode,
    studio_navigation: bool,
    asset_ui: crate::asset_ui::AssetUi,
    asset_watcher: crate::asset_watch::AssetWatcher,
    creature_ui: crate::creature_ui::CreatureUi,
    creature_watcher: crate::creature_watch::CreatureWatcher,
    animation_watcher: Option<crate::animation_watch::AnimationWatcher>,
    animation_watch_attempted: bool,
    /// Station guide (H) and field guide.
    guide: crate::guide_ui::GuideUi,
    /// When the player last arrived somewhere new (another place, a teleport): the screen
    /// transition opens from then.
    arrival: Option<Instant>,
    /// Shardfall windows (inventory, vendor...), the latest game frame and the place whose
    /// look is applied.
    game_ui: crate::arpg_items::GameUi,
    /// When the hero was last saved.
    keeper: crate::save::Keeper,
    /// Menus on the gamepad (`pav_ui::padnav`) and the pointer events it makes this frame.
    padnav: pav_ui::padnav::PadNav,
    pad_events: Vec<egui::Event>,
    /// The pause menu's page.
    menu_page: crate::menu::Page,
    /// The UI's zoom: the screen's own scale for a TV across the room, times the player's size.
    ui_zoom: f32,
    /// The controller's extras: rumble, the light bar, the adaptive triggers (`pad_fx`).
    pad_fx: crate::pad_fx::PadFx,
    /// A DualSense's motion aim in 52in1 (`motion`).
    motion_aim: crate::motion::MotionAim,
    /// Shout to roar in 52in1: a shout's press of War Cry's button (`voice`).
    roar: crate::voice::Roar,
    /// Same-screen co-op: local players on controllers of their own (`couch`).
    couch: crate::couch::Couch,
    game_frame: Option<std::sync::Arc<pav_core::arpg::GameFrame>>,
    game_place: Option<pav_core::arpg::Place>,
    /// Phones and tablets: fingers, the on-screen controls and swipes (touch.rs).
    touch: crate::touch::Touch,
    /// The browser says this is a touch screen (or a finger has touched it).
    touch_screen: bool,
    /// The egui style applied: (touch sizes, a studio's desk sizes).
    touch_styled: (bool, bool),
    /// Touch screens draw at most 60 frames a second: when the next one is due.
    next_draw: Instant,
    /// Auto-attack, graphics quality, tips seen (saved).
    prefs: crate::save::Prefs,
    scaler: crate::quality::Scaler,
    #[cfg(not(target_arch = "wasm32"))]
    bridge: Option<crate::bridge::Bridge>,
    #[cfg(target_arch = "wasm32")]
    pending_gfx: Option<std::rc::Rc<std::cell::RefCell<Option<Result<Gfx>>>>>,
    #[cfg(target_arch = "wasm32")]
    audio_resumed: bool,
    init_started: bool,
    pub fatal: Option<String>,
    /// The splash over the plaza when the game opens (no menu follows: the game and the
    /// tools are places on the plaza, `pav_core::plaza`).
    splash: Option<pav_ui::splash::Splash>,
    /// Opening on the plaza: seconds left of the high view over it, and the play camera to
    /// come down to.
    opening: Option<CameraParams>,
    opened: bool,
    /// The saved Shardfall hero (name, level) the plaza's rift offers, read when the plaza
    /// shows (None inside: not read yet).
    plaza_saved: Option<(Option<(String, u32)>, u32)>,
    /// The player has had control (said to 52in1 once).
    played: bool,
    /// A `games` game's own menu is open; the row taken from it, for the game's next tick; it
    /// has a pause of its own, which was asked for.
    game_menu: bool,
    /// Seconds it has been up.
    game_menu_for: f32,
    kept_at: Instant,
    /// The player was told that the hero can't be saved.
    unsaved: bool,
    game_choice: Option<(u8, i8)>,
    /// How hard the player asked for it in the menu, until the game goes on and has it.
    hardness_asked: Option<pav_core::arpg::Hardness>,
    /// What its screen offers to take (`pav_ui::pointing`), and whether the mouse went down on one of those:
    /// then it isn't held over the world behind.
    pointing: pav_ui::pointing::Pointing,
    /// Ticks a check still wants the game's bot to play (`hub::wanted`).
    bot_left: Option<u64>,
    /// Shardfall's, for that.
    hero_bot: pav_core::arpg::bot::Bot,
    on_button: bool,
    /// Where a finger tapped such a game's world last.
    tapped: Option<egui::Pos2>,
    game_pause: Option<bool>,
    /// The mouse is to be held for a game's view.
    mouse_wanted: bool,
    /// The plaza's Language window.
    language_open: bool,
    /// A round on the AI Hub (the page was opened for a session): no splash or menus.
    round: Option<crate::round::Round>,
    /// When the round last ran (`tick_round`), and whether it lets the player steer.
    round_at: Option<Instant>,
    round_input: bool,
    /// The player's 52in1 settings (volumes, vibration, the DualSense's extras), when the hub
    /// runs the game: they apply on top of the game's own.
    hub_settings: Option<crate::hub::Settings>,
}

impl App {
    fn new(mut settings: Settings) -> Self {
        let in_round = crate::hub::active();
        crate::save::page_of(&settings.scene);
        let mut round_game = None;
        if in_round {
            // A session opens straight into the round: the round's world replaces this one
            // once the hub has said who plays.
            settings.splash = false;
            let key = settings.scene.split('/').next().unwrap_or_default();
            round_game = pav_core::games::find(key).map(|_| settings.scene.clone());
            settings.scene = "empty".into();
        }
        let scene_name = settings.scene.clone();
        let touch_screen = crate::platform::touch_screen();
        let mut app = Self {
            gfx: None,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            host: None,
            rig: CameraRig::default(),
            view: ViewSettings::default(),
            place: Default::default(),
            placed: false,
            dusk: Default::default(),
            in_rift: false,
            sim_config: SimConfig::default(),
            app_settings: AppSettings {
                vsync: settings.vsync,
                smoothing: true,
                // The frame-time readout is a diagnostic: on by default only natively (F1 turns
                // it on in the browser); the AI Hub's screenshots never show it.
                show_stats: cfg!(not(target_arch = "wasm32")),
                show_guide: false,
                aim_marker: true,
            },
            builder: ViewBuilder::new(),
            input: Input::new(),
            panel: Panel::new(),
            menu_open: false,
            paused_before_menu: false,
            // (F3. It opens by itself only when a stage failed.)
            show_boot: false,
            boot_done_at: None,
            started: Instant::now(),
            last: Instant::now(),
            fps: Fps { frames: 0, since: Instant::now(), fps: 0.0, frame_ms: 0.0 },
            mouse: Mouse::default(),
            screenshot_requested: false,
            scene_name,
            toast: None,
            hud: RoomHud::default(),
            watcher: None,
            editor: Editor::default(),
            audio: None,
            bank_of: None,
            audio_settings: AudioSettings { master: 0.8, sfx: 1.0, music: 0.7, footsteps: true },
            config_push_tick: 0,
            latency: Latency::default(),
            director: CameraDirector::default(),
            feel: FeelOverlay::default(),
            physics: PhysicsOverlay::default(),
            quit: false,
            look_ui: crate::look_ui::LookUi::load(),
            animation_ui: crate::animation_ui::AnimationUi::new(settings.animation_studio),
            studio_mode: StudioMode::World,
            studio_navigation: settings.animation_studio || settings.asset_studio || settings.creature_studio,
            asset_ui: crate::asset_ui::AssetUi::new(settings.asset_studio),
            asset_watcher: crate::asset_watch::AssetWatcher::new(),
            creature_ui: crate::creature_ui::CreatureUi::new(settings.creature_studio),
            creature_watcher: crate::creature_watch::CreatureWatcher::new(),
            animation_watcher: None,
            animation_watch_attempted: false,
            guide: Default::default(),
            arrival: None,
            game_ui: Default::default(),
            keeper: Default::default(),
            padnav: Default::default(),
            pad_events: Vec::new(),
            menu_page: Default::default(),
            ui_zoom: 1.0,
            pad_fx: Default::default(),
            motion_aim: Default::default(),
            roar: Default::default(),
            couch: Default::default(),
            game_frame: None,
            game_place: None,
            touch: Default::default(),
            touch_screen,
            touch_styled: (false, false),
            next_draw: Instant::now(),
            prefs: crate::save::load_prefs(),
            scaler: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            bridge: None,
            #[cfg(target_arch = "wasm32")]
            pending_gfx: None,
            #[cfg(target_arch = "wasm32")]
            audio_resumed: false,
            init_started: false,
            fatal: None,
            splash: settings.splash.then(pav_ui::splash::Splash::default),
            opening: None,
            opened: false,
            plaza_saved: None,
            played: false,
            game_menu: false,
            game_menu_for: 0.0,
            kept_at: Instant::now(),
            unsaved: false,
            game_choice: None,
            hardness_asked: None,
            pointing: Default::default(),
            bot_left: None,
            hero_bot: Default::default(),
            on_button: false,
            tapped: None,
            game_pause: None,
            mouse_wanted: false,
            language_open: false,
            round: in_round.then(|| crate::round::Round::new(round_game)),
            round_at: None,
            round_input: true,
            hub_settings: crate::hub::settings(),
            settings,
        };
        if in_round {
            app.app_settings.show_stats = false;
        }
        crate::lang::init(&app.settings.lang, &app.prefs);
        crate::lang::install_fonts(&app.egui_ctx, &[]);
        // The game's base style (sized for a TV, no selectable labels); touch screens and the
        // studios switch to theirs each frame (`game_style`).
        pav_ui::game_style(&app.egui_ctx, false, false);
        if touch_screen {
            // Phones: touch controls from the start, none of the desktop's diagnostics.
            app.input.last_device = Device::Touch;
            app.app_settings.show_stats = false;
        }
        app
    }

    /// A finger on the screen: the touch layer decides whether it is the stick, a control, a
    /// swipe or egui's (and then egui gets the event).
    fn on_touch(&mut self, t: &winit::event::Touch, event: &WindowEvent) {
        #[cfg(target_arch = "wasm32")]
        self.resume_audio();
        if let Some(splash) = self.splash.as_mut().filter(|s| s.covering()) {
            // A touch on the splash ends it.
            splash.skip();
            return;
        }
        let Some(g) = &self.gfx else { return };
        let ppp = self.egui_ctx.zoom_factor() * g.window.scale_factor() as f32;
        let pos = egui::pos2(t.location.x as f32 / ppp, t.location.y as f32 / ppp);
        self.input.last_device = Device::Touch;
        self.touch_screen = true;
        use winit::event::TouchPhase as P;
        let to_egui = match t.phase {
            P::Started => {
                // (The root layer is everywhere; only windows and labels over the game count.)
                let under = self.egui_ctx.layer_id_at(pos).filter(|l| *l != egui::LayerId::background());
                let to_egui = self.touch.down(t.id, pos, under);
                if under.is_some() && pav_ui::padnav::slider_at(&self.egui_ctx, pos) {
                    self.touch.on_slider(t.id);
                }
                to_egui
            }
            P::Moved => self.touch.moved(t.id, pos),
            P::Ended => self.touch.up(t.id, pos, false),
            P::Cancelled => self.touch.up(t.id, pos, true),
        };
        if to_egui {
            if let (Some(st), Some(g)) = (&mut self.egui_state, &self.gfx) {
                st.on_window_event(&g.window, event);
            }
        }
    }

    /// The place on screen has a map: only a descent level does.
    fn has_map(&self) -> bool {
        self.game_frame.as_ref().is_some_and(|g| g.level.is_some())
    }

    /// A tap on the open game closes what is open over it, one thing at a time.
    fn close_on_tap(&mut self) {
        if self.menu_open {
            self.set_menu(false);
        } else if self.game_ui.any_open() {
            self.game_ui.close_all();
        } else if self.game_ui.map {
            self.game_ui.map = false;
        } else if self.look_ui.open {
            self.look_ui.open = false;
            self.look_ui.save_if_dirty(true);
        } else if self.guide.station || self.guide.field {
            self.guide.station = false;
            self.guide.field = false;
        } else if self.hud.teleport_open {
            self.hud.teleport_open = false;
        } else if self.hud.card_visible() {
            self.hud.hide_card();
        }
    }

    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let s = self.settings.clone();
        let window = stage("window", || {
            let mut attrs = Window::default_attributes().with_title("Shardfall");
            #[cfg(not(target_arch = "wasm32"))]
            {
                attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(s.width, s.height));
            }
            // In the browser the window is a canvas filling the page (sized by the page's CSS).
            #[cfg(target_arch = "wasm32")]
            {
                use winit::platform::web::WindowAttributesExtWebSys;
                attrs = attrs.with_append(true);
            }
            if s.fullscreen {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
            }
            let w = Arc::new(el.create_window(attrs)?);
            let sz = w.inner_size();
            let d = format!("{}x{} px, scale {:.2}", sz.width, sz.height, w.scale_factor());
            Ok((w, d))
        })?;
        let backend = BackendChoice::parse(&s.backend)
            .ok_or_else(|| anyhow!("unknown backend '{}' in settings (use vulkan or dx12)", s.backend))?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let gfx = Gfx::new(window, backend, s.vsync)?;
            self.finish_init(gfx)
        }
        // The browser hands out the GPU asynchronously: `about_to_wait` finishes the start.
        #[cfg(target_arch = "wasm32")]
        {
            let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
            let fill = slot.clone();
            wasm_bindgen_futures::spawn_local(async move {
                *fill.borrow_mut() = Some(Gfx::create(window, backend, s.vsync).await);
            });
            self.pending_gfx = Some(slot);
            Ok(())
        }
    }

    /// The rest of the start, once graphics exist.
    fn finish_init(&mut self, gfx: Gfx) -> Result<()> {
        let s = self.settings.clone();
        let window = gfx.window.clone();
        let egui_state = stage("ui", || {
            let st = UiInput::new(&self.egui_ctx, &window, gfx.device.limits().max_texture_dimension_2d as usize);
            Ok((st, String::new()))
        })?;
        let bank = std::sync::Arc::new(pav_audio::Bank::of(None));
        self.audio = stage("audio", || match pav_audio::AudioOut::start(bank) {
            Ok(a) => {
                let d = format!("{} @ {} Hz", a.device, a.sample_rate);
                Ok((Some(a), d))
            }
            Err(e) => Ok((None, format!("no sound ({e}); continuing silently"))),
        })?;
        // Rooms can name saved objects. Load the library before constructing the scene, and
        // the workshop materials before the objects that wear them.
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = pav_tools::material_tools::initialize_authored() {
            self.asset_ui.report(Err(format!("Could not load saved materials: {error:#}")));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = pav_tools::asset_tools::initialize_authored() {
            self.asset_ui.report(Err(format!("Could not load saved objects: {error:#}")));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = pav_tools::creature_tools::initialize_authored() {
            self.creature_ui.report(Err(format!("Could not load saved creatures: {error:#}")));
        }
        let mut sim = stage("simulation", || {
            let mut sim = Sim::new(&s.scene, s.seed)?;
            let mut d = format!(
                "scene '{}', seed {}, {} entities, {} blocks",
                s.scene,
                s.seed,
                sim.state.entities.len(),
                sim.state.statics.block_count()
            );
            if let Some(level) = crate::save::restore_into(&mut sim) {
                d += &format!(", saved hero (level {level})");
            }
            Ok((sim, d))
        })?;
        if s.animation_studio {
            // Read authored sets before selecting a clip. Keep the embedded library if a
            // file is invalid, so the studio can still open and report the error.
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = pav_core::clips::library();
                if pav_core::anim::disk_dir().is_some() {
                    if let Err(e) = pav_core::anim::reload(true) {
                        self.animation_ui.report(Err(e));
                    }
                }
                if let Err(e) = pav_tools::animation_tools::reload_authored() {
                    self.animation_ui.report(Err(format!("{e:#}")));
                }
            }
            let name = if s.animation_clip.is_empty() { "QUATERNIUS/Idle_Loop" } else { &s.animation_clip };
            let mut session = pav_tools::Session::from_live(sim, self.rig.clone(), self.view.clone(), None);
            let args = serde_json::json!({"clip":name}).as_object().unwrap().clone();
            pav_tools::preview_tools::t_anim_preview(&mut session, &args)?;
            let (live, rig, view, _) = session.into_live();
            sim = live;
            self.rig = rig;
            self.view = view;
            self.show_boot = false;
            self.app_settings.show_stats = false;
            self.app_settings.show_guide = false;
        }
        if s.asset_studio {
            let name = if s.asset_name.is_empty() { "BUILTIN/bench" } else { &s.asset_name };
            let mut session = pav_tools::Session::from_live(sim, self.rig.clone(), self.view.clone(), None);
            let args = serde_json::json!({"name":name}).as_object().unwrap().clone();
            pav_tools::asset_preview_tools::t_asset_preview(&mut session, &args)?;
            let (live, rig, view, _) = session.into_live();
            sim = live;
            self.rig = rig;
            self.view = view;
            self.show_boot = false;
            self.app_settings.show_stats = false;
            self.app_settings.show_guide = false;
        }
        if s.creature_studio {
            let mut session = pav_tools::Session::from_live(sim, self.rig.clone(), self.view.clone(), None);
            let mut args = serde_json::json!({"action":"open"}).as_object().unwrap().clone();
            if !s.creature_name.is_empty() {
                args.insert("name".into(), serde_json::json!(s.creature_name));
            }
            let result = pav_tools::creature_preview_tools::t_creature_preview(&mut session, &args)
                .map(|output| match output {
                    pav_tools::Output::Json(v) => v,
                    pav_tools::Output::Image { meta, .. } => meta,
                })
                .map_err(|error| format!("{error:#}"));
            self.creature_ui.report(result);
            let (live, rig, view, _) = session.into_live();
            sim = live;
            self.rig = rig;
            self.view = view;
            self.show_boot = false;
            self.app_settings.show_stats = false;
            self.app_settings.show_guide = false;
        }
        self.sim_config = sim.config.clone();
        self.rig.snap(sim.frame().focus);
        self.hud.entries = room_entries(&sim);
        self.hud.errors = sim.state.world.errors.clone();
        self.watcher = RoomWatcher::start();
        self.animation_watch_attempted = crate::animation_watch::AnimationWatcher::directory_exists();
        if self.animation_watch_attempted {
            self.animation_watcher = crate::animation_watch::AnimationWatcher::start();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !s.pad_script.is_empty() {
            match std::fs::read_to_string(&s.pad_script)
                .map_err(|e| e.to_string())
                .and_then(|t| crate::input::PadScript::parse(&t))
            {
                Ok(p) => {
                    log::info!("pad script: {} steps from {}", p.steps.len(), s.pad_script);
                    self.input.pad_script = Some(p);
                }
                Err(e) => log::error!("pad script {}: {e}", s.pad_script),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !s.bridge.is_empty() {
            self.bridge = stage("agent bridge", || match crate::bridge::Bridge::start(&s.bridge) {
                Ok(b) => {
                    let d = format!("listening on {}", b.addr);
                    Ok((Some(b), d))
                }
                Err(e) => Ok((None, format!("could not listen on {} ({e}); continuing without it", s.bridge))),
            })?;
        }
        self.host = Some(SimHost::start(sim));
        // (The browser doesn't say: there Auto finds out from the first frames.)
        self.scaler.integrated = gfx.adapter.get_info().device_type == pav_render::wgpu::DeviceType::IntegratedGpu;
        self.gfx = Some(gfx);
        self.egui_state = Some(egui_state);
        Ok(())
    }

    /// Whether the gamepad drives a menu cursor now (a game window or the pause menu is open).
    fn pad_ui_active(&self) -> bool {
        self.input.last_device == Device::Gamepad
            && (self.menu_open
                || self.game_ui.any_open()
                || self.look_ui.open
                || self.guide.station
                || self.guide.field
                || self.language_open
                || self.game_menu)
    }

    /// Gamepad in menus: D-pad down opens the hero's panels (L1 / R1 turn them), Circle goes
    /// back; while a window is open the D-pad or the left stick moves between its items, Cross
    /// and Square click them, Triangle is Shift, the right stick scrolls (`pav_ui::padnav`), and
    /// the game gets no pad input.
    fn pad_menus(&mut self, dt: f32) {
        use crate::input::PadButton as B;
        let taps = std::mem::take(&mut self.input.pad.taps);
        let game = self.game_frame.is_some();
        if self.input.last_device != Device::Gamepad {
            self.pad_events.extend(self.padnav.release());
            self.padnav.reset();
            return;
        }
        let ui = &mut self.game_ui;
        if game && !self.menu_open && taps.contains(&B::Down) && !ui.any_open() {
            ui.inventory = true;
            return;
        }
        if !self.pad_ui_active() {
            self.pad_events.extend(self.padnav.release());
            self.padnav.reset();
            return;
        }
        let ui = &mut self.game_ui;
        // Turn between the hero's panels.
        let cycle = taps.contains(&B::R1) as i32 - taps.contains(&B::L1) as i32;
        if cycle != 0 && game && !self.menu_open {
            let now = [ui.inventory, ui.character, ui.skills, ui.tree.open].iter().position(|x| *x).unwrap_or(0) as i32;
            let next = (now + cycle).rem_euclid(4);
            ui.inventory = next == 0;
            ui.character = next == 1;
            ui.skills = next == 2;
            ui.tree.open = next == 3;
        }
        if taps.contains(&B::Circle) {
            self.back();
        }
        let dirs: Vec<pav_ui::padnav::Dir> = taps
            .iter()
            .filter_map(|b| match b {
                B::Up => Some(pav_ui::padnav::Dir::Up),
                B::Down => Some(pav_ui::padnav::Dir::Down),
                B::Left => Some(pav_ui::padnav::Dir::Left),
                B::Right => Some(pav_ui::padnav::Dir::Right),
                _ => None,
            })
            .collect();
        let pad = &self.input.pad;
        let input = pav_ui::padnav::PadIn {
            taps: dirs,
            stick: pad.left,
            scroll: pad.right.y,
            // (A press shorter than a frame counts as held for that frame, as keys do: a quick
            // tap on a slow TV frame still clicks.)
            cross: pad.cross_held || taps.contains(&B::Cross),
            square: pad.square_held || taps.contains(&B::Square),
            triangle: pad.triangle_held,
            settled: self.game_menu_for > 0.5,
            dt,
        };
        // The pad starts from the item the mouse was on (hover moves the focus).
        let ppp = self.egui_ctx.zoom_factor() * self.gfx.as_ref().map_or(1.0, |g| g.window.scale_factor() as f32);
        let mouse = self.input.mouse_active.then(|| egui::pos2(self.input.cursor.x / ppp, self.input.cursor.y / ppp));
        let was = self.padnav.focused();
        let events = self.padnav.frame(&self.egui_ctx, &input, mouse);
        if was.is_some()
            && self.padnav.focused().is_some()
            && was != self.padnav.focused()
            && (!input.taps.is_empty() || input.stick.length() > 0.5)
        {
            self.blip("tick.move");
        }
        self.pad_events.extend(events);
        // Menus have the pad: nothing reaches the game.
        let pad = &mut self.input.pad;
        pad.left = Vec2::ZERO;
        pad.right = Vec2::ZERO;
        (pad.held, pad.tapped) = (0, 0);
        pad.zoom = 0.0;
        pad.rotate = 0.0;
    }

    /// Circle or Esc: back a page in the pause menu, or close what is open.
    fn back(&mut self) {
        self.blip("tick.back");
        let ui = &mut self.game_ui;
        if self.menu_open && self.menu_page != crate::menu::Page::Main {
            self.menu_page = crate::menu::Page::Main;
        } else if ui.any_open() && !self.menu_open {
            // (What is on top first: the skill chooser, a mastery's options.)
            ui.back();
        } else if self.look_ui.open && !self.menu_open {
            self.look_ui.open = false;
            self.look_ui.save_if_dirty(true);
        } else if (self.guide.station || self.guide.field) && !self.menu_open {
            self.guide.station = false;
            self.guide.field = false;
        } else if self.language_open && !self.menu_open {
            self.language_open = false;
        } else {
            self.set_menu(false);
        }
    }

    /// Holds and hides the mouse for a game that turns its view by it, or lets it go. (A browser
    /// only does it on a click, so a click asks again.)
    fn grab(window: &winit::window::Window, hold: bool) {
        use winit::window::CursorGrabMode as Mode;
        let done = if hold {
            window.set_cursor_grab(Mode::Locked).or_else(|_| window.set_cursor_grab(Mode::Confined))
        } else {
            window.set_cursor_grab(Mode::None)
        };
        if let Err(e) = done {
            log::debug!("mouse: {e}");
        }
        window.set_cursor_visible(!hold);
    }

    /// A menu's own sound.
    fn blip(&self, name: &str) {
        if let Some(a) = &self.audio {
            a.play(name, Default::default());
        }
    }

    /// What is heard all the time: the place's music (its calm part while a menu is open), the
    /// room around it, and how loud. The player's 52in1 volumes multiply the game's own.
    fn hear(&self, a: &pav_audio::AudioOut, frame: &pav_core::RenderFrame, studio: bool) {
        let set = &self.audio_settings;
        let hub = self.hub_settings.as_ref().map_or((1.0, 1.0), |h| (h.effects.clamp(0.0, 1.0), h.music.clamp(0.0, 1.0)));
        a.volumes(pav_audio::Volumes {
            master: set.master,
            sfx: set.sfx * self.prefs.effects * hub.0,
            music: set.music * self.prefs.music * hub.1,
        });
        let air = &frame.ambience;
        a.space(pav_audio::Space { size: air.echo, wet: air.wet, ..Default::default() });
        let track = air.music.as_deref().filter(|_| !studio && set.master > 0.0);
        a.music(track, if self.menu_open { 0.0 } else { air.intensity });
    }

    fn toast(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        log::info!("{m}");
        self.toast = Some((m, Instant::now()));
    }

    fn load_scene(&mut self, name: &str) {
        let Some(host) = &self.host else { return };
        let (scene, seed) = (name.to_string(), self.settings.seed);
        host.exec(move |sim| {
            // Keep the hero: save, build the scene, put them back in. (With what the player
            // tuned, not the settings of the place they left.)
            crate::save::save_from(sim);
            match Sim::new(&scene, seed) {
                Ok(mut fresh) => {
                    fresh.retune(&sim.tuned());
                    crate::save::restore_into(&mut fresh);
                    *sim = fresh;
                }
                Err(e) => log::error!("could not load scene: {e:#}"),
            }
        });
        self.scene_name = name.to_string();
        log::info!("loaded {}", self.scene_name);
    }

    /// Resets the whole scene (menu).
    fn reset(&mut self) {
        if let Some(host) = &self.host {
            host.exec(move |sim| {
                crate::save::save_from(sim);
                if let Err(e) = sim.reset() {
                    log::error!("reset failed: {e:#}");
                }
                crate::save::restore_into(sim);
            });
        }
        self.toast("scene reset");
    }

    /// Resets the room the player is in (F5).
    fn reset_room(&mut self) {
        let Some(host) = &self.host else { return };
        match &self.hud.current {
            Some(r) => {
                let id = r.id;
                host.exec(move |sim| sim.reset_room(id));
                let name = r.def.name.clone();
                self.toast(format!("reset {name}"));
            }
            None => self.toast("Not in a room (Esc, Reset scene resets everything)"),
        }
    }

    fn teleport(&mut self, t: TeleportTarget) {
        let Some(host) = &self.host else { return };
        self.arrival = Some(Instant::now());
        let msg = match t {
            TeleportTarget::Room(key) => {
                let k = key.clone();
                let ok = host.query(move |sim| sim.teleport_to_room(&k)).unwrap_or(false);
                if ok { format!("went to {key}") } else { format!("could not go to {key}") }
            }
            TeleportTarget::Hub => {
                host.exec(|sim| {
                    if let Some(pid) = sim.state.player {
                        sim.set_position(pid, Vec3::new(0.0, 0.0, 6.0));
                    }
                });
                "went to the plaza".into()
            }
            TeleportTarget::Wilderness => {
                let a = self.started.elapsed().as_secs_f32() * 7.3;
                let p = Vec3::new(a.cos(), 0.0, a.sin()) * 220.0 + Vec3::Y * 25.0;
                host.exec(move |sim| {
                    sim.state.world.interest.push(p);
                    sim.update_streaming(usize::MAX);
                    sim.state.world.interest.pop();
                    if let Some(pid) = sim.state.player {
                        sim.set_position(pid, p);
                    }
                });
                "went to the wilderness".into()
            }
        };
        self.toast(msg);
    }

    fn open_teleport(&mut self) {
        if let Some(host) = &self.host {
            if let Some(e) = host.query(|sim| room_entries(sim)) {
                self.hud.entries = e;
            }
        }
        self.hud.teleport_open = true;
    }

    /// Hot reload: re-read room files and rebuild what changed.
    fn reload_rooms(&mut self) {
        let Some(host) = &self.host else { return };
        let dir = self.watcher.as_ref().map(|w| w.dir.clone());
        let sources = pav_core::room::load_sources(dir.as_deref());
        let (defs, errors) = pav_core::room::parse_all(&sources);
        self.hud.errors = errors.iter().map(|(k, e)| format!("{k}: {e}")).collect();
        for e in &self.hud.errors {
            log::error!("room file: {e}");
        }
        let bad: Vec<String> = errors.into_iter().map(|(k, _)| k).collect();
        let changed = host
            .query(move |sim| {
                // Rooms whose file is broken keep their current definition.
                let mut defs = defs;
                for k in &bad {
                    if let Some(r) = sim.state.world.room(k) {
                        defs.push((k.clone(), (*r.def).clone()));
                    }
                }
                pav_tools::tools::reload_rooms(sim, defs)
            })
            .unwrap_or(0);
        if self.hud.errors.is_empty() {
            self.toast(format!("rooms reloaded ({changed} changed)"));
        }
    }

    fn set_menu(&mut self, open: bool) {
        let Some(host) = &self.host else { return };
        if open && self.round.is_some() {
            // In a round the hub runs the session: no pause, title screen or quitting.
            return;
        }
        if open && let Some(asked) = &mut self.game_pause {
            // The game has a pause of its own.
            *asked = true;
            return;
        }
        if open && !self.menu_open {
            self.menu_page = crate::menu::Page::Main;
            self.paused_before_menu = host.control().paused;
            host.set_control(|c| c.paused = true);
        } else if !open && self.menu_open {
            let p = self.paused_before_menu;
            host.set_control(|c| c.paused = p);
        }
        self.menu_open = open;
        self.input.clear();
    }

    /// The fixed system layer: never rebinds, works in every room.
    fn handle_key(&mut self, code: KeyCode) {
        let Some(host) = &self.host else { return };
        // In a round on 52in1 the hub keeps the time and everyone plays the same game: no tools.
        use KeyCode::*;
        if self.round.is_some() && matches!(code, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F12) {
            return;
        }
        if self.studio_mode == StudioMode::Animation {
            if let Some(p) = host.frames().1.animation_preview.as_ref() {
                let args = match code {
                    KeyCode::F6 => Some(serde_json::json!({"playing": !p.playing})),
                    KeyCode::F7 => Some(serde_json::json!({"step": 1})),
                    KeyCode::F8 => Some(serde_json::json!({"speed": (p.speed * 0.5).max(0.05)})),
                    KeyCode::F9 => Some(serde_json::json!({"speed": (p.speed * 2.0).min(8.0)})),
                    _ => None,
                };
                if let Some(args) = args {
                    self.studio_command(crate::animation_ui::Command {
                        tool: "anim_preview",
                        args: args.as_object().unwrap().clone(),
                    });
                    return;
                }
            }
        }
        if self.studio_mode == StudioMode::Prop {
            if let Some(p) = host.frames().1.prop_preview.as_ref() {
                let args = match code {
                    KeyCode::F6 => Some(serde_json::json!({"playing": !p.playing})),
                    KeyCode::F7 => Some(serde_json::json!({"playing": false, "time": p.time + 1.0 / 60.0})),
                    KeyCode::F8 => Some(serde_json::json!({"speed": (p.speed * 0.5).max(0.05)})),
                    KeyCode::F9 => Some(serde_json::json!({"speed": (p.speed * 2.0).min(8.0)})),
                    _ => None,
                };
                if let Some(args) = args {
                    self.studio_command(crate::animation_ui::Command {
                        tool: "asset_preview",
                        args: args.as_object().unwrap().clone(),
                    });
                    return;
                }
            }
        }
        if self.studio_mode == StudioMode::Creature {
            if let Some(p) = host.frames().1.creature_preview.as_ref() {
                let args = match code {
                    KeyCode::F6 => Some(serde_json::json!({"playing": !p.playing})),
                    KeyCode::F7 => Some(serde_json::json!({"step": 1})),
                    KeyCode::F8 => Some(serde_json::json!({"speed": (p.speed * 0.5).max(0.05)})),
                    KeyCode::F9 => Some(serde_json::json!({"speed": (p.speed * 2.0).min(8.0)})),
                    _ => None,
                };
                if let Some(args) = args {
                    self.studio_command(crate::animation_ui::Command {
                        tool: "creature_preview",
                        args: args.as_object().unwrap().clone(),
                    });
                    return;
                }
            }
        }
        // Shardfall's menu keys.
        if self.input.game && !self.menu_open && self.studio_mode == StudioMode::World {
            let ui = &mut self.game_ui;
            match code {
                KeyCode::KeyI | KeyCode::Tab => {
                    ui.inventory = !ui.inventory;
                    return;
                }
                KeyCode::KeyC => {
                    ui.character = !ui.character;
                    return;
                }
                KeyCode::KeyK => {
                    ui.skills = !ui.skills;
                    return;
                }
                KeyCode::KeyP => {
                    ui.tree.open = !ui.tree.open;
                    return;
                }
                KeyCode::KeyM => {
                    if self.game_frame.as_ref().is_some_and(|g| g.level.is_some()) {
                        ui.map = !ui.map;
                    }
                    return;
                }
                KeyCode::KeyT => {
                    // Town portal: home from anywhere.
                    if self.game_frame.as_ref().is_some_and(|g| g.place != pav_core::arpg::Place::Town) {
                        host.shared.command(pav_core::arpg::GameCmd::Travel(pav_core::arpg::Place::Town.code()));
                    }
                    return;
                }
                KeyCode::Escape if ui.any_open() => {
                    ui.back();
                    return;
                }
                _ => {}
            }
        }
        // In a game of the hook the keys are the game's own: what is left is Esc, F11 and, where
        // it is being made (not on a page that has gone out), the tools of the function keys.
        if host.frames().1.hud.play.is_some() && !matches!(code, KeyCode::Escape | KeyCode::F11) {
            let tools = [KeyCode::F1, KeyCode::F3, KeyCode::F5, KeyCode::F6, KeyCode::F7, KeyCode::F8, KeyCode::F9, KeyCode::F12];
            if cfg!(target_arch = "wasm32") || !tools.contains(&code) {
                return;
            }
        }
        match code {
            KeyCode::Escape if self.menu_open => self.back(),
            KeyCode::Escape => self.set_menu(true),
            KeyCode::F1 => self.panel.open = !self.panel.open,
            // How the room you are in works (outside the rooms: the field guide).
            KeyCode::KeyH if !self.input.game => {
                if self.hud.current.is_some() {
                    self.guide.station = !self.guide.station;
                } else {
                    self.guide.field = !self.guide.field;
                }
            }
            KeyCode::F2 => {
                if self.hud.teleport_open {
                    self.hud.teleport_open = false;
                } else {
                    self.open_teleport();
                }
            }
            KeyCode::F3 => self.show_boot = !self.show_boot,
            KeyCode::F4 => {
                host.exec(|sim| {
                    sim.leave_room();
                });
                self.toast("left the room");
            }
            KeyCode::F5 => self.reset_room(),
            KeyCode::F6 => host.set_control(|c| c.paused = !c.paused),
            KeyCode::F7 => host.set_control(|c| {
                c.paused = true;
                c.step_requests += 1;
            }),
            KeyCode::F8 => host.set_control(|c| c.speed = (c.speed * 0.5).max(0.0625)),
            KeyCode::F9 => host.set_control(|c| c.speed = (c.speed * 2.0).min(8.0)),
            KeyCode::F10 if self.studio_mode == StudioMode::World => {
                self.editor.on = !self.editor.on;
                self.editor.dragging = None;
                let on = self.editor.on;
                self.toast(if on { "edit mode on" } else { "edit mode off" });
            }
            KeyCode::F11 => {
                if let Some(g) = &self.gfx {
                    let fs = g.window.fullscreen().is_some();
                    g.window.set_fullscreen(if fs { None } else { Some(Fullscreen::Borderless(None)) });
                }
            }
            KeyCode::F12 => self.screenshot_requested = true,
            _ => {
                let digits = [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                    KeyCode::Digit7,
                    KeyCode::Digit8,
                ];
                // (In Shardfall the number keys are potions and belt items.)
                let digit =
                    digits.iter().position(|k| *k == code).filter(|i| *i < CameraParams::PRESETS.len() && !self.input.game);
                if let Some(i) = digit {
                    let yaw = self.rig.params.yaw;
                    self.rig.params = (CameraParams::PRESETS[i].1)();
                    if CameraParams::PRESETS[i].0 != "isometric" {
                        self.rig.params.yaw = yaw;
                    }
                    self.toast(format!("camera: {}", CameraParams::PRESETS[i].0));
                }
            }
        }
    }

    /// The round's logic (`round_frame`): the hub's events, the player's input out, the world's
    /// ticks, reports. It runs every frame and, in the browser, every 50 ms between frames too
    /// (`about_to_wait`), so drawing that falls behind (a software GPU: the hub's test machine)
    /// slows neither the round nor its traffic. Returns whether the player may steer.
    fn tick_round(&mut self) -> bool {
        let Some(host) = &self.host else { return true };
        if self.round.is_none() {
            return true;
        }
        let now = Instant::now();
        // (Out of sight a page is called once a second: a round goes by the clock all the same.)
        let dt = self.round_at.map_or(0.0, |t| (now - t).as_secs_f32()).min(2.0);
        self.round_at = Some(now);
        host.pump();
        let (_, curr, _, _) = host.frames();
        self.round_input = round_frame(&mut self.round, host, &mut self.audio_settings, &mut self.scene_name, &curr, dt);
        self.round_input
    }

    fn frame(&mut self) {
        if self.gfx.is_none() || self.host.is_none() {
            return;
        }
        // Touch screens draw at most 60 frames a second (a phone with a faster screen would
        // spend battery and heat on the rest).
        if self.touch_screen {
            let now = Instant::now();
            let step = std::time::Duration::from_micros(16_667);
            if now + std::time::Duration::from_micros(2_500) < self.next_draw {
                return;
            }
            self.next_draw = if now > self.next_draw + step { now + step } else { self.next_draw + step };
        }
        if let Some(r) = self.round.as_mut().filter(|r| r.fonts_due) {
            r.fonts_due = false;
            let names: Vec<String> = r.info.iter().flat_map(|i| i.players.iter().map(|p| p.name.clone())).collect();
            crate::lang::install_fonts(&self.egui_ctx, &names);
        }
        if self.round.as_ref().is_some_and(|r| r.idle()) {
            // A round before its start: the hub's card covers the game, so the frame is only
            // cleared (a browser that sees nothing drawn may stop asking for frames), leaving the
            // machine to copies still loading: the hub's test runs up to four on one. The hub is
            // heard every frame.
            self.last = Instant::now();
            self.tick_round();
            if let Some(g) = &mut self.gfx {
                g.clear_frame();
            }
            return;
        }
        let now = Instant::now();
        // The splash and the opening view keep the clock's time, however slow the frames (a
        // software GPU takes a second or more a frame); the game's own motion is capped.
        let wall = (now - self.last).as_secs_f32().min(2.0);
        let dt = wall.min(0.1);
        self.last = now;
        self.fps.frames += 1;
        let since = self.fps.since.elapsed().as_secs_f32();
        if since >= 0.5 {
            self.fps.fps = self.fps.frames as f32 / since;
            self.fps.frame_ms = since * 1000.0 / self.fps.frames as f32;
            self.fps.frames = 0;
            self.fps.since = now;
        }

        if crate::hub::settings_changed() {
            self.hub_settings = crate::hub::settings();
        }
        // Shout to roar (voice.rs): the page listens while it is on and the player is in
        // Shardfall with a hero (the plaza, the studios and the pavilion's rooms keep the
        // microphone closed), and what it heard is taken every frame (a shout while the player
        // can't play goes unused).
        let shouted = {
            let (hub, pref) = (self.hub_settings.as_ref(), self.prefs.shout_roar);
            let in_game = self.game_frame.as_ref().is_some_and(|g| g.hero.is_some());
            crate::voice::take_shout(crate::voice::on(hub, pref) && in_game) && crate::voice::listening(hub, pref)
        };
        // Devices.
        let extra = crate::pad_fx::read_extra();
        self.input.poll_gamepad(&extra);
        if self.input.pad.start_pressed {
            let open = !self.menu_open;
            self.set_menu(open);
        }
        // The map: D-pad left or the touchpad's press (in a menu the D-pad moves between items).
        if self.input.pad.map_pressed && !self.pad_ui_active() && self.has_map() {
            self.game_ui.map = !self.game_ui.map;
        }
        // A swipe on the touchpad turns the hero's panels, as L1 / R1 do.
        if extra.swipe != 0 && self.game_ui.any_open() && !self.menu_open {
            let ui = &mut self.game_ui;
            let now = [ui.inventory, ui.character, ui.skills, ui.tree.open].iter().position(|x| *x).unwrap_or(0) as i32;
            let next = (now + extra.swipe).rem_euclid(4);
            ui.inventory = next == 0;
            ui.character = next == 1;
            ui.skills = next == 2;
            ui.tree.open = next == 3;
        }
        self.pad_menus(dt);
        let pad = self.input.last_device == Device::Gamepad;
        self.game_ui.pad = pad;
        self.game_ui.tree.pad = pad;
        self.rig.params.yaw = (self.rig.params.yaw + self.input.pad.rotate * 90.0 * dt + 540.0).rem_euclid(360.0) - 180.0;
        if !self.pointing.any() {
            self.rig.params.distance = (self.rig.params.distance * (1.0 + self.input.pad.zoom * dt)).clamp(2.0, 120.0);
        }

        // The round hears the hub and runs every frame, whether or not the player may steer.
        let round_input = self.tick_round();
        let host = self.host.as_ref().unwrap();
        host.pump();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(b) = &self.bridge {
            // Agent tools run on the simulation thread and can change the camera, view and look.
            if let Some(l) = b.poll(host, &mut self.rig, &mut self.view, self.look_ui.look()) {
                self.look_ui.set_look(l);
            }
        }
        let ui_wants_keys = self.egui_ctx.egui_wants_keyboard_input();
        let covered = self.splash.as_ref().is_some_and(|s| s.covering());
        if !covered && self.round.is_none() && !std::mem::replace(&mut self.played, true) {
            crate::hub::playing();
        }
        let game_input = !self.menu_open && !ui_wants_keys && !covered;
        // (Time travel is the pavilion's, and for making a game, not for playing one.)
        let playing = cfg!(target_arch = "wasm32") && host.frames().1.hud.play.is_some();
        let world = self.studio_mode == StudioMode::World;
        let rewinding = game_input && self.round.is_none() && world && !playing && self.input.rewind_held();
        host.set_control(|c| c.rewinding = rewinding);

        let (prev, curr, curr_at, tick_wall) = host.frames();
        let studio_mode = curr.studio_mode();
        let studio_active = curr.studio_active();
        self.studio_navigation |= studio_active;
        let snap_camera = studio_mode != self.studio_mode
            || prev.studio_mode() != studio_mode
            || prev.live_edit_ticket != curr.live_edit_ticket;
        let game_input = game_input && !studio_active;
        let game_input = game_input && round_input;
        // A `games` game's own menu, pause and mouse (`pav_core::games::screen`).
        let own = curr.hud.screen.as_deref().filter(|_| !studio_active);
        // (In a round on 52in1 what comes after the end is the hub's: no menu of the game's own.)
        let alone = self.round.is_none();
        let (menu, pause, look) = own.map_or((false, false, false), |s| (s.menu.is_some() && alone, s.own_menu, s.mouse_look));
        self.game_menu = menu && !self.menu_open;
        self.game_menu_for = if self.game_menu { self.game_menu_for + wall } else { 0.0 };
        if pause != self.game_pause.is_some() {
            self.game_pause = pause.then_some(false);
        }
        let mouse_look = look && !menu && !self.menu_open && !covered;
        // (A finger or a pad turns the view without it.)
        let hold = mouse_look && self.input.last_device == Device::KeyboardMouse;
        if hold != self.mouse_wanted {
            self.mouse_wanted = hold;
            self.input.hold_still();
            if let Some(g) = &self.gfx {
                Self::grab(&g.window, hold);
            }
        }
        if studio_mode != self.studio_mode {
            let keep_object_redo = studio_mode == StudioMode::World && self.asset_ui.open && self.asset_ui.creation_removed();
            let keep_creature_redo =
                studio_mode == StudioMode::World && self.creature_ui.open && self.creature_ui.creation_removed();
            self.builder = ViewBuilder::new();
            if let Some(gfx) = &mut self.gfx {
                gfx.renderer.clear_particles();
            }
            self.studio_mode = studio_mode;
            self.animation_ui.open = studio_mode == StudioMode::Animation;
            self.asset_ui.open = studio_mode == StudioMode::Prop || keep_object_redo;
            self.creature_ui.open = studio_mode == StudioMode::Creature || keep_creature_redo;
        }
        if !studio_active {
            let room_before = self.hud.current.as_ref().map(|r| (r.id, std::sync::Arc::as_ptr(&r.def)));
            let quarters = curr.room.as_ref().map(|r| r.quarters).unwrap_or(0);
            self.director.update(&curr.hud, quarters, &mut self.rig);
            let room_id_before = self.hud.current.as_ref().map(|r| r.id);
            self.hud.update(&curr.room);
            if self.hud.current.as_ref().map(|r| r.id) != room_id_before {
                // Rooms can open HUD overlays (feel metrics) while you are inside.
                let wants = self.hud.current.as_ref().is_some_and(|r| r.def.overlays.iter().any(|o| o == "feel"));
                if wants && !self.feel.open {
                    self.feel.open = true;
                    self.feel.auto = true;
                } else if !wants && self.feel.auto {
                    self.feel.open = false;
                    self.feel.auto = false;
                }
                let wants = self.hud.current.as_ref().is_some_and(|r| r.def.overlays.iter().any(|o| o == "physics"));
                if wants && !self.physics.open {
                    self.physics.open = true;
                    self.physics.auto = true;
                } else if !wants && self.physics.auto {
                    self.physics.open = false;
                    self.physics.auto = false;
                }
            }
            self.feel.record(curr.tick, curr.hud.feel.speed);
            if self.hud.current.as_ref().map(|r| (r.id, std::sync::Arc::as_ptr(&r.def))) != room_before {
                // Input switching: the room's key overrides apply while inside.
                let (b, errs) = match &self.hud.current {
                    Some(r) => crate::input::Bindings::with_overrides(&r.def.keys),
                    None if curr.game.is_some() => (crate::input::Bindings::game(), Vec::new()),
                    None => (crate::input::Bindings::default(), Vec::new()),
                };
                self.input.bindings = b;
                for e in errs {
                    log::warn!("room keys: {e}");
                }
            }
            if *curr.config != self.sim_config && curr.tick > self.config_push_tick + 3 {
                // The simulation changed its configuration (room overrides): adopt it.
                self.sim_config = (*curr.config).clone();
            }
            // The camera and the look of where the player is (the same as in an agent's captures).
            let game_mode = curr.game.is_some();
            let here = pav_view::place::Here::of(&curr);
            let next = self.place.changes(&here);
            if next.any {
                if next.place && self.placed {
                    // Walking from one into the next the light changes on the way; another scene
                    // is just there.
                    if !game_mode && !self.place.in_game() {
                        self.dusk.leave(self.dusk.shown(&self.view));
                    }
                    if next.camera {
                        self.rig.blend_from_current(0.6);
                    }
                }
                self.place.update(&here, &mut self.rig.params, &mut self.view);
                self.placed = true;
            }
            self.dusk.tick(dt);
            // Entering or leaving Shardfall: its controls.
            if game_mode != self.input.game {
                self.input.game = game_mode;
                self.input.bindings = if game_mode { crate::input::Bindings::game() } else { crate::input::Bindings::default() };
            }
            self.game_frame = curr.game.clone();
            if !game_mode {
                self.game_ui.close_all();
                self.game_place = None;
            }
            // Only a descent level has a map: anywhere else the big map stays shut, so it doesn't
            // open by itself on the next level.
            if !self.has_map() {
                self.game_ui.map = false;
            }
            if let Some(g) = &curr.game {
                if self.game_place != Some(g.place) {
                    self.game_place = Some(g.place);
                    self.arrival = Some(Instant::now());
                    self.game_ui.panel = None;
                }
            }
        } else {
            self.game_frame = None;
        }
        let alpha = if self.app_settings.smoothing && !snap_camera {
            ((now - curr_at).as_secs_f32() / tick_wall.max(1e-4)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if snap_camera {
            // A submitted edit must contain its new framing as well as its new geometry.
            self.rig = CameraRig::new(self.rig.params.clone());
            self.rig.snap(curr.focus);
        }
        let far = prev.focus.distance(curr.focus) > pav_view::camera::FAR;
        let focus = if far { curr.focus } else { prev.focus.lerp(curr.focus, alpha) };
        let player = curr.player.and_then(|id| curr.objects.iter().find(|o| o.id == id));
        let feet = player.and_then(|p| p.puppet.as_ref().map(|pp| p.pos - Vec3::Y * pp.feet_offset)).unwrap_or(focus);
        let facing = player.and_then(|p| p.puppet.as_ref().map(|pp| pp.state.facing)).unwrap_or(0.0);
        // In a world another copy runs, this player's hero is ahead of it.
        let (focus, feet, facing) = match self.round.as_ref().and_then(|r| r.own_hero()) {
            Some(p) => (p.pos, p.pos - Vec3::Y * p.feet_offset, p.state.facing),
            None => (focus, feet, facing),
        };

        // Same-screen co-op: other controllers join, play and leave (never in a 52in1 round,
        // whose modes are the hub's).
        if self.round.is_none() {
            let aspect = self.gfx.as_ref().unwrap().aspect();
            let joining = self.menu_open && self.menu_page == crate::menu::Page::Together;
            let said = self.couch.frame(&self.input.extra_pads, &curr, host, &self.rig, aspect, dt, game_input, joining);
            self.input.couch_pads = self.couch.players.iter().map(|p| p.pad).collect();
            if let Some(m) = said.into_iter().last() {
                self.toast = Some((m, Instant::now()));
            }
        }
        // Game input -> the simulation thread.
        // (This player's picture: in a split screen a part of the window, at its top left.)
        let window = self.gfx.as_ref().unwrap().size();
        let part = pav_view::split::of(&curr, window)[0];
        let (w, h) = (part[2], part[3]);
        let size = Vec2::new(w as f32, h as f32);
        let over_ui = self.egui_ctx.egui_wants_pointer_input();
        let left_tap = self.input.take_mouse_tap(MouseButton::Left) && !over_ui;
        if over_ui {
            self.input.mouse_taps.clear();
        }
        let (mut held, mut pressed) = self.input.buttons();
        // Touch: the stick, the buttons and auto-attack.
        let touch_game = curr.game.as_deref().filter(|_| game_input).map(|g| (g, feet, facing));
        let rig = &self.rig;
        // (The assist is a touch screen's: on a pad or keys the player strikes.)
        let assist = self.prefs.auto_attack && self.input.last_device == Device::Touch && !self.game_ui.any_open();
        let intent = self.touch.intent(touch_game, |v| rig.relative_move(v), assist);
        if game_input {
            held |= intent.held;
            pressed |= intent.pressed;
            // A touch screen's assist in a shooter (the blaster rooms): it fires by itself at the
            // foes in reach while the thumb steers, as auto-attack does in Shardfall (Settings'
            // auto-attack); with none near it holds fire.
            let blaster = self.sim_config.bombs.weapon == pav_core::character::Weapon::Blaster;
            if self.input.last_device == Device::Touch
                && blaster
                && curr.game.is_none()
                && self.prefs.auto_attack
                && curr.hud.foe_near
            {
                held |= pav_core::input::buttons::USE;
            }
        }
        // A plaza station used this frame (interact here, or its button below).
        let mut station = None;
        if pressed & pav_core::input::buttons::INTERACT != 0 {
            if let Some(g) = &curr.game {
                if let Some(c) = self.game_ui.interact(g) {
                    host.shared.command(c);
                }
            } else if game_input {
                station = curr.hud.plaza.and_then(|p| p.near).and_then(|i| pav_core::plaza::STATIONS.get(i)).map(|s| s.key);
            }
        }
        // Walking into the rift is going through it.
        let in_rift = curr.hud.plaza.is_some_and(|p| p.through);
        if in_rift && !self.in_rift && game_input {
            station = Some(pav_core::plaza::STATIONS[0].key);
        }
        self.in_rift = in_rift;
        if pressed != 0 && self.input.last_device == Device::Gamepad {
            // Gamepad presses are timed from when they were polled (gilrs queues them).
            self.latency.press();
        }
        let room_id = self.hud.current.as_ref().map(|r| r.id);
        let left = self.input.mouse.contains(&MouseButton::Left) && !over_ui;
        if left_tap && !self.editor.on && game_input {
            pressed |= pav_core::input::buttons::PRIMARY;
        }
        if !studio_active && self.editor.update(host, &self.rig, self.input.cursor, size, left, left_tap, room_id) {
            held &= !pav_core::input::buttons::PRIMARY;
            pressed &= !pav_core::input::buttons::PRIMARY;
        }
        // What a game's own screen offers to take: by the mouse, a finger, the pad or a key.
        let offers = own.filter(|s| game_input && !self.menu_open && !(s.menu.is_some() && alone));
        let (mut taken, mut over) = (0, 0);
        let points = offers.is_some_and(|s| s.points);
        if own.is_none() && self.pointing.any() {
            self.pointing = Default::default();
        }
        if let Some(s) = offers {
            use pav_core::input::buttons as b;
            use pav_ui::pointing::Hit;
            let (q, device) = (&mut self.pointing, self.input.last_device);
            let cursor = egui::pos2(self.input.cursor.x, self.input.cursor.y) / self.egui_ctx.pixels_per_point();
            let mut hit = None;
            if left_tap {
                hit = q.press(cursor, false);
                self.on_button = hit.is_some();
            }
            // (Gone down on a button, the mouse isn't held over the world behind it.)
            self.on_button &= left_tap || self.input.mouse.contains(&MouseButton::Left);
            if self.on_button {
                (held, pressed) = (held & !b::PRIMARY, pressed & !b::PRIMARY);
            }
            if let Some(at) = intent.tap_at {
                hit = q.press(at, true);
                if hit.is_none() && points {
                    self.tapped = Some(at);
                    (held, pressed) = (held | b::PRIMARY, pressed | b::PRIMARY);
                }
            }
            if let Some((h, bits)) = q.by_key(s, pressed, |name| self.input.typed(name)) {
                hit = Some(h);
                (held, pressed) = (held & !bits, pressed & !bits);
            }
            if points && device != Device::Touch {
                if q.steer((self.input.pad.dpad + self.input.move_axis()).clamp_length_max(1.0), dt)
                    && let Some(a) = &self.audio
                {
                    a.play("tick.move", Default::default());
                }
                // Cross (Space, once the keys went anywhere) takes what it is on. (The D-pad is the way there.)
                if hit.is_none() && pressed & b::JUMP != 0 && q.led(device) {
                    hit = q.take();
                    (held, pressed) = (held & !b::JUMP, pressed & !b::JUMP);
                }
                if self.input.pad.dpad != Vec2::ZERO {
                    (held, pressed) = (held & !b::INTERACT, pressed & !b::INTERACT);
                }
            }
            let sound = match hit {
                Some(Hit::Take(id)) => {
                    taken = id;
                    "tick.take"
                }
                Some(Hit::Shut) => "tick.back",
                None => "",
            };
            if let Some(a) = self.audio.as_ref().filter(|_| !sound.is_empty()) {
                a.play(sound, Default::default());
            }
            over = match device {
                _ if points && q.led(device) => q.on(),
                Device::KeyboardMouse => q.over(cursor),
                _ => 0,
            };
        }
        // A shout presses War Cry's button for a frame, when it is on the bar and ready; "Roar!"
        // once it goes off.
        let hero = curr.game.as_ref().and_then(|g| g.hero.as_ref());
        let (roar, roared) = self.roar.step(shouted && game_input, hero, dt);
        pressed |= roar;
        if roared {
            crate::voice::roared();
            self.toast = Some((pav_core::t!("hud.roar"), Instant::now()));
        }
        // A DualSense in 52in1 with Motion aim on: the gyro is read every frame (while the game
        // reads it the hub leaves the right stick alone), and its turns add to the pad's aim.
        let motion = crate::motion::on(self.hub_settings.as_ref(), self.prefs.motion_aim);
        let gyro = if motion { crate::motion::read_gyro_y() } else { 0.0 };
        let aim = match self.input.last_device {
            Device::KeyboardMouse => self.rig.ground_point(self.input.cursor, size, feet.y),
            Device::Gamepad => {
                let r = self.input.pad.right;
                let mut aim = if r.length() > 0.2 {
                    let d = self.rig.relative_move(r);
                    feet + Vec3::new(d.x, 0.0, d.y) * self.sim_config.bombs.throw_range * r.length().min(1.0)
                } else {
                    feet + Vec3::new(facing.sin(), 0.0, facing.cos()) * 4.0
                };
                if !motion {
                    self.motion_aim.reset();
                } else if game_input {
                    let stick = (r.length() > 0.2).then(|| {
                        let d = self.rig.relative_move(r);
                        d.x.atan2(d.y)
                    });
                    use pav_core::input::buttons as b;
                    let skills = b::PRIMARY | b::SECONDARY | b::SKILL3 | b::SKILL4 | b::SKILL5 | b::SKILL6 | b::USE;
                    let f = crate::motion::Frame {
                        stick,
                        facing,
                        turn: crate::motion::turn(gyro, wall, self.prefs.motion_sensitivity.factor()),
                        turning: gyro.abs() >= crate::motion::STILL,
                        busy: held & skills != 0,
                        secs: wall,
                    };
                    if let Some(yaw) = self.motion_aim.step(f) {
                        // Motion turns the aim; it reaches as far as it would have.
                        let reach = Vec3::new(aim.x - feet.x, 0.0, aim.z - feet.z).length();
                        aim = feet + Vec3::new(yaw.sin(), 0.0, yaw.cos()) * reach;
                    }
                }
                Some(aim)
            }
            Device::Touch => intent.aim.or(Some(feet + Vec3::new(facing.sin(), 0.0, facing.cos()) * 4.0)),
        };
        if self.input.last_device != Device::Gamepad {
            self.motion_aim.reset();
        }
        // Who only points aims where they point: the last tap, or the spot the pad is on.
        let ppp = self.egui_ctx.pixels_per_point();
        let tapped = self.tapped.map(|at| Vec2::new(at.x, at.y) * ppp).filter(|_| self.input.last_device == Device::Touch);
        let aim = match self.input.last_device {
            Device::Touch if points => tapped.and_then(|at| self.rig.ground_point(at, size, feet.y)),
            d if points && self.pointing.led(d) => self.pointing.ground(self.pointing.on()),
            _ => aim,
        };
        {
            let mut i = host.shared.input.lock().unwrap();
            let waits = *i;
            if game_input {
                let mut axis = (self.input.move_axis() + intent.move_axis).clamp_length_max(1.0);
                // A touch screen's assist at the wheel: steering is enough, the car keeps its
                // throttle full (and its gearbox shifts by itself, as on every device).
                if self.input.last_device == Device::Touch && driving_car(&curr) && axis.length() > 0.15 {
                    axis = axis.normalize();
                }
                i.move_dir = match intent.move_world {
                    // Auto-attack stepping in to a foe (only while the stick is still).
                    Some(m) if axis == Vec2::ZERO => m,
                    _ => self.rig.relative_move(axis),
                };
                i.held = held;
                // At the wheel on a pad, the triggers are the pedals: R2 the throttle as far as
                // it is pulled (the stick steers, or straight on), L2 the brake. The stick alone
                // still drives as before.
                if let Some(fwd) = car_forward(&curr).filter(|_| self.input.last_device == Device::Gamepad) {
                    let pad = &self.input.pad;
                    // (Past the car's own dead zone, 0.1, and never less than the stick asks: a
                    // finger resting on R2 doesn't hold back a pushed stick.)
                    if pad.r2 > 0.1 {
                        let dir = if axis.length() > 0.2 { self.rig.relative_move(axis).normalize_or(fwd) } else { fwd };
                        i.move_dir = dir * pad.r2.max(axis.length()).min(1.0);
                    }
                    if pad.l2 > 0.3 {
                        i.held |= pav_core::input::buttons::CROUCH;
                    }
                    // (R2 and L2 are the bomb and slow walk on foot: not at the wheel.)
                    i.held &= !(pav_core::input::buttons::USE | pav_core::input::buttons::FOCUS);
                }
                i.pressed = pressed;
                i.aim = aim;
                let pad = &self.input.pad;
                i.raw.left = axis;
                i.raw.right = pad.right;
                i.raw.triggers = Vec2::new(pad.l2, pad.r2);
                i.raw.look += self.input.look(mouse_look, dt) + intent.look;
                let at = tapped.unwrap_or(self.input.cursor) / size.max(Vec2::ONE) * 2.0 - 1.0;
                i.raw.pointer = Vec2::new(at.x, -at.y);
                i.raw.over = over;
                if taken != 0 {
                    i.raw.taken = taken;
                }
                i.raw.menu |= self.game_pause.as_mut().is_some_and(std::mem::take);
                // (Frames come faster than ticks: what was pressed in the last one is still to be done, as it was meant.)
                i.as_meant_by(&waits);
                i.pressed |= waits.pressed;
                if let Some(t) = self.latency.pending.take() {
                    host.shared.input_stamp.lock().unwrap().get_or_insert(t);
                }
            } else {
                *i = InputFrame::default();
            }
            if let Some((choice, turn)) = self.game_choice.take() {
                (i.raw.choice, i.raw.turn) = (choice, turn);
            }
        }

        if self.splash.is_some() && self.opening.is_none() && curr.hud.plaza.is_some() && !self.opened {
            // Opening on the plaza: the camera waits low before the rift under the title.
            self.opened = true;
            let shot = curr.scenery.as_ref().and_then(|s| s.def.game.get("opening")).cloned();
            if let Some(shot) = shot.and_then(|t| t.try_into().ok()) {
                self.opening = Some(self.rig.params.clone());
                pav_core::params::apply_map(&mut self.rig.params, &shot);
                self.rig.snap(focus);
            }
        }
        if let Some(splash) = self.splash.as_mut().filter(|s| s.covering())
            && (pressed != 0 || self.input.move_axis() != Vec2::ZERO)
        {
            // (A pad's buttons and stick; keys, clicks and taps end it as they arrive.)
            splash.skip();
        }
        if !self.splash.as_ref().is_some_and(|s| s.covering())
            && let Some(play) = self.opening.take()
        {
            // Play begins: up to where it is played from. (Frames too slow to show a glide, on a
            // software GPU, cut straight there.)
            if wall < 0.2 {
                self.rig.blend_from_current(1.5);
            }
            self.rig.params = play;
        }
        if self.splash.as_ref().is_some_and(|s| s.done()) {
            self.splash = None;
        }
        // Same-screen co-op keeps the whole party in view.
        let focus = match self.round.is_none() && !studio_active {
            true => self.couch.camera(&curr, focus, &mut self.rig, self.gfx.as_ref().unwrap().aspect(), dt),
            false => focus,
        };
        self.rig.update(focus, dt);
        self.rig.own = pav_view::split::own_camera(&prev, &curr, alpha).filter(|_| !studio_active);
        self.couch.beside.follow(&self.rig, &prev, &curr, alpha, Some(dt));
        self.builder.now = self.started.elapsed().as_secs_f64();
        self.builder.still = !self.prefs.shake;
        let events: Vec<_> = std::mem::take(&mut *host.shared.events.lock().unwrap());
        // (What happens while a check has the bot run on is no one's to see or hear.)
        let events = if studio_active || self.bot_left.is_some() { Vec::new() } else { events };
        self.builder.add_events(&events);
        match &curr.game {
            Some(g) if self.keeper.due(g, self.started.elapsed().as_secs_f64()) => {
                host.exec(|sim| crate::save::save_from(sim));
            }
            Some(_) => {}
            None => self.keeper = Default::default(),
        }
        // (What a `games` game keeps is compared, and written when it is another. What there was no room
        // for is tried again, whatever is being played.)
        let behind = crate::save::behind();
        if (curr.game.is_none() || behind) && self.kept_at.elapsed().as_secs_f32() > 1.0 {
            self.kept_at = Instant::now();
            host.exec(|sim| crate::save::save_from(sim));
        }
        let unsaved = crate::save::failing();
        if unsaved && !self.unsaved {
            self.toast = Some((pav_core::t!("menu.unsaved"), Instant::now()));
        }
        self.unsaved = unsaved;
        if let Some(a) = &self.audio {
            if self.bank_of != curr.hud.play {
                self.bank_of = curr.hud.play;
                a.bank(std::sync::Arc::new(pav_audio::Bank::of(self.bank_of)));
            }
            let (_, right) = self.rig.ground_axes();
            let l = pav_audio::Listener { pos: self.rig.target, right };
            for e in &events {
                if matches!(e, pav_core::SimEvent::Step { .. }) && !self.audio_settings.footsteps {
                    continue;
                }
                a.play_event(e, &l);
            }
            self.hear(a, &curr, studio_active);
        }
        // The controller's extras: rumble, the light bar, R2's feel.
        {
            let menus = self.menu_open || self.pad_ui_active();
            let hub = self.hub_settings.as_ref();
            let speaker = if crate::pad_fx::speaker_on(hub, self.prefs.pad_speaker) {
                self.prefs.effects * hub.map_or(1.0, |h| h.effects.clamp(0.0, 1.0))
            } else {
                0.0
            };
            let now = crate::pad_fx::Now {
                game: curr.game.as_deref(),
                events: &events,
                hero: curr.game.is_some().then_some(feet),
                pad: self.input.last_device == Device::Gamepad,
                vibration: self.prefs.vibration,
                hub: self.hub_settings.as_ref(),
                menus,
                gear: curr.hud.drive.map(|d| d.gear),
                dt,
                speaker,
            };
            self.pad_fx.update(now, self.input.gilrs.as_mut());
            if self.round.as_ref().is_some_and(|r| r.ended()) {
                // The round is over: the light bar and the trigger go back to the hub.
                self.pad_fx.release();
            }
        }
        // The look layer (Look & Filters) over the scene's own settings.
        let mut view = self.dusk.shown(&self.view);
        self.look_ui.apply(&mut view);
        // A round on a software GPU (the hub's test runs up to four copies on SwiftShader): the
        // lightest drawing, so every copy keeps up with the round. Real GPUs draw as chosen.
        let software = self.round.is_some()
            && self.gfx.as_ref().is_some_and(|g| g.adapter.get_info().device_type == pav_render::wgpu::DeviceType::Cpu);
        let quality = if software { crate::quality::Quality::Low } else { self.prefs.quality };
        let plan = self.scaler.update(quality, self.touch_screen, wall * 1000.0, window);
        plan.effects.trim(&mut view);
        // A low camera zoomed far out comes in to stay inside the fog (and the loaded world).
        self.rig.max_reach = view.camera_reach();
        // A round's other players' ghosts, and this player's hero where it is ahead of the world.
        if let Some(r) = &self.round {
            self.builder.extra = r.extra_objects(&curr);
            r.say_drawn(&prev, &curr, alpha);
        }
        let mut scene = self.builder.build(&prev, &curr, alpha, &self.rig, w as f32 / h.max(1) as f32, &view, focus);
        // Arriving somewhere new: the screen opens with the chosen transition, on the player.
        if let Some(t0) = self.arrival {
            let t = t0.elapsed().as_secs_f32() / view.filter.transition_time.max(0.05);
            match view.filter.transition.kind() {
                Some(kind) if t < 1.0 => {
                    scene.filter.transition = 1.0 - t * t * (3.0 - 2.0 * t);
                    scene.filter.transition_kind = kind;
                    scene.filter.transition_center = pav_view::build::screen_uv(&scene.camera, feet + Vec3::Y * 0.9);
                }
                _ => self.arrival = None,
            }
        }
        if !studio_active {
            self.editor.draw_preview(&mut scene);
        }
        if let Some(a) = intent.aiming.filter(|_| game_input) {
            // A skill aimed by hand: a ring where it lands and dots on the way there.
            let mark = |at: Vec3, s: f32, color: Vec3| MeshInstance {
                mesh: MeshKey::Cylinder,
                transform: Mat4::from_scale_rotation_translation(Vec3::new(s, 0.02, s), Quat::IDENTITY, at + Vec3::Y * 0.04),
                color,
                emissive: 0.6,
                style: Style::Unlit,
                flags: rflags::NO_SHADOW | rflags::NO_CUT,
                group: 0,
                material: 0,
                ext: Vec3::ZERO,
            };
            let a = Vec3::new(a.x, feet.y, a.z);
            scene.meshes.push(mark(a, 0.9, Vec3::new(1.0, 0.78, 0.4)));
            let n = ((a - feet).length() / 0.8) as usize;
            for k in 1..n {
                scene.meshes.push(mark(feet.lerp(a, k as f32 / n as f32), 0.14, Vec3::new(1.0, 0.9, 0.7)));
            }
        }
        let bombs = self.sim_config.bombs.weapon == pav_core::character::Weapon::Bombs && curr.hud.play.is_none();
        if self.app_settings.aim_marker && bombs && game_input && curr.player.is_some() && !self.editor.on && curr.game.is_none()
        {
            if let Some(a) = aim {
                let d = Vec2::new(a.x - feet.x, a.z - feet.z);
                let a = if d.length() > self.sim_config.bombs.throw_range {
                    let d = d.normalize() * self.sim_config.bombs.throw_range;
                    Vec3::new(feet.x + d.x, a.y, feet.z + d.y)
                } else {
                    a
                };
                scene.meshes.push(MeshInstance {
                    mesh: MeshKey::Cylinder,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::new(0.5, 0.02, 0.5),
                        Quat::IDENTITY,
                        a + Vec3::Y * 0.03,
                    ),
                    color: Vec3::new(1.0, 0.95, 0.7),
                    emissive: 0.0,
                    style: Style::Unlit,
                    flags: rflags::NO_SHADOW | rflags::NO_CUT,
                    group: 0,
                    material: 0,
                    ext: Vec3::ZERO,
                });
            }
        }
        let mut scenes = vec![(scene, part)];
        scenes.extend(self.couch.beside.build(&mut self.builder, &prev, &curr, alpha, window, &view));

        // UI.
        let stats = *host.shared.stats.lock().unwrap();
        let mut ctl = host.control();
        let ctl_before = ctl;
        let crash = host.shared.crashed.lock().unwrap().clone();
        self.panel.record_timing(dt * 1000.0, stats.tick_ms);
        let gfx = self.gfx.as_mut().unwrap();
        let (mut render_scale, mut lights) = (plan.scale, plan.shadow_lights);
        if software {
            let pixels = (gfx.size().0 as f32 * gfx.size().1 as f32).max(1.0);
            render_scale = render_scale.min((0.12e6 / pixels).sqrt()).max(0.2);
            lights = 0;
        }
        gfx.renderer.render_scale = render_scale;
        gfx.renderer.max_shadow_lights = lights;
        let info = ui::OverlayInfo {
            fps: self.fps.fps,
            frame_ms: self.fps.frame_ms,
            tps: stats.tps,
            tick_ms: stats.tick_ms,
            tick: stats.tick,
            entities: stats.entities,
            gpu_errors: gfx.gpu_errors.load(std::sync::atomic::Ordering::Relaxed),
            adapter: &gfx.adapter_name,
            crash: crash.clone(),
            paused: ctl.paused,
            speed: ctl.speed,
            rewinding,
            render_scale,
        };
        if let Some(t) = self.boot_done_at {
            if t.elapsed().as_secs_f32() > 10.0 && self.show_boot {
                self.show_boot = false;
                self.boot_done_at = None;
            }
        }
        let toast = self.toast.as_ref().filter(|(_, t)| t.elapsed().as_secs_f32() < 3.0).map(|(m, _)| m.clone());
        // (A game of the hook owns its screen: nothing of the pavilion's goes over it.)
        let hook = curr.hud.play.is_some();
        let home = self.settings.scene.split('/').next().unwrap_or_default();
        let guest = self.round.is_none() && pav_core::games::find(home).is_none();
        let card_visible = !studio_active && !hook && self.hud.card_visible();
        // (Not in a 52in1 round: the hub's card has said how to play, and a moment's fresh page
        // lasts about as long as the guide would, covering the life orb throughout.)
        let guide_visible = !studio_active && !hook && self.app_settings.show_guide && self.round.is_none() && !card_visible;
        let device = self.input.last_device;
        let touch_ui = device == Device::Touch;
        pav_ui::controls::set_current(device, self.prefs.pad_style);
        // Ten feet from a TV: the UI grows with the screen (the studios keep a desk's size).
        let studio_open = studio_active || self.animation_ui.open || self.asset_ui.open || self.creature_ui.open;
        let points = [window.0, window.1].map(|v| v as f32 / gfx.window.scale_factor() as f32);
        let zoom = if studio_open { 1.0 } else { pav_ui::ten_foot_zoom(points, self.prefs.ui_size, touch_ui) };
        if (zoom - self.ui_zoom).abs() > 0.005 {
            self.ui_zoom = zoom;
            self.egui_ctx.set_zoom_factor(zoom);
        }
        if (touch_ui, studio_open) != self.touch_styled {
            self.touch_styled = (touch_ui, studio_open);
            pav_ui::game_style(&self.egui_ctx, touch_ui, studio_open);
        }
        self.game_ui.touch = touch_ui;
        self.game_ui.tree.touch = touch_ui;
        self.touch.swipes.begin_frame();
        let touch = &mut self.touch;
        let auto_attack = self.prefs.auto_attack;
        let hints = !self.prefs.tips_seen;
        let mut prefs = self.prefs.clone();
        let portal = self.game_frame.as_ref().is_some_and(|g| g.place != pav_core::arpg::Place::Town);
        let state = self.egui_state.as_mut().unwrap();
        let mut raw = state.take(&gfx.window);
        raw.events.append(&mut self.pad_events);
        // A pad in use is the player at this window, whether or not the system (or the page
        // around 52in1's frame) gave it keyboard focus: a slider the D-pad moves needs egui to
        // count the window as focused.
        if self.input.last_device == Device::Gamepad {
            raw.focused = true;
        }
        let padnav = &self.padnav;
        let mut others = std::mem::take(&mut self.couch.pointings);
        let couch = &self.couch;
        let couch_allowed = self.round.is_none() && !self.menu_open;
        let pad_style = self.prefs.pad_style;
        let mut menu_page = self.menu_page;
        let mut keys_first = self.input.keys_first;
        if !self.menu_open {
            self.hardness_asked = None;
        }
        let asked = self.hardness_asked;
        let seats = crate::couch::seats(&curr);
        let pads = !touch_ui || self.couch.active() || !self.couch.waiting.is_empty();
        let sociable = self.round.is_none() && pads && (!hook || seats > 1);
        let in_hub = self.hub_settings.is_some();
        let hub_settings = self.hub_settings.as_ref();
        let mut show_boot = self.show_boot;
        let menu_open = self.menu_open;
        let scene_name = self.scene_name.clone();
        let mut menu_action = None;
        let mut panel_actions = Vec::new();
        let mut teleport = None;
        let mut save_room = false;
        let room_name = self.hud.current.as_ref().map(|r| r.key.clone());
        let editor = &mut self.editor;
        let hud = &mut self.hud;
        let config_before = self.sim_config.clone();
        let app_before = self.app_settings.clone();
        let panel = &mut self.panel;
        let view_proj = self.rig.view_proj(w as f32 / h.max(1) as f32);
        let views = self.couch.beside.views(&curr, window);
        let beside: Vec<_> = (curr.beside.iter().zip(views))
            .map(|((seat, f), (vp, part))| pav_ui::screen::Beside { seat: *seat, hud: &f.hud, vp, part })
            .collect();
        let mut root = Root {
            sim: &mut self.sim_config,
            camera: &mut self.rig.params,
            view: &mut self.view,
            app: &mut self.app_settings,
            audio: &mut self.audio_settings,
        };
        let show_stats = root.app.show_stats;
        let feel = &mut self.feel;
        let physics = &mut self.physics;
        let latency = &self.latency;
        let hud_ctx = HudCtx { hud: &curr.hud, tick: curr.tick, dt: curr.dt };
        let game_frame = curr.game.clone();
        let game_ui = &mut self.game_ui;
        let look_ui = &mut self.look_ui;
        let animation_ui = &mut self.animation_ui;
        let asset_ui = &mut self.asset_ui;
        let creature_ui = &mut self.creature_ui;
        let studio_navigation = self.studio_navigation;
        let mut creature_commands = Vec::new();
        let mut animation_commands = Vec::new();
        let mut asset_commands = Vec::new();
        let mut studio_target = None;
        #[cfg(not(target_arch = "wasm32"))]
        let animation_bridge = self.bridge.as_ref().map(|b| b.addr.as_str());
        #[cfg(target_arch = "wasm32")]
        let animation_bridge: Option<&str> = None;
        #[cfg(not(target_arch = "wasm32"))]
        let creature_feedback =
            self.bridge.as_ref().and_then(|bridge| bridge.feedback.lock().ok().map(|feedback| feedback.status(None)));
        #[cfg(target_arch = "wasm32")]
        let creature_feedback: Option<serde_json::Value> = None;
        let mut look_msg = None;
        let guide = &mut self.guide;
        let mut guide_out = Vec::new();
        let mut game_cmds = Vec::new();
        let mut game_choice = None;
        let cursor = self.input.cursor;
        let pointing = &mut self.pointing;
        // The plaza: its names, welcome and the card of the station the player is at; the rift
        // offers the saved hero, and the trials' hourglass knows the best run (read once a visit).
        if curr.hud.plaza.is_none() {
            self.plaza_saved = None;
        }
        let (hero, best_run) = match &curr.hud.plaza {
            None => (None, 0),
            Some(_) => {
                let read = || {
                    let hero = match crate::save::load() {
                        crate::save::Saved::Hero(h, _) => Some((h.name.clone(), h.level)),
                        _ => None,
                    };
                    (hero, crate::save::best().run)
                };
                self.plaza_saved.get_or_insert_with(read).clone()
            }
        };
        let plaza_covered =
            menu_open || studio_active || animation_ui.open || asset_ui.open || creature_ui.open || self.language_open;
        let plaza_view = curr.hud.plaza.map(|hud| pav_ui::plaza::View {
            hud,
            device,
            hero: hero.clone(),
            best_run,
            covered: plaza_covered,
            title: self.splash.as_ref().is_some_and(|s| s.covering()),
        });
        let language_open = &mut self.language_open;
        let languages = pav_ui::plaza::Languages {
            choices: if *language_open && crate::lang::menu_shown() { pav_core::lines::available() } else { Vec::new() },
            current: pav_core::lines::language(),
        };
        let mut language_pick = None;
        let title_up = self.splash.as_ref().is_some_and(|s| s.covering());
        let splash = &mut self.splash;
        let round = &self.round;
        let out = self.egui_ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            if let Some(c) = &info.crash {
                ui::crash_banner(ui, c);
            }
            if let Some(sp) = splash.as_mut() {
                sp.ui(&ctx, wall, device);
            }
            panel_actions = panel.ui(ui, &mut root, &mut ctl, &stats);
            let free = ui.available_rect_before_wrap();
            ui::boot_panel(&ctx, &mut show_boot);
            if show_stats {
                ui::stats_panel(&ctx, &info, free, touch_ui);
            }
            if guide_visible && !menu_open && !touch_ui {
                ui::guide_panel(&ctx, device, game_frame.is_some(), pad_style);
            }
            if let Some(g) = &game_frame {
                let proj = crate::arpg_ui::Projector { vp: view_proj, size: ctx.content_rect().size() };
                let panels = game_ui.panels(&ctx);
                crate::arpg_ui::hud(&ctx, g, &proj, device, game_ui.map, &mut touch.swipes, &panels);
                if !menu_open {
                    game_cmds = game_ui.ui(&ctx, g, &proj);
                }
            }
            if crate::couch::seats(&curr) > 1 {
                let proj = crate::arpg_ui::Projector { vp: view_proj, size: ctx.content_rect().size() };
                couch.hud(&ctx, &curr, &proj, pad_style, couch_allowed, touch_ui);
            }
            if let Some(v) = &plaza_view {
                let proj = crate::arpg_ui::Projector { vp: view_proj, size: ctx.content_rect().size() };
                if let Some(key) = pav_ui::plaza::draw(&ctx, v, &proj) {
                    station = Some(key);
                }
            }
            if *language_open {
                language_pick = pav_ui::plaza::language_window(&ctx, language_open, &languages);
            }
            if touch_ui {
                let map_hidden = touch.swipes.is_gone(egui::Id::new("minimap"), 0);
                let covered = menu_open || game_ui.any_open() || look_ui.open || guide.station || guide.field;
                let points = game_frame.as_ref().and_then(|g| g.inv.as_ref()).map(|i| i.points).unwrap_or(0);
                let game = game_frame.as_deref();
                // (Nothing over the title: a tap anywhere begins.)
                if !title_up {
                    let own = pav_ui::touch::hook_buttons(hud_ctx.hud);
                    let look = mouse_look;
                    let find = game.and_then(|g| game_ui.on_offer(g));
                    let points_only = hud_ctx.hud.screen.as_ref().is_some_and(|s| s.points);
                    let view = crate::touch::View {
                        game,
                        auto_attack,
                        map_hidden,
                        points,
                        find,
                        covered,
                        hints,
                        own,
                        look,
                        points_only,
                    };
                    touch.draw(&ctx, &view);
                }
            }
            if card_visible && !menu_open && hud.card(&ctx, device) {
                guide.station = true;
            }
            if !menu_open && !hook {
                crate::guide_ui::pad_note(&ctx, hud_ctx.hud, hud_ctx.tick, hud_ctx.dt, touch_ui.then_some(&mut touch.swipes));
            }
            pav_ui::course::course_hud(&ctx, hud_ctx.hud, &beside, hud_ctx.tick, hud_ctx.dt);
            pav_ui::game_lines(&ctx, hud_ctx.hud);
            let own = pav_ui::screen::Part::first(&ctx, &beside);
            pav_ui::screen::prompts(&ctx, &own, &hud_ctx.hud.prompts);
            if let Some(s) = hud_ctx.hud.screen.as_ref().filter(|_| !menu_open) {
                let ppp = ctx.pixels_per_point();
                let mouse = (device == crate::input::Device::KeyboardMouse).then(|| egui::pos2(cursor.x, cursor.y) / ppp);
                let (proj, menu) = (own.projector(view_proj), s.menu.as_ref().filter(|_| round.is_none()));
                game_choice = pav_ui::screen::draw(&ctx, &own, s, menu, &proj, pointing, mouse).or(game_choice);
                if beside.is_empty() {
                    pav_ui::screen::marks(&ctx, &own, s, pointing, &mut others, crate::round::seat_color);
                }
                pav_ui::screen::draw_beside(&ctx, &beside, &mut others);
            }
            if let Some(d) = hud_ctx.hud.drive.as_ref().filter(|_| !menu_open) {
                pav_ui::drive::gear(&ctx, d, touch_ui);
            }
            if let Some(r) = round {
                r.overlay(&ctx, &curr, view_proj);
            }
            // The pad's place in a menu: a ring round the item, over everything.
            padnav.draw(&ctx, ctx.input(|i| i.time));
            physics.ui(&ctx, &hud_ctx, stats.tps, stats.tick_ms);
            crate::hud::hit_flash(&ctx, hud_ctx.hud.invuln);
            feel.ui(
                &ctx,
                &hud_ctx,
                latency,
                FeelSettings {
                    model: &mut root.sim.movement.model,
                    tick_rate: &mut root.sim.tick_rate,
                    vsync: &mut root.app.vsync,
                    smoothing: &mut root.app.smoothing,
                },
            );
            teleport = hud.teleport_menu(&ctx);
            hud.error_panel(&ctx);
            if !studio_active {
                save_room = editor.ui(&ctx, room_name.as_deref());
            }
            look_msg = look_ui.window(&ctx, root.view);
            if studio_navigation || studio_active || animation_ui.open || asset_ui.open || creature_ui.open {
                egui::Window::new("Studio workspace")
                    .id(egui::Id::new("studio_navigation"))
                    .title_bar(false)
                    .resizable(false)
                    .fixed_pos([16.0, 8.0])
                    .show(&ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong("SHARDFALL STUDIO");
                            for (mode, label) in [
                                (StudioMode::Animation, "Animations"),
                                (StudioMode::Prop, "Objects"),
                                (StudioMode::Creature, "Creatures"),
                                (StudioMode::World, "Game"),
                            ] {
                                let panel_open = animation_ui.open || asset_ui.open || creature_ui.open;
                                let reopen = match mode {
                                    StudioMode::World => panel_open,
                                    StudioMode::Animation => !animation_ui.open,
                                    StudioMode::Prop => !asset_ui.open,
                                    StudioMode::Creature => !creature_ui.open,
                                };
                                if ui.selectable_label(studio_mode == mode, label).clicked() && (studio_mode != mode || reopen) {
                                    studio_target = Some(mode);
                                }
                            }
                        });
                    });
            }
            if matches!(studio_mode, StudioMode::Animation | StudioMode::World) {
                animation_commands = animation_ui.window(&ctx, curr.animation_preview.as_ref(), animation_bridge);
            }
            if matches!(studio_mode, StudioMode::Prop | StudioMode::World) {
                asset_commands = asset_ui.window(&ctx, &curr, animation_bridge);
            }
            if matches!(studio_mode, StudioMode::Creature | StudioMode::World) {
                creature_commands = creature_ui.window(&ctx, &curr, animation_bridge, creature_feedback.as_ref());
            }
            let here = hud.current.clone();
            guide_out.extend(guide.station(&ctx, here.as_ref(), &mut root));
            guide_out.extend(guide.field_guide(&ctx, &hud.entries));
            if menu_open {
                let hero = game_frame.as_ref().filter(|g| g.trial.is_none()).and_then(|g| g.hero.as_ref());
                let hardness = hero.map(|h| asked.unwrap_or(h.hardness));
                // (A trial's hero is the trial's: nobody starts anew there.)
                let own = game_frame.as_ref().filter(|g| g.trial.is_none());
                let hero = own.and_then(|g| g.hero.as_ref()).map(|h| Some((h.name.clone(), h.level)));
                let hero = if crate::save::unreadable() { Some(None) } else { hero };
                let m = crate::menu::Menu {
                    page: &mut menu_page,
                    prefs: &mut prefs,
                    show_fps: &mut root.app.show_stats,
                    game: game_frame.is_some(),
                    hardness,
                    portal,
                    scale: render_scale,
                    device,
                    scene: &scene_name,
                    hook: hook.then_some(&hud_ctx.hud.prompts[..]),
                    guest,
                    together: sociable.then(|| crate::menu::Together {
                        most: seats,
                        players: couch.players.iter().map(|p| p.seat).collect(),
                        waiting: couch.waiting.len(),
                        keys: &mut keys_first,
                    }),
                    hero,
                    in_hub,
                    hub: hub_settings,
                };
                menu_action = crate::menu::menu(&ctx, m);
            }
            if let Some(t) = &toast {
                if touch_ui {
                    ui::toast_touch(&ctx, t, &mut touch.swipes);
                } else {
                    ui::toast(&ctx, t);
                }
            }
            if !touch_ui && !menu_open {
                if !title_up {
                    let hints = pav_ui::hints::prompts(device, game_frame.as_deref(), hud_ctx.hud, round.is_some());
                    pav_ui::hints::bar(&ctx, &hints, pad_style, hook || game_frame.is_some());
                }
            }
        });
        self.menu_page = menu_page;
        if keys_first != self.input.keys_first {
            self.input.keys_first = keys_first;
            self.input.last_device = if keys_first { Device::KeyboardMouse } else { self.input.last_device };
            if let Some(host) = self.host.as_ref().filter(|_| !keys_first) {
                self.couch.give_up_one(host);
            }
        }
        self.couch.pointings = others;
        self.game_choice = self.game_choice.take().or(game_choice);
        if prefs != self.prefs {
            self.prefs = prefs;
            crate::save::save_prefs(&self.prefs);
        }
        // The map: a tap on the minimap opens the big one; a tap or a swipe closes that.
        let sw = &mut self.touch.swipes;
        if sw.take_tap(egui::Id::new("minimap")) {
            self.game_ui.map = true;
        }
        let big = egui::Id::new("big_map");
        if sw.take_tap(big) || sw.is_gone(big, 0) {
            self.game_ui.map = false;
            sw.restore(big);
        }
        if !self.prefs.tips_seen && self.touch.moved && self.touch.cast {
            self.prefs.tips_seen = true;
            crate::save::save_prefs(&self.prefs);
        }
        self.show_boot = show_boot;
        for a in guide_out {
            match a {
                crate::guide_ui::GuideAction::Go(key) => teleport = Some(crate::rooms::TeleportTarget::Room(key)),
                crate::guide_ui::GuideAction::Toast(m) => self.toast = Some((m, Instant::now())),
            }
        }
        if let Some(m) = look_msg {
            self.toast = Some((m, Instant::now()));
        }
        self.look_ui.save_if_dirty(false);
        for c in game_cmds {
            host.shared.command(c);
        }
        if ctl.paused != ctl_before.paused
            || ctl.speed != ctl_before.speed
            || ctl.step_requests != ctl_before.step_requests
            || ctl.rewind_speed != ctl_before.rewind_speed
        {
            let c = ctl;
            host.set_control(|x| {
                x.paused = c.paused;
                x.speed = c.speed;
                x.step_requests = c.step_requests;
                x.rewind_speed = c.rewind_speed;
            });
        }
        if self.sim_config != config_before {
            let cfg = self.sim_config.clone();
            host.exec(move |sim| sim.config = cfg);
            self.config_push_tick = stats.tick.max(curr.tick);
        }
        if self.app_settings.vsync != app_before.vsync {
            gfx.set_vsync(self.app_settings.vsync);
        }
        let clicked = |e: &egui::output::OutputEvent| matches!(e, egui::output::OutputEvent::Clicked(_));
        if out.platform_output.events.iter().any(clicked)
            && let Some(a) = &self.audio
        {
            a.play("tick.take", Default::default());
        }
        state.platform_output(&gfx.window, out.platform_output);
        let ppp = out.pixels_per_point;
        if crate::hub::asked() {
            crate::hub::tell(&pav_ui::headless::words(&out.shapes, self.egui_ctx.zoom_factor()));
        }
        // A check has the game's bot play on: some of it every frame, for the page to stay alive.
        let more = crate::hub::wanted();
        if more > 0.0 && !crate::hub::active() {
            self.bot_left = Some((more * curr.config.tick_rate.hz() as f32) as u64);
        }
        if let Some(left) = self.bot_left {
            let mut hero = std::mem::take(&mut self.hero_bot);
            let did = host.query(move |sim| {
                let (began, mut did) = (Instant::now(), 0);
                loop {
                    let some = (left - did).min(120);
                    // (Shardfall has a bot of its own, who remembers where it was going.)
                    let (outcome, ticks) = if sim.state.game.is_some() {
                        for _ in 0..some {
                            let input = hero.input(sim);
                            sim.step(&input);
                        }
                        (Default::default(), some)
                    } else {
                        sim.run_bot(some)
                    };
                    did += ticks;
                    let over = outcome != pav_core::games::Outcome::Playing;
                    if over || did >= left || began.elapsed().as_millis() > 60 {
                        return (did, over || did >= left, outcome, sim.time(), hero);
                    }
                }
            });
            if let Some((did, done, outcome, time, hero)) = did {
                self.hero_bot = hero;
                self.bot_left = (!done).then_some(left - did);
                if done {
                    crate::hub::played(&serde_json::json!({ "outcome": outcome, "time": (time * 10.0).round() / 10.0 }));
                }
            }
        }
        let prims = self.egui_ctx.tessellate(out.shapes, ppp);
        let mut textures = out.textures_delta;

        #[cfg(target_arch = "wasm32")]
        if self.screenshot_requested {
            // Reading pixels back waits on the GPU, which the browser does not allow here.
            self.screenshot_requested = false;
            self.toast = Some(("screenshots are not available in the browser".into(), Instant::now()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.screenshot_requested {
            self.screenshot_requested = false;
            let (w, h) = gfx.size();
            let dir = boot::exe_dir().join("screenshots");
            let path = dir.join(format!(
                "shardfall-{}.png",
                web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
            ));
            let r = pav_render::capture::render_parts_to_rgba(&mut gfx.renderer, &scenes, w, h, |_, _, _, _| {})
                .and_then(|px| pav_render::capture::save_png(&path, w, h, &px));
            self.toast = Some((
                match r {
                    Ok(_) => format!("screenshot saved: {}", path.display()),
                    Err(e) => format!("screenshot failed: {e:#}"),
                },
                Instant::now(),
            ));
        }

        let first = self.boot_done_at.is_none()
            && boot::diag().stages.lock().map(|s| !s.iter().any(|s| s.name == "first frame")).unwrap_or(false);
        let submitted = if first {
            let submitted = stage("first frame", || {
                let submitted = gfx.draw(&scenes, Some((&prims, &mut textures, ppp)));
                Ok((submitted, format!("{} meshes, {} sdf", gfx.renderer.stats.mesh_instances, gfx.renderer.stats.sdf_instances)))
            });
            self.boot_done_at = Some(Instant::now());
            self.show_boot = boot::failed() && self.round.is_none();
            log::info!("boot complete in {:.0} ms", boot::diag().start.elapsed().as_secs_f64() * 1000.0);
            submitted.unwrap_or(false)
        } else {
            gfx.draw(&scenes, Some((&prims, &mut textures, ppp)))
        };
        #[cfg(not(target_arch = "wasm32"))]
        if submitted {
            if let Some(bridge) = &self.bridge {
                bridge.submitted(curr.live_edit_ticket);
            }
        }
        // Input latency: the frame showing the tick that consumed a press is now submitted.
        if submitted {
            let mut probe = host.shared.latency_probe.lock().unwrap();
            if let Some((pressed_at, ticked_at, tick)) = *probe {
                if curr.tick >= tick {
                    let now = Instant::now();
                    self.latency.record(LatencySample {
                        to_tick: (ticked_at - pressed_at).as_secs_f32() * 1000.0,
                        to_screen: (now - ticked_at).as_secs_f32() * 1000.0,
                    });
                    *probe = None;
                }
            }
        }

        for a in panel_actions {
            self.panel_action(a);
        }
        if let Some(t) = teleport {
            self.teleport(t);
        }
        if save_room {
            if let (Some(host), Some(id)) = (&self.host, room_id) {
                let msg = match crate::edit::save_room(host, id) {
                    Ok(p) => format!("saved {p}"),
                    Err(e) => format!("save failed: {e:#}"),
                };
                self.editor.status = msg.clone();
                self.toast(msg);
                if self.watcher.is_none() {
                    self.watcher = RoomWatcher::start();
                }
            }
        }
        if self.watcher.as_mut().is_some_and(|w| w.poll()) {
            self.reload_rooms();
        }
        if studio_active {
            self.ensure_animation_watcher();
        }
        let animation_updates = self.animation_watcher.as_mut().map(|w| w.poll()).unwrap_or_default();
        for update in animation_updates {
            match update {
                Ok(message) => {
                    log::info!("{message}");
                    self.animation_ui.status = message;
                    self.animation_ui.error = false;
                }
                Err(error) => {
                    log::warn!("animation reload: {error}");
                    self.animation_ui.report(Err(error));
                }
            }
        }
        for command in animation_commands {
            self.studio_command(command);
        }
        for command in asset_commands {
            self.studio_command(command);
        }
        for command in creature_commands {
            self.studio_command(command);
        }
        for result in self.creature_watcher.poll() {
            self.creature_ui.report(result);
        }
        self.poll_creature_updates();
        for update in self.asset_watcher.poll() {
            match update {
                Ok((name, definition)) => {
                    self.asset_ui.status = format!("Reloaded {name}");
                    self.asset_ui.error = false;
                    #[cfg(not(target_arch = "wasm32"))]
                    let feedback = self.bridge.as_ref().map(|b| b.feedback.clone());
                    #[cfg(target_arch = "wasm32")]
                    let feedback: Option<pav_tools::live_feedback::SharedFeedback> = None;
                    if let Some(host) = &self.host {
                        let _ticket = host.query(move |sim| {
                            let started = feedback.as_ref().map(|_| std::time::Instant::now());
                            if !crate::asset_watch::apply_update(sim, &name, definition) {
                                return None;
                            }
                            if let Some(feedback) = feedback {
                                if let Ok(mut feedback) = feedback.lock() {
                                    let note = feedback.accepted("asset_file_reload", started.unwrap());
                                    sim.live_edit_ticket = note["ticket"].as_u64().unwrap_or_default();
                                }
                            }
                            Some(sim.live_edit_ticket)
                        });
                        #[cfg(not(target_arch = "wasm32"))]
                        if let (Some(bridge), Some(ticket)) = (&self.bridge, _ticket.flatten()) {
                            bridge.adopted(ticket);
                        }
                    }
                }
                Err(error) => {
                    log::warn!("object reload: {error}");
                    self.asset_ui.report(Err(error));
                }
            }
        }
        if let Some(mode) = studio_target {
            self.switch_studio(mode);
        }
        if let Some(a) = menu_action {
            self.menu_action(a);
        }
        if let Some(code) = language_pick {
            crate::lang::choose(&self.egui_ctx, &code, &mut self.prefs);
        }
        if let Some(key) = station {
            self.use_station(key);
        }
        if let Some(tool) = self.game_ui.tool.take() {
            // Through the Pavilion Gate in town.
            self.open_tool(tool);
        }
        // Touch: the bag, the menu, the map button, and taps on the open game.
        for c in &intent.ui {
            match c {
                crate::touch::Control::Bag => {
                    let ui = &mut self.game_ui;
                    if ui.any_open() {
                        ui.close_all();
                    } else {
                        ui.inventory = true;
                    }
                }
                crate::touch::Control::Menu => {
                    let open = !self.menu_open;
                    self.set_menu(open);
                }
                crate::touch::Control::Map => self.touch.swipes.restore(egui::Id::new("minimap")),
                _ => {}
            }
        }
        if intent.world_tap {
            self.close_on_tap();
        }
        // A window flicked sideways goes away too (the passive tree pans by dragging: it stays).
        if intent.flicked.is_some_and(|l| l.id != egui::Id::new(pav_ui::arpg_tree::TREE_WINDOW)) {
            self.close_on_tap();
        }
    }

    fn panel_action(&mut self, a: PanelAction) {
        let Some(host) = &self.host else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let dir = boot::exe_dir();
        match a {
            PanelAction::Reset => self.reset(),
            PanelAction::Scrub(t) => host.set_control(|c| {
                c.paused = true;
                c.scrub = Some(t);
            }),
            // (A browser has no files; nor does its page carry what writes a whole world out.)
            #[cfg(target_arch = "wasm32")]
            PanelAction::SaveSnapshot | PanelAction::LoadSnapshot | PanelAction::SaveReplay => {
                self.toast("only where there are files: not in a browser")
            }
            #[cfg(not(target_arch = "wasm32"))]
            PanelAction::SaveSnapshot => {
                let path = dir.join("snapshots").join("quicksave.snap");
                let r = host.query(move |sim| sim.save_state(&path).map(|_| path.display().to_string()));
                match r {
                    Some(Ok(p)) => self.toast(format!("snapshot saved: {p}")),
                    Some(Err(e)) => self.toast(format!("snapshot failed: {e:#}")),
                    None => self.toast("snapshot timed out"),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            PanelAction::LoadSnapshot => {
                let path = dir.join("snapshots").join("quicksave.snap");
                let r = host.query(move |sim| sim.load_state(&path));
                match r {
                    Some(Ok(())) => self.toast("snapshot loaded"),
                    Some(Err(e)) => self.toast(format!("load failed: {e:#}")),
                    None => self.toast("load timed out"),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            PanelAction::SaveReplay => {
                let path = dir.join("replays").join("last.replay.json");
                let r = host.query(move |sim| -> Result<String> {
                    let rep = sim.recorded()?;
                    std::fs::create_dir_all(path.parent().unwrap())?;
                    std::fs::write(&path, serde_json::to_string(&rep)?)?;
                    Ok(path.display().to_string())
                });
                match r {
                    Some(Ok(p)) => self.toast(format!("replay saved: {p}")),
                    Some(Err(e)) => self.toast(format!("replay failed: {e:#}")),
                    None => self.toast("replay timed out"),
                }
            }
            PanelAction::Look => self.look_ui.open = true,
            PanelAction::Status(s) => {
                self.panel.status(s.clone());
                self.toast(s);
            }
        }
    }

    /// Use the registered tools for UI edits too. This keeps validation, undo, and
    /// persistence identical for a user and an LLM.
    fn studio_command(&mut self, command: crate::animation_ui::Command) {
        let Some(host) = &self.host else { return };
        let asset = command.tool.starts_with("asset");
        let creature = command.tool.starts_with("creature");
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(bridge) = &self.bridge {
            match bridge.synchronize(host, &mut self.rig, &mut self.view) {
                Ok(Some(look)) => self.look_ui.set_look(look),
                Ok(None) => {}
                Err(error) => {
                    let message = format!("The previous live edit is still pending: {error:#}");
                    if creature {
                        self.creature_ui.report(Err(message));
                    } else if asset {
                        self.asset_ui.report(Err(message));
                    } else {
                        self.animation_ui.report(Err(message));
                    }
                    return;
                }
            }
        }
        let rig = self.rig.clone();
        let view = self.view.clone();
        let look = self.look_ui.look().clone();
        #[cfg(not(target_arch = "wasm32"))]
        let feedback = self.bridge.as_ref().map(|b| b.feedback.clone());
        #[cfg(target_arch = "wasm32")]
        let feedback = None;
        let reply = host.query(move |sim| {
            let live = std::mem::replace(sim, Sim::empty(1));
            let mut session = pav_tools::Session::from_live(live, rig, view, None);
            session.look = look;
            session.feedback = feedback;
            #[cfg(not(target_arch = "wasm32"))]
            let out = pav_tools::tools::call(&mut session, command.tool, &command.args);
            #[cfg(target_arch = "wasm32")]
            let out = pav_tools::tools::call_studio(&mut session, command.tool, &command.args);
            let result = out
                .map(|out| match out {
                    pav_tools::Output::Json(v) => v,
                    pav_tools::Output::Image { meta, .. } => meta,
                })
                .map_err(|e| format!("{e:#}"));
            let (live, rig, view, _) = session.into_live();
            let ticket = live.live_edit_ticket;
            *sim = live;
            (result, rig, view, ticket)
        });
        let result = match reply {
            Some((result, rig, view, _ticket)) => {
                self.rig = rig;
                self.view = view;
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(bridge) = &self.bridge {
                    bridge.adopted(_ticket);
                }
                result
            }
            None => Err("The studio command did not answer. Check the game log.".into()),
        };
        if creature {
            self.creature_ui.report_command(result);
        } else if asset {
            self.asset_ui.report(result);
        } else {
            self.animation_ui.report(result);
        }
        self.ensure_animation_watcher();
    }

    /// Adopt completed jobs on the live simulation thread, with the bridge camera current.
    fn poll_creature_updates(&mut self) {
        if !pav_tools::creature_tools::has_updates() {
            return;
        }
        let Some(host) = &self.host else { return };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(bridge) = &self.bridge {
            match bridge.synchronize(host, &mut self.rig, &mut self.view) {
                Ok(Some(look)) => self.look_ui.set_look(look),
                Ok(None) => {}
                Err(_) => return,
            }
        }
        let rig = self.rig.clone();
        let view = self.view.clone();
        let look = self.look_ui.look().clone();
        #[cfg(not(target_arch = "wasm32"))]
        let feedback = self.bridge.as_ref().map(|b| b.feedback.clone());
        #[cfg(target_arch = "wasm32")]
        let feedback = None;
        if let Some((reports, rig, view, ticket)) = host.query(move |sim| {
            let live = std::mem::replace(sim, Sim::empty(1));
            let mut session = pav_tools::Session::from_live(live, rig, view, None);
            session.look = look;
            session.feedback = feedback;
            let reports = pav_tools::creature_tools::poll(&mut session);
            let (live, rig, view, _) = session.into_live();
            let ticket = live.live_edit_ticket;
            *sim = live;
            (reports, rig, view, ticket)
        }) {
            self.rig = rig;
            self.view = view;
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(bridge) = &self.bridge {
                bridge.adopted(ticket);
            }
            #[cfg(target_arch = "wasm32")]
            let _ = ticket;
            for report in reports {
                self.creature_ui.report(Ok(report));
            }
        }
    }

    /// Uses a plaza station (`pav_core::plaza`): the rift into Shardfall, a studio, a panel.
    fn use_station(&mut self, key: &str) {
        use pav_ui::tools::Tool;
        let lead = |app: &mut Self, saved| {
            if let Some(scene) = pav_core::plaza::leads_to(key, saved) {
                app.load_scene(scene);
            }
        };
        match key {
            "shardfall" | "kestrel" | "ysolde" => {
                // Into the game: the saved hero in Emberwatch, a new one straight down into the
                // first level. A save this build can't read is not replaced without asking.
                match crate::save::load() {
                    crate::save::Saved::Hero(..) => {
                        lead(self, true);
                        self.toast(pav_core::t!("plaza.shardfall.arrive"));
                    }
                    crate::save::Saved::Nothing => lead(self, false),
                    crate::save::Saved::Unreadable => {
                        self.set_menu(true);
                        self.menu_page = crate::menu::Page::NewHero;
                        return;
                    }
                }
                // (As the one they stood before.)
                if let (Some(who), Some(host)) = (pav_core::plaza::plays(key), &self.host) {
                    host.exec(move |sim| sim.play_as(who));
                }
            }
            "trials" => lead(self, true),
            "animation" => self.open_tool(Tool::Animation),
            "object" => self.open_tool(Tool::Object),
            "creature" => self.open_tool(Tool::Creature),
            "starter" => self.open_tool(Tool::Starter),
            "looks" => self.open_tool(Tool::Look),
            "tuning" => self.open_tool(Tool::Tuning),
            "rooms" => self.open_tool(Tool::Rooms),
            "guide" => self.guide.field = true,
            "language" => self.language_open = true,
            _ => {}
        }
    }

    /// Opens one of the engine's tools (a plaza station, the pause menu, the Pavilion Gate).
    fn open_tool(&mut self, tool: pav_ui::tools::Tool) {
        use pav_ui::tools::Tool;
        self.set_menu(false);
        match tool {
            Tool::Tour => self.go_to_pavilion(),
            Tool::Animation => self.switch_studio(StudioMode::Animation),
            Tool::Object => self.switch_studio(StudioMode::Prop),
            Tool::Creature => self.switch_studio(StudioMode::Creature),
            Tool::Starter => self.load_scene("starter"),
            Tool::Look => self.look_ui.open = true,
            Tool::Rooms => {
                if !self.scene_name.starts_with("world") {
                    self.load_scene("world");
                }
                self.open_teleport();
            }
            Tool::Tuning => self.panel.open = true,
        }
    }

    /// To the pavilion's plaza: from a game, out of the rift into Shardfall; in the pavilion,
    /// back to the plaza from wherever the player is.
    fn go_to_pavilion(&mut self) {
        if self.studio_mode != StudioMode::World || self.animation_ui.open || self.asset_ui.open || self.creature_ui.open {
            // Out of a studio first: the plaza is the world's.
            self.switch_studio(StudioMode::World);
        }
        if !self.scene_name.starts_with("world") {
            self.load_scene("world");
        }
        let Some(host) = &self.host else { return };
        host.exec(|sim| {
            // In front of the rift (from far rooms or the wilderness the hub is asleep:
            // `arrive_at` loads it first).
            if let Some((feet, facing)) = pav_core::plaza::arrival("shardfall") {
                sim.arrive_at(feet, facing);
            }
        });
    }

    fn switch_studio(&mut self, mode: StudioMode) {
        self.studio_navigation = true;
        self.set_menu(false);
        #[cfg(not(target_arch = "wasm32"))]
        if mode != StudioMode::World {
            if mode == StudioMode::Animation {
                if let Err(error) = pav_tools::animation_tools::reload_authored() {
                    self.animation_ui.report(Err(format!("Could not load saved animations: {error:#}")));
                }
            }
            if self.bridge.is_none() {
                match crate::bridge::Bridge::start(pav_tools::bridge::DEFAULT_ADDR) {
                    Ok(bridge) => self.bridge = Some(bridge),
                    Err(error) => {
                        let message = format!("Could not open the live bridge: {error}");
                        if mode == StudioMode::Creature {
                            self.creature_ui.report(Err(message));
                        } else if mode == StudioMode::Prop {
                            self.asset_ui.report(Err(message));
                        } else {
                            self.animation_ui.report(Err(message));
                        }
                    }
                }
            }
        }
        self.animation_ui.open = mode == StudioMode::Animation;
        self.asset_ui.open = mode == StudioMode::Prop;
        self.creature_ui.open = mode == StudioMode::Creature;
        let tool = match mode {
            StudioMode::Animation => "anim_preview",
            StudioMode::Prop => "asset_preview",
            StudioMode::Creature => "creature_preview",
            StudioMode::World if self.studio_mode == StudioMode::Creature => "creature_preview",
            StudioMode::World if self.studio_mode == StudioMode::Prop => "asset_preview",
            StudioMode::World => "anim_preview",
        };
        let action = if mode == StudioMode::World { "close" } else { "open" };
        self.studio_command(crate::animation_ui::Command {
            tool,
            args: serde_json::json!({"action":action}).as_object().unwrap().clone(),
        });
    }

    fn ensure_animation_watcher(&mut self) {
        // An agent may create the first animation directory through the bridge. Attach
        // then, but do not retry a failed native watcher on every frame.
        if !self.animation_watch_attempted && crate::animation_watch::AnimationWatcher::directory_exists() {
            self.animation_watch_attempted = true;
            self.animation_watcher = crate::animation_watch::AnimationWatcher::start();
        }
    }

    fn menu_action(&mut self, a: MenuAction) {
        match a {
            MenuAction::Resume => self.set_menu(false),
            MenuAction::Reset => {
                self.set_menu(false);
                self.reset();
            }
            MenuAction::LoadScene(name) => {
                self.set_menu(false);
                self.load_scene(&name);
            }
            MenuAction::NewHero => {
                self.set_menu(false);
                if let Some(host) = &self.host {
                    let seed = self.settings.seed;
                    host.exec(move |sim| {
                        let Ok(mut fresh) = Sim::new("level/1", seed) else { return };
                        fresh.retune(&sim.tuned());
                        // The character played starts again. The stash and the others in the hall stay, but
                        // for a save this build can't read: nobody knows who is in it.
                        if let Some(g) = sim.state.game.as_ref().filter(|g| g.keeps_hero() && !crate::save::unreadable()) {
                            fresh.load_hero(g.hero.anew(&pav_core::arpg::data::data()));
                            fresh.load_roster(g.roster.clone());
                        }
                        crate::save::replace();
                        *sim = fresh;
                        crate::save::save_from(sim);
                    });
                }
                self.scene_name = "level/1".into();
            }
            MenuAction::Tuning => {
                self.set_menu(false);
                self.panel.open = true;
            }
            MenuAction::Look => {
                self.set_menu(false);
                self.look_ui.open = true;
            }
            MenuAction::Guide => {
                self.set_menu(false);
                if self.hud.current.is_some() {
                    self.guide.station = true;
                } else {
                    self.guide.field = true;
                }
            }
            MenuAction::FieldGuide => {
                self.set_menu(false);
                self.guide.field = true;
            }
            MenuAction::Rooms => {
                self.set_menu(false);
                self.open_teleport();
            }
            MenuAction::RoomCard => {
                self.set_menu(false);
                self.hud.show_card();
            }
            MenuAction::Screenshot => {
                self.set_menu(false);
                self.screenshot_requested = true;
            }
            MenuAction::Feel => {
                self.set_menu(false);
                self.feel.open = !self.feel.open;
                self.feel.auto = false;
            }
            MenuAction::Physics => {
                self.set_menu(false);
                self.physics.open = !self.physics.open;
                self.physics.auto = false;
            }
            MenuAction::Quit => {
                self.look_ui.save_if_dirty(true);
                self.quit = true;
            }
            MenuAction::TownPortal => {
                self.set_menu(false);
                if let Some(host) = &self.host {
                    host.shared.command(pav_core::arpg::GameCmd::Travel(pav_core::arpg::Place::Town.code()));
                }
            }
            MenuAction::Hardness(h) => {
                // (The game stands still behind the menu, and takes it up as it goes on.)
                self.hardness_asked = Some(h);
                if let Some(host) = &self.host {
                    host.shared.command(pav_core::arpg::GameCmd::Hardness(h as u8));
                }
            }
            MenuAction::Fullscreen => {
                if let Some(g) = &self.gfx {
                    crate::platform::toggle_fullscreen(&g.window);
                }
            }
            MenuAction::Tool(tool) => self.open_tool(tool),
            MenuAction::Page(page) => self.menu_page = page,
            MenuAction::Language => {
                self.set_menu(false);
                self.language_open = true;
            }
            MenuAction::Pavilion => {
                self.set_menu(false);
                self.go_to_pavilion();
            }
        }
    }
}

impl App {
    /// The browser only allows sound after the first click or key press.
    #[cfg(target_arch = "wasm32")]
    fn resume_audio(&mut self) {
        if !self.audio_resumed {
            self.audio_resumed = true;
            if let Some(a) = &self.audio {
                a.resume();
            }
        }
    }

    /// A start-up failure: stop, and show why (the browser has no exit to report it).
    fn fail(&mut self, el: &ActiveEventLoop, e: anyhow::Error) {
        let msg = format!("{e:#}");
        crate::hub::fail(&msg);
        #[cfg(target_arch = "wasm32")]
        crate::platform::error_box("Shardfall could not start", &msg);
        self.fatal = Some(msg);
        el.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.init_started || self.fatal.is_some() {
            return;
        }
        self.init_started = true;
        if let Err(e) = self.init(el) {
            self.fail(el, e);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::Touch(t) = &event {
            self.on_touch(t, &event);
            return;
        }
        let consumed = match (&mut self.egui_state, &self.gfx) {
            (Some(st), Some(g)) => st.on_window_event(&g.window, &event),
            _ => false,
        };
        match event {
            WindowEvent::CloseRequested => {
                if let Some(host) = &self.host {
                    host.exec(|sim| crate::save::save_from(sim));
                }
                self.look_ui.save_if_dirty(true);
                el.exit()
            }
            WindowEvent::Focused(false) => {
                self.input.clear();
                self.touch.clear();
            }
            WindowEvent::Resized(sz) => {
                if let Some(g) = &mut self.gfx {
                    g.resize(sz.width, sz.height);
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame();
                if self.quit {
                    el.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                #[cfg(target_arch = "wasm32")]
                self.resume_audio();
                if let Some(splash) = self.splash.as_mut().filter(|s| s.covering())
                    && event.state == ElementState::Pressed
                    && !event.repeat
                {
                    // The first key ends the title and already plays.
                    splash.skip();
                }
                if let PhysicalKey::Code(code) = event.physical_key {
                    let system = matches!(
                        code,
                        KeyCode::Escape
                            | KeyCode::F1
                            | KeyCode::F2
                            | KeyCode::F3
                            | KeyCode::F4
                            | KeyCode::F5
                            | KeyCode::F6
                            | KeyCode::F7
                            | KeyCode::F8
                            | KeyCode::F9
                            | KeyCode::F10
                            | KeyCode::F11
                            | KeyCode::F12
                    );
                    if event.state == ElementState::Pressed && !event.repeat && (system || !consumed) {
                        self.handle_key(code);
                        if !system && !consumed {
                            self.latency.press();
                        }
                    }
                    if !consumed || event.state == ElementState::Released {
                        self.input.key(code, event.state);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !consumed => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                self.rig.params.distance = (self.rig.params.distance * 0.9f32.powf(lines)).clamp(2.0, 120.0);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                #[cfg(target_arch = "wasm32")]
                self.resume_audio();
                if let Some(splash) = self.splash.as_mut().filter(|s| s.covering()) {
                    if state == ElementState::Pressed {
                        splash.skip();
                    }
                    return;
                }
                if state == ElementState::Pressed && button == MouseButton::Left && !consumed {
                    self.latency.press();
                }
                if let Some(g) = self.gfx.as_ref().filter(|_| self.mouse_wanted && state == ElementState::Pressed) {
                    Self::grab(&g.window, true);
                }
                // In the game the right button is a skill; the middle button turns the camera.
                let turn = if self.input.game && self.studio_mode == StudioMode::World {
                    MouseButton::Middle
                } else {
                    MouseButton::Right
                };
                if button == turn {
                    self.mouse.right_down = state == ElementState::Pressed && !consumed;
                } else if !consumed || state == ElementState::Released {
                    self.input.mouse_button(button, state);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = Vec2::new(position.x as f32, position.y as f32);
                if self.mouse.right_down {
                    let d = p - self.mouse.pos;
                    self.rig.params.yaw = (self.rig.params.yaw - d.x * 0.3 + 540.0).rem_euclid(360.0) - 180.0;
                    self.rig.params.tilt = (self.rig.params.tilt + d.y * 0.2).clamp(0.0, 90.0);
                }
                if (p - self.mouse.pos).length() > 2.0 {
                    self.input.last_device = Device::KeyboardMouse;
                    // Pointing counts as using the mouse: the item it hovers is where a
                    // controller picks up from (hover moves the focus).
                    self.input.mouse_active = true;
                }
                self.mouse.pos = p;
                self.input.cursor = p;
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        if let winit::event::DeviceEvent::MouseMotion { delta } = event {
            self.input.moved(Vec2::new(delta.0 as f32, delta.1 as f32));
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        if let Some(r) = self.pending_gfx.as_ref().and_then(|slot| slot.borrow_mut().take()) {
            self.pending_gfx = None;
            if let Err(e) = r.and_then(|gfx| self.finish_init(gfx)) {
                self.fail(el, e);
            }
            // The graphics are up: from now on the page's animation frames drive the loop (the
            // redraw asked for below). Polling would keep the page's one thread busy between
            // frames, starving anything else on it (other games in the same page: the AI Hub).
            el.set_control_flow(ControlFlow::Wait);
        }
        // A round runs between frames too (`tick_round`): wake every 50 ms until it has ended.
        if let (Some(round), Some(_)) = (&self.round, &self.gfx) {
            if round.ended() {
                el.set_control_flow(ControlFlow::Wait);
            } else {
                let step = std::time::Duration::from_millis(50);
                if self.round_at.is_none_or(|t| t.elapsed() >= step * 4 / 5) {
                    self.tick_round();
                }
                el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + step));
            }
        }
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }
}

fn room_entries(sim: &Sim) -> Vec<RoomEntry> {
    let mut v: Vec<RoomEntry> = sim
        .state
        .world
        .rooms
        .iter()
        .map(|r| RoomEntry {
            key: r.key.clone(),
            name: if r.def.name.is_empty() { r.key.clone() } else { r.def.name.clone() },
            wing: r.def.wing.clone(),
            about: r.def.about.clone(),
            ask: r.def.learn.ask.clone(),
        })
        .collect();
    v.sort_by(|a, b| (&a.wing, &a.name).cmp(&(&b.wing, &b.name)));
    v
}

/// The player is at the wheel of a car (a pavilion vehicle room).
fn driving_car(frame: &pav_core::RenderFrame) -> bool {
    car_forward(frame).is_some()
}

/// The way the car the player drives faces, on the ground (None: not at a car's wheel).
fn car_forward(frame: &pav_core::RenderFrame) -> Option<Vec2> {
    let car = frame
        .objects
        .iter()
        .find(|o| o.vehicle.as_ref().is_some_and(|v| v.driven && v.kind == pav_core::vehicle::VehicleKind::Car))?;
    let f = car.rot * Vec3::Z;
    Vec2::new(f.x, f.z).try_normalize()
}

/// A round on the AI Hub, each frame: builds the round's world when the hub has said who plays,
/// holds it until the start, and silences the game at the end. Returns whether the player may
/// steer.
fn round_frame(
    slot: &mut Option<crate::round::Round>,
    host: &SimHost,
    audio_settings: &mut AudioSettings,
    scene_name: &mut String,
    curr: &pav_core::RenderFrame,
    dt: f32,
) -> bool {
    let Some(round) = slot.as_mut() else { return true };
    if round.info.is_none() && !crate::hub::waiting() && !crate::hub::active() {
        // No hub answered after all: play on as usual.
        *slot = None;
        host.set_control(|c| c.on_time = false);
        return true;
    }
    let out = round.update(curr, dt);
    if let Some((seed, character)) = out.build {
        host.exec(move |sim| *sim = pav_core::arpg::round::round_sim(seed, character));
        *scene_name = "level/1".into();
        round.built();
    }
    if let Some((scene, seed)) = out.build_game {
        let name = scene.clone();
        host.exec(move |sim| match pav_core::Sim::new(&scene, seed) {
            Ok(fresh) => *sim = fresh,
            Err(e) => log::error!("{e:#}"),
        });
        *scene_name = name;
        round.built();
    }
    if let Some((id, seed)) = out.build_trial {
        let scene = format!("trial/{id}");
        host.exec(move |sim| match pav_core::arpg::trials::trial_sim(&id, seed) {
            Ok(m) => *sim = m,
            Err(e) => log::error!("{e}"),
        });
        *scene_name = scene;
        round.built();
    }
    if let (Some(seed), Some(c)) = (out.build_shared, round.coop.as_ref()) {
        c.build(host, seed);
        *scene_name = c.scene().into();
        round.built();
    }
    host.set_control(|c| (c.paused, c.on_time) = (out.hold, !out.hold));
    let playing = round.phase == crate::round::Phase::Playing;
    let depth = round.standing.0;
    if let Some(c) = round.coop.as_mut() {
        c.frame(host, dt, playing);
        if round.finish_due || (playing && c.decided(depth, curr.hud.over)) {
            c.finish(host);
            round.finish_due = false;
        }
    }
    if out.silent {
        audio_settings.master = 0.0;
    }
    out.input
}
