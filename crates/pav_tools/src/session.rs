use anyhow::Result;
use glam::Vec3;
use pav_core::params::{ParamVisitor, Tunable, nested};
use pav_core::{InputFrame, RenderFrame, Sim, SimConfig};
use pav_render::{Renderer, gpu::Headless};
use pav_view::{CameraParams, CameraRig, ViewBuilder, ViewSettings};

pub struct Gpu {
    pub headless: Headless,
    pub renderer: Renderer,
    pub builder: ViewBuilder,
    /// The live bridge keeps this device between requests, even when the human UI opens or
    /// closes a stage through a separate session with no GPU.
    studio_mode: pav_core::prop_preview::StudioMode,
    /// Paints the game UI over captures (made on first use).
    overlay: Option<pav_ui::headless::Overlay>,
    /// What `draw_frames` draws into.
    bench: Option<pav_render::wgpu::Texture>,
}

impl Gpu {
    /// A target for frames that are drawn only to be measured.
    fn bench_target(&mut self, width: u32, height: u32) -> pav_render::wgpu::TextureView {
        use pav_render::wgpu;
        let fresh = self.bench.as_ref().is_none_or(|t| (t.width(), t.height()) != (width, height));
        if fresh {
            self.bench = Some(self.headless.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("bench"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: pav_render::capture::CAPTURE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
        }
        self.bench.as_ref().unwrap().create_view(&Default::default())
    }

    fn prepare_frame(&mut self, frame: &RenderFrame) {
        let studio_mode = frame.studio_mode();
        if self.studio_mode != studio_mode {
            self.builder = ViewBuilder::new();
            self.renderer.clear_particles();
            self.studio_mode = studio_mode;
        }
    }
}

/// One agent session: a simulation plus everything needed to look at it.
pub struct Session {
    pub sim: Sim,
    pub camera: CameraRig,
    /// Where captures are taken from, when not from the game's camera (`camera eye=`).
    pub free_camera: Option<pav_core::games::screen::Camera>,
    /// The camera to play with, while the title's view is up (`title`).
    opening: Option<CameraParams>,
    pub view: ViewSettings,
    pub input: InputFrame,
    pub gpu: Option<Gpu>,
    pub prev_frame: RenderFrame,
    /// Room whose camera defaults were applied last, and the camera before entering it.
    room_cam: Option<(u16, CameraParams)>,
    cue_serial: u64,
    cue_base: Option<CameraParams>,
    /// The last moments' events, each with its tick: they become particles and shockwaves in a
    /// capture. Older ones would have faded, and are dropped (`take_events`).
    pub(crate) events: Vec<(u64, pav_core::frame::SimEvent)>,
    /// The tick `keep_events` last ran at.
    kept_at: u64,
    /// View settings before the current room's `[view]` table / pad overrides.
    view_base: Option<ViewSettings>,
    view_room: Option<u16>,
    view_serial: u64,
    /// Running inside the game (live bridge): the game applies room cameras and views itself.
    pub(crate) live: bool,
    /// The look layer (`look` tool, the game's Look & Filters menu): its sections that are on
    /// replace the view settings in captures.
    pub look: pav_view::look::Look,
    /// Set by the native bridge. Headless sessions do not wait for or report window frames.
    pub feedback: Option<crate::live_feedback::SharedFeedback>,
    /// Live requests share owner 0; independent headless sessions adopt only their own jobs.
    pub(crate) creature_owner: u64,
    /// The game UI as the tools draw it (`ui`, captures): which windows are open, the device.
    pub ui: pav_ui::headless::Headless,
}

/// All tunables reachable by path: `sim.*`, `camera.*`, `view.*`.
pub struct ParamsRoot<'a> {
    pub sim: &'a mut SimConfig,
    pub camera: &'a mut CameraParams,
    pub view: &'a mut ViewSettings,
}

impl Tunable for ParamsRoot<'_> {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        self.sim.visit_groups(v);
        nested(v, "camera", self.camera);
        nested(v, "view", self.view);
    }
}

impl Session {
    pub fn new(scene: &str, seed: u64) -> Result<Self> {
        pav_core::arpg::data::refresh();
        // Materials first: props compile against them.
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = crate::material_tools::initialize_authored() {
            log::warn!("saved materials: {error:#}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = crate::asset_tools::initialize_authored() {
            log::warn!("saved objects: {error:#}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = crate::creature_tools::initialize_authored() {
            log::warn!("saved creatures: {error:#}");
        }
        let mut sim = Sim::new(scene, seed)?;
        let mut camera = CameraRig::default();
        camera.snap(sim.state.focus);
        let prev_frame = sim.frame();
        let mut s = Self {
            sim,
            camera,
            free_camera: None,
            opening: None,
            view: ViewSettings::default(),
            input: InputFrame::default(),
            gpu: None,
            prev_frame,
            room_cam: None,
            cue_serial: 0,
            cue_base: None,
            events: Vec::new(),
            kept_at: 0,
            view_base: None,
            view_room: None,
            view_serial: 0,
            live: false,
            look: Default::default(),
            feedback: None,
            creature_owner: crate::creature_tools::new_owner(),
            ui: Default::default(),
        };
        s.sync_camera();
        Ok(s)
    }

    /// Loads a scene in this session, keeping the camera's and the look's settings.
    pub fn go(&mut self, scene: &str, seed: u64) -> Result<()> {
        let mut next = Session::new(scene, seed)?;
        next.gpu = self.gpu.take();
        next.feedback = self.feedback.clone();
        next.creature_owner = self.creature_owner;
        next.sim.live_edit_ticket = self.sim.live_edit_ticket;
        (next.ui.device, next.ui.size) = (self.ui.device, self.ui.size);
        // (Minus any room's own view table.)
        self.title(false);
        let (camera, view) = (self.camera_base_or_current(), self.view_base_or_current());
        next.look = std::mem::take(&mut self.look);
        if self.live {
            // Inside the game: keep its tuning, and leave room cameras and views to it.
            next.sim.retune(&self.sim.tuned());
            next.live = true;
        }
        *self = next;
        self.reset_view(view);
        self.reset_camera(camera);
        // The last scene's particles must not drift into this one's captures.
        self.clear_view_effects();
        Ok(())
    }

    /// The title over the plaza and its low view before the rift (`[game] opening` in
    /// `rooms/_plaza.toml`), as the game opens; or back to the camera one plays with.
    pub fn title(&mut self, on: bool) {
        self.ui.title = on;
        if !on {
            if let Some(play) = self.opening.take() {
                self.camera.params = play;
            }
        } else if self.opening.is_none() {
            let shot = self.sim.state.world.scenery().and_then(|s| s.def.game.get("opening").cloned());
            if let Some(shot) = shot.and_then(|t| t.try_into::<pav_core::history::ParamMap>().ok()) {
                self.opening = Some(self.camera.params.clone());
                pav_core::params::apply_map(&mut self.camera.params, &shot);
            }
        }
    }

    /// The plaza's stations as the window uses them: walking into the rift goes through it, and
    /// interact (`used`) opens the one the player stands at. The key of the station used, if it
    /// was; where it leads to a scene, the session is there now (as a new hero).
    pub fn station(&mut self, used: bool) -> Result<Option<&'static str>> {
        let Some(p) = self.sim.plaza_hud().filter(|_| !self.live) else { return Ok(None) };
        let at = if p.through { Some(0) } else { p.near.filter(|_| used) };
        let Some(key) = at.map(|i| pav_core::plaza::STATIONS[i].key) else { return Ok(None) };
        self.open_station(key)?;
        Ok(Some(key))
    }

    pub fn open_station(&mut self, key: &str) -> Result<()> {
        match pav_core::plaza::leads_to(key, false) {
            Some(scene) => self.go(scene, self.sim.state.seed),
            None => Ok(()),
        }
    }

    /// Wraps the game's running simulation, camera and view for one live-bridge request.
    pub fn from_live(mut sim: Sim, camera: CameraRig, view: ViewSettings, gpu: Option<Gpu>) -> Self {
        let prev_frame = sim.frame();
        Self {
            sim,
            camera,
            free_camera: None,
            opening: None,
            view,
            input: InputFrame::default(),
            gpu,
            prev_frame,
            room_cam: None,
            cue_serial: 0,
            cue_base: None,
            events: Vec::new(),
            kept_at: 0,
            view_base: None,
            view_room: None,
            view_serial: 0,
            live: true,
            look: Default::default(),
            feedback: None,
            creature_owner: 0,
            ui: Default::default(),
        }
    }

    /// Hands everything back to the game after a live-bridge request.
    pub fn into_live(self) -> (Sim, CameraRig, ViewSettings, Option<Gpu>) {
        (self.sim, self.camera, self.view, self.gpu)
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    pub fn params(&mut self) -> ParamsRoot<'_> {
        ParamsRoot { sim: &mut self.sim.config, camera: &mut self.camera.params, view: &mut self.view }
    }

    pub fn gpu(&mut self) -> Result<&mut Gpu> {
        if self.gpu.is_none() {
            let headless = Headless::new()?;
            let renderer = Renderer::new(&headless.device, &headless.queue);
            self.gpu = Some(Gpu {
                headless,
                renderer,
                builder: ViewBuilder::new(),
                studio_mode: pav_core::prop_preview::StudioMode::World,
                overlay: None,
                bench: None,
            });
        }
        Ok(self.gpu.as_mut().unwrap())
    }

    pub fn step(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.sim.step(&self.input);
            self.input.spend();
        }
        self.keep_events();
        self.sync_camera();
    }

    /// Moves the simulation's new events into the render queue. (The simulation doesn't stamp
    /// them: over a long run their ticks are estimated, evenly apart.)
    pub fn keep_events(&mut self) {
        let ev = self.sim.drain_events();
        let now = self.sim.state.tick;
        let (from, n) = (self.kept_at.min(now), ev.len() as u64);
        let stamped = ev.into_iter().enumerate().map(|(i, e)| (from + (i as u64 + 1) * (now - from) / n, e));
        self.events.extend(stamped);
        self.events.retain(|(t, _)| t + Self::RECENT >= now);
        self.kept_at = now;
    }

    /// Ticks an event's burst still shows for in a still picture (half a second).
    const RECENT: u64 = 30;

    /// The events a picture taken now shows.
    fn take_events(&mut self) -> Vec<pav_core::frame::SimEvent> {
        let now = self.sim.state.tick;
        std::mem::take(&mut self.events).into_iter().filter(|(t, _)| t + Self::RECENT >= now).map(|(_, e)| e).collect()
    }

    /// Drops live particles: a previewed prop's emitters must not drift into the next one.
    pub fn clear_particles(&mut self) {
        if let Some(gpu) = &mut self.gpu {
            gpu.builder.clear_particles();
            gpu.renderer.clear_particles();
        }
    }

    /// Starts an isolated view with no bursts or particles left from the previous scene.
    pub fn clear_view_effects(&mut self) {
        self.events.clear();
        let _ = self.sim.drain_events();
        if let Some(gpu) = &mut self.gpu {
            gpu.builder = ViewBuilder::new();
            gpu.renderer.clear_particles();
            gpu.studio_mode = self.sim.studio_mode();
        }
    }

    /// Applies a room's camera defaults when the player enters/leaves it, and level camera
    /// cues, the way the game does (without blending). Called after every step.
    pub fn sync_camera(&mut self) {
        self.camera.own = self.free_camera.or_else(|| self.sim.play().and_then(|g| g.screen(&self.sim).camera));
        use pav_core::params::{ParamValue, apply_map};
        if self.live || self.sim.studio_active() {
            return;
        }
        let w = &self.sim.state.world;
        let now = w.scenery();
        let rot = |yaw: f64, q: u8| ParamValue::Float((yaw + q as f64 * 90.0 + 540.0).rem_euclid(360.0) - 180.0);
        let c = &self.sim.state.courses;
        if c.cue_serial != self.cue_serial {
            self.cue_serial = c.cue_serial;
            // Like the game: each cue applies on top of the camera from before the first cue;
            // sweeps start at their `from` value (captures are single moments).
            match c.cue() {
                Some(cue) => {
                    let q = now.as_ref().map(|r| r.quarters).unwrap_or(0);
                    let base = self.cue_base.get_or_insert_with(|| self.camera.params.clone()).clone();
                    let mut set = cue.set.clone();
                    for sw in &cue.sweep {
                        set.insert(sw.param.clone(), ParamValue::Float(sw.from as f64));
                    }
                    if let Some(y) = set.get("yaw").and_then(|v| v.as_f64()) {
                        set.insert("yaw".into(), rot(y, q));
                    }
                    self.camera.params = base;
                    apply_map(&mut self.camera.params, &set);
                }
                None => {
                    if let Some(b) = self.cue_base.take() {
                        self.camera.params = b;
                    }
                }
            }
        }
        // Room changes after cues (leaving a room clears its cue first, then restores the camera).
        if now.as_ref().map(|r| r.id) != self.room_cam.as_ref().map(|r| r.0) {
            if let Some((_, saved)) = self.room_cam.take() {
                self.camera.params = saved;
            }
            if let Some(r) = now.filter(|r| !r.def.camera.is_empty()) {
                let saved = self.camera.params.clone();
                let mut cam = r.def.camera.clone();
                let yaw = cam.get("yaw").and_then(|v| v.as_f64()).unwrap_or(0.0);
                cam.insert("yaw".into(), rot(yaw, r.quarters));
                apply_map(&mut self.camera.params, &cam);
                self.room_cam = Some((r.id, saved));
            }
        }
        self.sync_view();
    }

    /// Takes `params` as the base camera and applies the current room's `[camera]` on top.
    pub fn reset_camera(&mut self, params: CameraParams) {
        self.camera.params = params;
        self.room_cam = None;
        self.cue_base = None;
        self.sync_camera();
    }

    /// The camera without the current room's defaults.
    pub fn camera_base_or_current(&self) -> CameraParams {
        self.room_cam.as_ref().map(|(_, c)| c.clone()).unwrap_or_else(|| self.camera.params.clone())
    }

    /// The view settings without the current room's / pads' overrides.
    pub fn view_base_or_current(&self) -> ViewSettings {
        self.view_base.clone().unwrap_or_else(|| self.view.clone())
    }

    /// Takes `view` as the base settings and applies the current room's `[view]` table on top.
    pub fn reset_view(&mut self, view: ViewSettings) {
        self.view = view;
        self.view_base = None;
        self.view_room = None;
        self.view_serial = u64::MAX;
        self.sync_view();
    }

    /// Room `[view]` tables and pad `view.*` overrides, like the game applies them.
    fn sync_view(&mut self) {
        let scenery = self.sim.state.world.scenery();
        let now = scenery.as_ref().map(|r| r.id);
        let serial = self.sim.state.courses.view_serial;
        if now == self.view_room && serial == self.view_serial {
            return;
        }
        if let Some(base) = self.view_base.take() {
            self.view = base;
        }
        self.view_room = now;
        self.view_serial = serial;
        let q = scenery.as_ref().map(|r| r.quarters).unwrap_or(0);
        let room = scenery.map(|r| pav_view::build::room_view_map(&r.def.view, q)).unwrap_or_default();
        let pads = pav_view::build::room_view_map(&self.sim.state.courses.view, q);
        if room.is_empty() && pads.is_empty() {
            return;
        }
        self.view_base = Some(self.view.clone());
        self.view.apply(&room);
        self.view.apply(&pads);
    }

    /// The view settings captures use: the session's, the game place's look, then the look
    /// layer.
    pub fn view_for(&self, frame: &pav_core::RenderFrame) -> ViewSettings {
        let mut view = self.view.clone();
        if let Some(g) = &frame.game {
            pav_view::arpg::place_look(g, &mut view);
        }
        self.look.apply(&mut view);
        view
    }

    /// Renders the current state to RGBA8 pixels.
    pub fn render(&mut self, width: u32, height: u32) -> Result<Vec<u8>> {
        let frame = self.sim.frame();
        let focus = frame.focus;
        self.camera.snap(focus);
        let view = self.view_for(&frame);
        self.camera.max_reach = view.camera_reach();
        let camera = self.camera.clone();
        let events = self.take_events();
        let gpu = self.gpu()?;
        gpu.prepare_frame(&frame);
        if !frame.studio_active() {
            gpu.builder.add_events(&events);
        }
        let scene = gpu.builder.build(&frame, &frame, 1.0, &camera, width as f32 / height as f32, &view, focus);
        pav_render::capture::render_to_rgba(&mut gpu.renderer, &scene, width, height)
    }

    /// Renders like `render` with the game UI over it (when a game runs: Shardfall, or a
    /// `pav_core::games` game's HUD lines): the pixels, and what the UI drew (`None` without a
    /// game). `input` hovers or clicks.
    pub fn render_ui(
        &mut self,
        width: u32,
        height: u32,
        input: pav_ui::headless::Input,
    ) -> Result<(Vec<u8>, Option<pav_ui::headless::Drawn>)> {
        let frame = self.sim.frame();
        let focus = frame.focus;
        self.camera.snap(focus);
        let view = self.view_for(&frame);
        self.camera.max_reach = view.camera_reach();
        let camera = self.camera.clone();
        let events = self.take_events();
        let gpu = self.gpu()?;
        gpu.prepare_frame(&frame);
        if !frame.studio_active() {
            gpu.builder.add_events(&events);
        }
        let scene = gpu.builder.build(&frame, &frame, 1.0, &camera, width as f32 / height as f32, &view, focus);
        let vp = scene.camera.proj * scene.camera.view;
        let drawn = has_ui(&frame).then(|| self.ui.frame(frame.game.as_deref(), &frame.hud, vp, width, height, input));
        let gpu = self.gpu.as_mut().unwrap();
        let Some(paint) = drawn.as_ref().map(|d| &d.paint) else {
            return Ok((pav_render::capture::render_to_rgba(&mut gpu.renderer, &scene, width, height)?, None));
        };
        let device = gpu.renderer.device().clone();
        let overlay =
            gpu.overlay.get_or_insert_with(|| pav_ui::headless::Overlay::new(&device, pav_render::capture::CAPTURE_FORMAT));
        let rgba = pav_render::capture::render_to_rgba_with(
            &mut gpu.renderer,
            &scene,
            width,
            height,
            |device, queue, encoder, target| overlay.paint(device, queue, encoder, target, (width, height), paint),
        )?;
        Ok((rgba, drawn))
    }

    /// Draws `n` frames as the window does, a tick before each, into a texture nobody reads.
    /// While a profile runs (`pav_core::prof`) its scopes say what each stage cost: `draw.frame`
    /// (the simulation's frame), `draw.build` (the view), `draw.encode` (the renderer's CPU
    /// work) and `draw.gpu` (waiting for the GPU to finish).
    pub(crate) fn draw_frames(
        &mut self,
        n: u64,
        width: u32,
        height: u32,
        mut bot: Option<&mut crate::game_tools::BotPlayer>,
    ) -> Result<pav_render::renderer::RenderStats> {
        use pav_core::prof;
        let mut prev = self.sim.frame();
        self.gpu()?;
        for _ in 0..n {
            match bot.as_mut() {
                Some(bot) => {
                    bot.step(self);
                    self.keep_events();
                    self.sync_camera();
                }
                None => self.step(1),
            }
            let p = prof::scope("draw.frame");
            let curr = self.sim.frame();
            drop(p);
            self.camera.update(curr.focus, curr.dt);
            let view = self.view_for(&curr);
            self.camera.max_reach = view.camera_reach();
            let camera = self.camera.clone();
            let events = self.take_events();
            let gpu = self.gpu.as_mut().unwrap();
            gpu.prepare_frame(&curr);
            let p = prof::scope("draw.build");
            gpu.builder.add_events(&events);
            let scene = gpu.builder.build(&prev, &curr, 0.5, &camera, width as f32 / height as f32, &view, curr.focus);
            drop(p);
            let p = prof::scope("draw.encode");
            let target = gpu.bench_target(width, height);
            let mut encoder = gpu.headless.device.create_command_encoder(&Default::default());
            gpu.renderer.render(&mut encoder, &scene, &target, pav_render::capture::CAPTURE_FORMAT, (width, height));
            let commands = encoder.finish();
            drop(p);
            let _p = prof::scope("draw.gpu");
            gpu.headless.queue.submit([commands]);
            let _ = gpu.headless.device.poll(pav_render::wgpu::PollType::wait_indefinitely());
            prev = curr;
        }
        Ok(self.gpu.as_ref().map(|g| g.renderer.stats).unwrap_or_default())
    }

    /// The game UI's reading without rendering (no GPU): what is on screen at `width` x
    /// `height` from the session's camera. `None` without a game.
    pub fn read_ui(&mut self, width: u32, height: u32, input: pav_ui::headless::Input) -> Option<pav_ui::headless::Drawn> {
        let frame = self.sim.frame();
        if !has_ui(&frame) {
            return None;
        }
        self.camera.snap(frame.focus);
        self.camera.max_reach = self.view_for(&frame).camera_reach();
        let vp = self.camera.view_proj(width as f32 / height.max(1) as f32);
        Some(self.ui.frame(frame.game.as_deref(), &frame.hud, vp, width, height, input))
    }

    /// Renders `frame`, a stage the simulation does not hold (a material swatch), from the
    /// session's camera as it is.
    pub fn render_frame(&mut self, frame: &RenderFrame, width: u32, height: u32) -> Result<Vec<u8>> {
        let view = self.view_for(frame);
        self.camera.max_reach = view.camera_reach();
        let camera = self.camera.clone();
        let gpu = self.gpu()?;
        gpu.prepare_frame(frame);
        let scene = gpu.builder.build(frame, frame, 1.0, &camera, width as f32 / height as f32, &view, frame.focus);
        pav_render::capture::render_to_rgba(&mut gpu.renderer, &scene, width, height)
    }

    /// Renders like `render` and also returns the camera's view-projection (to place marks).
    pub fn render_with_camera(&mut self, width: u32, height: u32) -> Result<(Vec<u8>, glam::Mat4)> {
        let frame = self.sim.frame();
        let focus = frame.focus;
        self.camera.snap(focus);
        let view = self.view_for(&frame);
        self.camera.max_reach = view.camera_reach();
        let camera = self.camera.clone();
        let events = self.take_events();
        let gpu = self.gpu()?;
        gpu.prepare_frame(&frame);
        if !frame.studio_active() {
            gpu.builder.add_events(&events);
        }
        let scene = gpu.builder.build(&frame, &frame, 1.0, &camera, width as f32 / height as f32, &view, focus);
        let vp = scene.camera.proj * scene.camera.view;
        Ok((pav_render::capture::render_to_rgba(&mut gpu.renderer, &scene, width, height)?, vp))
    }

    pub fn camera_eye(&self) -> Vec3 {
        self.camera.eye()
    }

    pub fn focus(&self) -> Vec3 {
        self.sim.state.focus
    }
}

/// A game's UI is on screen: Shardfall's, or a `pav_core::games` game's HUD lines.
pub fn has_ui(frame: &RenderFrame) -> bool {
    let hud = &frame.hud;
    frame.game.is_some() || !hud.lines.is_empty() || hud.screen.is_some() || hud.plaza.is_some() || hud.drive.is_some()
}
