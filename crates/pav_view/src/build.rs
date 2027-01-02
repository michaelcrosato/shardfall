//! Scene building: interpolates between two simulation frames and emits render instances.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard};

use glam::{Mat4, Quat, Vec3};
use pav_core::frame::{PuppetFrame, SimEvent};
use pav_core::fxdef::{EmitterDef, LightDef};
use pav_core::params::{ChoiceParam, ParamVisitor, Tunable, nested};
use pav_core::prop_instance::PropFrame;
use pav_core::props::geom::{Generated, GeomMesh, Primitive};
use pav_core::props::{DEFAULT_ROLES, ResolvedPart};
use pav_core::puppet::PuppetDef;
use pav_core::shape::Sway;
use pav_core::statics::Ladder;
use pav_core::statics::{ChunkKey, block_flags};
use pav_core::zones::{Label, LabelMode, Zone, ZoneKind};
use pav_core::{Color, Look, RenderFrame, RenderObject, Shape, choice_enum};
use pav_render::cull;
use pav_render::mesh::{MeshData, Vertex};
use pav_render::scene::{self as rs, MeshInstance, MeshKey, Scene, SdfInstance, Style, Tonemap};
use pav_render::text::{Anchor, Text3d};
use serde::{Deserialize, Serialize};

use crate::camera::CameraRig;
use crate::materials::{self, MaterialTable};
use pav_core::material::Library;
use pav_core::props::doc::MapMode;

choice_enum! {
    pub enum StyleOverride { PerObject => "per object", Flat => "flat", Cel => "cel", Lit => "lit" }
}

choice_enum! {
    pub enum TonemapChoice { Clamp => "clamp", SoftKnee => "soft knee", Aces => "aces" }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LightSettings {
    /// Sun height above the horizon (degrees).
    pub sun_elevation: f32,
    /// Sun compass direction (degrees).
    pub sun_azimuth: f32,
    pub sun_intensity: f32,
    /// The sunlight's colour (sRGB hex; empty: a warm white).
    pub sun_color: String,
    pub ambient: f32,
    /// The fill light's colours from above and from the ground (sRGB hex; empty: a neutral
    /// day). Cool above and warm below under a low warm sun is evening.
    pub sky_color: String,
    pub ground_color: String,
    pub shadows: bool,
    pub shadow_radius: f32,
}

impl Default for LightSettings {
    fn default() -> Self {
        Self {
            sun_elevation: 58.0,
            sun_azimuth: 215.0,
            sun_intensity: 0.55,
            sun_color: String::new(),
            ambient: 1.0,
            sky_color: String::new(),
            ground_color: String::new(),
            shadows: true,
            shadow_radius: 30.0,
        }
    }
}

impl Tunable for LightSettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("sun_elevation", &mut self.sun_elevation, 5.0, 90.0, "Sun height (degrees)");
        v.float("sun_azimuth", &mut self.sun_azimuth, 0.0, 360.0, "Sun compass direction (degrees)");
        v.float("sun_intensity", &mut self.sun_intensity, 0.0, 2.0, "Direct light strength");
        v.color("sun_color", &mut self.sun_color, "Sunlight colour (hex; empty = warm white)");
        v.float("ambient", &mut self.ambient, 0.0, 2.0, "Sky/ground fill light multiplier");
        v.color("sky_color", &mut self.sky_color, "Fill light from above (hex; empty = neutral)");
        v.color("ground_color", &mut self.ground_color, "Fill light from the ground (hex; empty = neutral)");
        v.bool("shadows", &mut self.shadows, "Sun shadows");
        v.float("shadow_radius", &mut self.shadow_radius, 5.0, 120.0, "Shadowed area around the camera (m)");
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CutawaySettings {
    pub height_cut: bool,
    /// Cut geometry this far above the player's feet (m).
    pub cut_above: f32,
    pub cut_radius: f32,
    pub fade: bool,
    pub fade_radius: f32,
    pub front_cut: bool,
    pub front_cut_below: f32,
}

impl Default for CutawaySettings {
    fn default() -> Self {
        Self {
            height_cut: true,
            cut_above: 2.4,
            cut_radius: 9.0,
            fade: true,
            fade_radius: 1.6,
            front_cut: true,
            front_cut_below: 30.0,
        }
    }
}

impl Tunable for CutawaySettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.bool("height_cut", &mut self.height_cut, "Hide geometry above the player (upper floors, roofs)");
        v.float("cut_above", &mut self.cut_above, 0.5, 10.0, "Cut height above the player's feet (m)");
        v.float("cut_radius", &mut self.cut_radius, 1.0, 40.0, "Horizontal radius of the cut (m)");
        v.bool("fade", &mut self.fade, "Dither out geometry between camera and player");
        v.float("fade_radius", &mut self.fade_radius, 0.2, 6.0, "Radius of the see-through tunnel (m)");
        v.bool("front_cut", &mut self.front_cut, "Low cameras: remove what stands between camera and player");
        v.float("front_cut_below", &mut self.front_cut_below, 0.0, 90.0, "Front cut is used below this camera tilt (degrees)");
    }
}

choice_enum! {
    pub enum PaletteChoice {
        None => "none",
        GameBoy => "gameboy",
        Pico8 => "pico8",
        Cga => "cga",
        OneBit => "1bit",
        Amber => "amber",
    }
}

choice_enum! {
    /// What `pixel_art` turns into pixel art.
    pub enum PixelTarget {
        All => "all",
        Characters => "characters",
        Hero => "hero",
        Others => "others",
        World => "world",
        Entity => "entity",
        Objects => "objects",
        Environment => "environment",
    }
}

choice_enum! {
    /// Which part of the scene a filter applies to: everything, the characters and objects
    /// (anything that moves or can be picked up, fought or pushed), or the environment
    /// (level geometry, fixed scenery and the sky).
    pub enum PartChoice { All => "all", Objects => "objects", Environment => "environment" }
}

impl PartChoice {
    pub fn part(self) -> rs::Part {
        match self {
            PartChoice::All => rs::Part::All,
            PartChoice::Objects => rs::Part::Objects,
            PartChoice::Environment => rs::Part::Environment,
        }
    }
}

choice_enum! {
    /// A painterly or print style redrawn from the picture.
    pub enum StylizeChoice { Off => "off", Paint => "paint", Halftone => "halftone", Ascii => "ascii", Sketch => "sketch" }
}

impl StylizeChoice {
    pub fn stylize(self) -> rs::Stylize {
        match self {
            StylizeChoice::Off => rs::Stylize::Off,
            StylizeChoice::Paint => rs::Stylize::Paint,
            StylizeChoice::Halftone => rs::Stylize::Halftone,
            StylizeChoice::Ascii => rs::Stylize::Ascii,
            StylizeChoice::Sketch => rs::Stylize::Sketch,
        }
    }
}

choice_enum! {
    /// How the screen covers and uncovers when you arrive somewhere new.
    pub enum TransitionChoice {
        None => "none",
        Fade => "fade",
        Iris => "iris",
        Diamonds => "diamonds",
        Dissolve => "dissolve",
        Mosaic => "mosaic",
        Blinds => "blinds",
    }
}

impl TransitionChoice {
    /// The renderer's transition (None for no transition).
    pub fn kind(self) -> Option<rs::Transition> {
        Some(match self {
            TransitionChoice::None => return None,
            TransitionChoice::Fade => rs::Transition::Fade,
            TransitionChoice::Iris => rs::Transition::Iris,
            TransitionChoice::Diamonds => rs::Transition::Diamonds,
            TransitionChoice::Dissolve => rs::Transition::Dissolve,
            TransitionChoice::Mosaic => rs::Transition::Mosaic,
            TransitionChoice::Blinds => rs::Transition::Blinds,
        })
    }
}

/// Screen filters (retro looks, grading) applied after tonemapping.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterSettings {
    pub pixelate: f32,
    pub curvature: f32,
    pub scanlines: f32,
    pub scanline_px: f32,
    pub dither: f32,
    pub levels: f32,
    pub palette: PaletteChoice,
    pub split: f32,
    pub temperature: f32,
    pub tint: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub vignette: f32,
    pub grain: f32,
    pub chroma: f32,
    pub saturation: f32,
    /// Pixel art for part of the scene: block size (1 = off), what it applies to (the entity
    /// id for `entity`), colour levels per channel and a dark one-block outline.
    pub pixel_art: f32,
    pub pixel_target: PixelTarget,
    pub pixel_entity: i32,
    pub pixel_levels: f32,
    pub pixel_outline: bool,
    /// The part of the scene that gets colour reduction (palette, levels, dither), grading
    /// (temperature, tint, contrast, brightness, saturation), scanlines, grain and chromatic
    /// aberration.
    pub color_on: PartChoice,
    pub grade_on: PartChoice,
    pub scanlines_on: PartChoice,
    pub grain_on: PartChoice,
    pub chroma_on: PartChoice,
    /// A painterly or print style over the picture: which, on which part of the scene, its
    /// size in pixels, how much of it shows and how much of the scene's colour it keeps.
    pub stylize: StylizeChoice,
    pub stylize_on: PartChoice,
    pub stylize_size: f32,
    pub stylize_mix: f32,
    pub stylize_color: f32,
    /// The screen transition played when you arrive somewhere new (another place in the
    /// game, a teleport), how long it takes to open, and a loop that plays it over and over.
    pub transition: TransitionChoice,
    pub transition_time: f32,
    pub transition_demo: bool,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            pixelate: 1.0,
            curvature: 0.0,
            scanlines: 0.0,
            scanline_px: 3.0,
            dither: 0.0,
            levels: 0.0,
            palette: PaletteChoice::None,
            split: 0.0,
            temperature: 0.0,
            tint: 0.0,
            contrast: 1.0,
            brightness: 1.0,
            vignette: 0.0,
            grain: 0.0,
            chroma: 0.0,
            saturation: 1.0,
            pixel_art: 1.0,
            pixel_target: PixelTarget::All,
            pixel_entity: 0,
            pixel_levels: 0.0,
            pixel_outline: true,
            color_on: PartChoice::All,
            grade_on: PartChoice::All,
            scanlines_on: PartChoice::All,
            grain_on: PartChoice::All,
            chroma_on: PartChoice::All,
            stylize: StylizeChoice::Off,
            stylize_on: PartChoice::All,
            stylize_size: 4.0,
            stylize_mix: 1.0,
            stylize_color: 1.0,
            transition: TransitionChoice::Iris,
            transition_time: 0.7,
            transition_demo: false,
        }
    }
}

impl Tunable for FilterSettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("pixelate", &mut self.pixelate, 1.0, 16.0, "Pixel size (1 = off)");
        v.float("curvature", &mut self.curvature, 0.0, 0.5, "CRT tube curvature");
        v.float("scanlines", &mut self.scanlines, 0.0, 1.0, "Scanline darkness");
        v.float("scanline_px", &mut self.scanline_px, 1.0, 8.0, "Scanline period (pixels)");
        v.float("dither", &mut self.dither, 0.0, 1.0, "Ordered dithering (with levels or a palette)");
        v.float("levels", &mut self.levels, 0.0, 32.0, "Colour levels per channel (below 2 = off)");
        self.palette.visit_choice(v, "palette", "Fixed palette");
        v.float("split", &mut self.split, 0.0, 0.9, "Filters only right of this screen fraction (0 = whole screen)");
        v.float("temperature", &mut self.temperature, -1.0, 1.0, "Colour temperature (warm +)");
        v.float("tint", &mut self.tint, -1.0, 1.0, "Green tint");
        v.float("contrast", &mut self.contrast, 0.3, 2.0, "Contrast");
        v.float("brightness", &mut self.brightness, 0.3, 2.0, "Brightness");
        v.float("vignette", &mut self.vignette, 0.0, 1.0, "Darkened corners");
        v.float("grain", &mut self.grain, 0.0, 1.0, "Film grain");
        v.float("chroma", &mut self.chroma, 0.0, 1.0, "Chromatic aberration");
        v.float("saturation", &mut self.saturation, 0.0, 2.0, "Saturation of the filtered image (0 = grey)");
        v.float("pixel_art", &mut self.pixel_art, 1.0, 16.0, "Pixel-art block size for part of the scene (1 = off)");
        self.pixel_target.visit_choice(
            v,
            "pixel_target",
            "Pixel art on: all, characters, the hero, other characters, the world (all but characters), one entity, \
             objects (characters and objects), environment",
        );
        v.int("pixel_entity", &mut self.pixel_entity, 0, i32::MAX, "Entity id when pixel_target = entity");
        v.float("pixel_levels", &mut self.pixel_levels, 0.0, 32.0, "Pixel-art colour levels per channel (below 2 = unchanged)");
        v.bool("pixel_outline", &mut self.pixel_outline, "Dark one-block outline around pixel art");
        self.color_on.visit_choice(
            v,
            "color_on",
            "Palette, levels and dither on: all, objects (characters and objects), environment",
        );
        self.grade_on.visit_choice(
            v,
            "grade_on",
            "Grading (temperature, tint, contrast, brightness, saturation) on: all, objects, environment",
        );
        self.scanlines_on.visit_choice(v, "scanlines_on", "Scanlines on: all, objects, environment");
        self.grain_on.visit_choice(v, "grain_on", "Film grain on: all, objects, environment");
        self.chroma_on.visit_choice(v, "chroma_on", "Chromatic aberration on: all, objects, environment");
        self.stylize.visit_choice(v, "stylize", "Painterly or print style: off, paint, halftone, ascii, sketch");
        self.stylize_on.visit_choice(v, "stylize_on", "Style on: all, objects (characters and objects), environment");
        v.float(
            "stylize_size",
            &mut self.stylize_size,
            2.0,
            24.0,
            "Style size (pixels): brush radius, dot spacing, character width, hatching spacing",
        );
        v.float("stylize_mix", &mut self.stylize_mix, 0.0, 1.0, "How much of the style shows over the picture");
        v.float("stylize_color", &mut self.stylize_color, 0.0, 1.0, "Colour the style keeps (0 = ink only, 1 = full colour)");
        self.transition.visit_choice(
            v,
            "transition",
            "Screen transition on arriving somewhere new: none, fade, iris, diamonds, dissolve, mosaic, blinds",
        );
        v.float("transition_time", &mut self.transition_time, 0.2, 3.0, "Transition length (s)");
        v.bool("transition_demo", &mut self.transition_demo, "Play the transition over and over (to look at it)");
    }
}

/// Everything visual that is tunable live ("shaders" group in the panel).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    pub style: StyleOverride,
    /// Surface style of the characters and objects / of the environment (when `style` is
    /// per object). Unlit markers, decals and glows keep their style.
    pub style_objects: StyleOverride,
    pub style_environment: StyleOverride,
    pub outlines: bool,
    /// The part of the scene that gets outlines.
    pub outlines_on: PartChoice,
    pub outline_px: f32,
    pub outline_darken: f32,
    pub cel_bands: f32,
    pub flat_shadow: f32,
    pub rim: f32,
    pub specular: f32,
    pub exposure: f32,
    pub tonemap: TonemapChoice,
    pub saturation: f32,
    /// Glow around bright things (0 = off) and the brightness where it starts.
    pub bloom: f32,
    pub bloom_threshold: f32,
    /// Shockwaves, heat haze and lenses.
    pub distortion: bool,
    /// GPU particles (fire, smoke, sparks, event bursts).
    pub particles: bool,
    /// Screen-space global illumination (bounce light + ambient occlusion), 0 = off.
    pub gi: f32,
    /// Hazy air (volumetric light): density at the player's feet (0 = off), the height over
    /// which it thins out, sunlight scattered in it (light shafts where shadows cut it), how
    /// much of that light heads on toward the sun's side, and lamp halos.
    pub haze: f32,
    pub haze_height: f32,
    pub shafts: f32,
    pub shafts_forward: f32,
    pub halos: f32,
    /// Wind for foliage and grass: strength (0 = still), the compass direction it blows
    /// toward (degrees), how fast gusts roll across, and grass parting around the player.
    pub wind: f32,
    pub wind_angle: f32,
    pub wind_gusts: f32,
    pub grass_push: bool,
    /// Rippling water: on, wave speed (m/s), seconds for a ripple to halve, raindrops per m²
    /// per second.
    pub water_ripples: bool,
    pub water_speed: f32,
    pub water_fade: f32,
    pub water_rain: f32,
    /// The sky: its colour at the horizon (the fog's and the void's too), its colour overhead
    /// (empty: one flat colour) and how many stars show (0 = none).
    pub sky: String,
    pub sky_top: String,
    pub stars: f32,
    pub fog: bool,
    pub fog_start: f32,
    pub fog_end: f32,
    pub light: LightSettings,
    pub cutaway: CutawaySettings,
    pub filter: FilterSettings,
    /// How much of each procedural material is drawn: every layer, the first only, or none.
    pub material_detail: crate::materials::MaterialDetail,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            style: StyleOverride::PerObject,
            style_objects: StyleOverride::PerObject,
            style_environment: StyleOverride::PerObject,
            outlines: true,
            outlines_on: PartChoice::All,
            outline_px: 1.0,
            outline_darken: 0.35,
            cel_bands: 2.0,
            flat_shadow: 0.62,
            rim: 0.25,
            specular: 0.35,
            exposure: 1.0,
            tonemap: TonemapChoice::SoftKnee,
            saturation: 1.0,
            bloom: 0.35,
            bloom_threshold: 1.2,
            distortion: true,
            particles: true,
            gi: 0.0,
            haze: 0.0,
            haze_height: 4.0,
            shafts: 1.0,
            shafts_forward: 0.4,
            halos: 0.0,
            wind: 0.6,
            wind_angle: 60.0,
            wind_gusts: 1.0,
            grass_push: true,
            water_ripples: true,
            water_speed: 1.6,
            water_fade: 1.4,
            water_rain: 0.0,
            sky: "#8fb8d8".into(),
            sky_top: String::new(),
            stars: 0.0,
            fog: true,
            fog_start: 48.0,
            fog_end: 80.0,
            light: LightSettings::default(),
            cutaway: CutawaySettings::default(),
            filter: FilterSettings::default(),
            material_detail: crate::materials::MaterialDetail::Full,
        }
    }
}

/// A room's view settings as authored (room layout space) turned into world space: the sun's
/// azimuth turns with the room's placement (like its camera yaw).
pub fn room_view_map(
    map: &std::collections::BTreeMap<String, pav_core::params::ParamValue>,
    quarters: u8,
) -> std::collections::BTreeMap<String, pav_core::params::ParamValue> {
    let mut out = map.clone();
    if let Some(az) = map.get("light.sun_azimuth").and_then(|v| v.as_f64()) {
        let a = (az as f32).to_radians();
        let d = pav_core::level::Placement::new(Vec3::ZERO, quarters).rotate(Vec3::new(a.sin(), 0.0, -a.cos()));
        let w = d.x.atan2(-d.z).to_degrees().rem_euclid(360.0);
        out.insert("light.sun_azimuth".into(), pav_core::params::ParamValue::Float(w as f64));
    }
    out
}

impl ViewSettings {
    /// Applies a map of view settings (paths as in `pav params prefix=view`, without `view.`).
    /// Returns unknown keys.
    pub fn apply(&mut self, map: &std::collections::BTreeMap<String, pav_core::params::ParamValue>) -> Vec<String> {
        pav_core::params::apply_map(self, map)
    }

    /// These settings on the way to `to` (`t` 0..1): the light, the sky, the air and the grading
    /// change smoothly, everything else is already `to`'s. For walking from one place's look
    /// into another's.
    pub fn blend(&self, to: &ViewSettings, t: f32) -> ViewSettings {
        let mut v = to.clone();
        if t >= 1.0 {
            return v;
        }
        let f = |a: f32, b: f32| a + (b - a) * t;
        let turn = |a: f32, b: f32| (a + ((b - a + 540.0).rem_euclid(360.0) - 180.0) * t).rem_euclid(360.0);
        let hex = |a: &str, b: &str, own: &str| {
            let read = |s: &str| Color::try_hex(s).unwrap_or(Color::hex(own));
            if a == b { b.to_string() } else { pav_core::color::to_hex(read(a).lerp(read(b), t)) }
        };
        let (l, n) = (&self.light, &to.light);
        v.light.sun_elevation = f(l.sun_elevation, n.sun_elevation);
        v.light.sun_azimuth = turn(l.sun_azimuth, n.sun_azimuth);
        v.light.sun_intensity = f(l.sun_intensity, n.sun_intensity);
        v.light.ambient = f(l.ambient, n.ambient);
        // (The colours the empty strings stand for: see where the scene's lights are set.)
        v.light.sun_color = hex(&l.sun_color, &n.sun_color, "#fff9ef");
        v.light.sky_color = hex(&l.sky_color, &n.sky_color, "#bfc6d4");
        v.light.ground_color = hex(&l.ground_color, &n.ground_color, "#a29c95");
        v.sky = hex(&self.sky, &to.sky, "#8fb8d8");
        if !(self.sky_top.is_empty() && to.sky_top.is_empty()) {
            let of = |v: &ViewSettings| if v.sky_top.is_empty() { v.sky.clone() } else { v.sky_top.clone() };
            v.sky_top = hex(&of(self), &of(to), "#8fb8d8");
        }
        v.stars = f(self.stars, to.stars);
        v.exposure = f(self.exposure, to.exposure);
        v.saturation = f(self.saturation, to.saturation);
        v.bloom = f(self.bloom, to.bloom);
        v.haze = f(self.haze, to.haze);
        v.haze_height = f(self.haze_height, to.haze_height);
        v.shafts = f(self.shafts, to.shafts);
        v.halos = f(self.halos, to.halos);
        if self.fog && to.fog {
            v.fog_start = f(self.fog_start, to.fog_start);
            v.fog_end = f(self.fog_end, to.fog_end);
        }
        v
    }

    /// How far along the ground the camera may sit from the player (`CameraRig::max_reach`):
    /// inside the fog, which closes in around the player and hides where the world stops
    /// streaming. Without fog, no limit.
    pub fn camera_reach(&self) -> f32 {
        if self.fog { (self.fog_start - 8.0).max(10.0) } else { f32::INFINITY }
    }
}

impl Tunable for ViewSettings {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        self.style.visit_choice(v, "style", "Force one surface style everywhere");
        self.style_objects.visit_choice(
            v,
            "style_objects",
            "Surface style of the characters and objects (when style is per object)",
        );
        self.style_environment.visit_choice(
            v,
            "style_environment",
            "Surface style of the environment (when style is per object)",
        );
        v.bool("outlines", &mut self.outlines, "Screen-space outlines");
        self.outlines_on.visit_choice(v, "outlines_on", "Outlines on: all, objects (characters and objects), environment");
        v.float("outline_px", &mut self.outline_px, 1.0, 4.0, "Outline thickness (pixels)");
        v.float("outline_darken", &mut self.outline_darken, 0.0, 1.0, "Outline brightness relative to the surface");
        v.float("cel_bands", &mut self.cel_bands, 2.0, 6.0, "Light bands in cel style");
        v.float("flat_shadow", &mut self.flat_shadow, 0.0, 1.0, "Shadow brightness in flat style");
        v.float("rim", &mut self.rim, 0.0, 1.0, "Rim light (cel)");
        v.float("specular", &mut self.specular, 0.0, 2.0, "Specular highlights (lit)");
        v.float("exposure", &mut self.exposure, 0.2, 3.0, "Exposure");
        self.tonemap.visit_choice(v, "tonemap", "HDR to screen mapping");
        v.float("saturation", &mut self.saturation, 0.0, 2.0, "Color saturation");
        v.float("bloom", &mut self.bloom, 0.0, 2.0, "Glow around bright things (0 = off)");
        v.float("bloom_threshold", &mut self.bloom_threshold, 0.2, 4.0, "Brightness where glow starts");
        v.bool("distortion", &mut self.distortion, "Screen distortion (shockwaves, heat haze)");
        v.bool("particles", &mut self.particles, "GPU particles");
        v.float("gi", &mut self.gi, 0.0, 2.0, "Screen-space global illumination: bounce light and occlusion (0 = off)");
        v.float("haze", &mut self.haze, 0.0, 3.0, "Hazy air: volumetric light (0 = off)");
        v.float("haze_height", &mut self.haze_height, 0.5, 30.0, "Haze thins out over this height above the player's feet (m)");
        v.float("shafts", &mut self.shafts, 0.0, 4.0, "Sunlight in the haze: light shafts where shadows cut it");
        v.float(
            "shafts_forward",
            &mut self.shafts_forward,
            0.0,
            0.9,
            "Forward scattering: haze glows toward the sun (0 = evenly)",
        );
        v.float("halos", &mut self.halos, 0.0, 4.0, "Lamp halos: lights glowing in the air (0 = off)");
        v.float("wind", &mut self.wind, 0.0, 3.0, "Wind in foliage and grass (0 = still)");
        v.float("wind_angle", &mut self.wind_angle, 0.0, 360.0, "Compass direction the wind blows toward (degrees)");
        v.float("wind_gusts", &mut self.wind_gusts, 0.0, 3.0, "How fast gusts roll across");
        v.bool("grass_push", &mut self.grass_push, "Grass parts around the player");
        v.bool("water_ripples", &mut self.water_ripples, "Water ripples where things move through it (a CPU wave simulation)");
        v.float("water_speed", &mut self.water_speed, 0.3, 4.0, "Ripple speed (m/s)");
        v.float("water_fade", &mut self.water_fade, 0.2, 8.0, "Seconds for a ripple to lose half its height");
        v.float("water_rain", &mut self.water_rain, 0.0, 3.0, "Raindrops per square metre per second on water");
        v.color("sky", &mut self.sky, "Sky at the horizon, and the fog (hex)");
        v.color("sky_top", &mut self.sky_top, "Sky overhead (hex; empty = the same)");
        v.float("stars", &mut self.stars, 0.0, 1.0, "Stars in the sky (0 = none)");
        v.bool("fog", &mut self.fog, "Distance fog (hides streaming edges)");
        v.float("fog_start", &mut self.fog_start, 5.0, 300.0, "Fog starts at this distance from the camera target (m)");
        v.float("fog_end", &mut self.fog_end, 10.0, 400.0, "Fog is complete at this distance (m)");
        self.material_detail.visit_choice(
            v,
            "material_detail",
            "Materials: full, first_layer (cheaper; phones), off (plain colours)",
        );
        nested(v, "light", &mut self.light);
        nested(v, "cutaway", &mut self.cutaway);
        nested(v, "filter", &mut self.filter);
    }
}

/// Where world point `p` is on screen (0..1 from the top left).
pub fn screen_uv(cam: &rs::CameraData, p: Vec3) -> glam::Vec2 {
    let c = cam.proj * cam.view * p.extend(1.0);
    if c.w.abs() < 1e-6 {
        return glam::Vec2::splat(0.5);
    }
    let ndc = c.truncate() / c.w;
    glam::Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5).clamp(glam::Vec2::splat(-0.5), glam::Vec2::splat(1.5))
}

/// A transition looping for show: closes over `secs`, stays covered a moment, opens over
/// `secs`, stays open a moment. Returns how covered the screen is (0..1).
pub fn transition_loop(time: f32, secs: f32) -> f32 {
    let secs = secs.max(0.1);
    let period = secs * 2.0 + 1.6;
    let t = time.rem_euclid(period);
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    if t < 1.2 {
        0.0
    } else if t < 1.2 + secs {
        ease((t - 1.2) / secs)
    } else if t < 1.6 + secs {
        1.0
    } else {
        ease(1.0 - (t - 1.6 - secs) / secs)
    }
}

pub(crate) fn v3(c: Color) -> Vec3 {
    Vec3::from(c.0)
}

fn style_of(look: Look, ov: StyleOverride) -> Style {
    if look == Look::Rift {
        return Style::Rift;
    }
    match ov {
        StyleOverride::Flat => return Style::Flat,
        StyleOverride::Cel => return Style::Cel,
        StyleOverride::Lit => return Style::Lit,
        StyleOverride::PerObject => {}
    }
    match look {
        Look::Flat | Look::Cutout => Style::Flat,
        Look::Cel => Style::Cel,
        Look::Lit => Style::Lit,
        Look::Unlit => Style::Unlit,
        Look::Rift => Style::Rift,
    }
}

#[derive(Clone, Copy, Debug)]
enum EffectKind {
    Explosion {
        radius: f32,
    },
    Dust,
    /// A flash in a colour, this wide (`SimEvent::burst`; its sparks are particles).
    Flash {
        color: Vec3,
        size: f32,
    },
    /// A burst of small spheres in a colour (hits, splashes, respawns).
    Burst {
        color: [f32; 3],
        up: f32,
    },
}

#[derive(Clone, Copy, Debug)]
struct Effect {
    kind: EffectKind,
    pos: Vec3,
    start: f64,
}

/// Cached render data for one static region.
struct RegionCache {
    version: u64,
    style: StyleOverride,
    /// `MaterialTable::instance_generation` when built (materials' colours are baked in) and
    /// the hash of the place's palette (its blocks' material roles).
    materials: u64,
    palette: u64,
    /// What it draws, in cells of the ground: a cell out of the picture is skipped whole.
    cells: Vec<Cell>,
    lights: Vec<rs::PointLight>,
    /// What light doesn't go through, and a number for just these (a region's version starts anew with each world).
    walls: (Arc<Vec<pav_render::walls::Wall>>, u64),
    terrain: Option<(MeshKey, Arc<MeshData>)>,
    /// Generated meshes its baked props draw (every scene carries them).
    custom: Vec<(u64, Arc<MeshData>)>,
    /// Its baked props' own lights, made each frame since they flicker and pulse: the light,
    /// where it is, its phase.
    prop_lights: Vec<(LightDef, Vec3, f32)>,
}

/// What stops light in a region: its blocks and solid decor that stand at least a metre high.
fn walls_of(chunk: &pav_core::statics::StaticChunk) -> (Arc<Vec<pav_render::walls::Wall>>, u64) {
    let blocks = chunk.blocks.iter().filter(|b| b.alive && !b.has(block_flags::GHOST)).map(|b| (b.min, b.max));
    let decor = chunk.decor.iter().filter(|d| d.solid).map(|d| {
        let (m, he) = (glam::Mat3::from_quat(d.rot), d.shape.half_extents());
        // (A round pillar is a little narrower than the box round it.)
        let he =
            if matches!(d.shape, Shape::Cylinder { .. } | Shape::Capsule { .. }) { he * Vec3::new(0.85, 1.0, 0.85) } else { he };
        let half = m.x_axis.abs() * he.x + m.y_axis.abs() * he.y + m.z_axis.abs() * he.z;
        (d.pos - half, d.pos + half)
    });
    let all = blocks.chain(decor).filter(|(min, max)| max.y - min.y >= 1.0);
    let all: Vec<_> = all.map(|(min, max)| pav_render::walls::Wall { min, max }).collect();
    let mut print = std::hash::DefaultHasher::new();
    all.iter().flat_map(|w| [w.min, w.max]).for_each(|v| v.to_array().map(f32::to_bits).hash(&mut print));
    (Arc::new(all), print.finish())
}

/// Edge of a region's cells (m).
const CELL: f32 = 8.0;

/// The static instances whose middles share a square of ground (or that are too big for one:
/// `None`), and the sphere round them all.
struct Cell {
    center: Vec3,
    radius: f32,
    meshes: Vec<MeshInstance>,
    sdfs: Vec<SdfInstance>,
}

/// Sorts a region's instances into cells, each grouped by mesh.
fn cells(meshes: Vec<MeshInstance>, sdfs: Vec<SdfInstance>) -> Vec<Cell> {
    type Bin = (Vec<(MeshInstance, Vec3, f32)>, Vec<(SdfInstance, Vec3, f32)>);
    let mut bins: BTreeMap<Option<(i32, i32)>, Bin> = BTreeMap::new();
    let bin = |c: Vec3, r: f32| (r < CELL).then_some(((c.x / CELL).floor() as i32, (c.z / CELL).floor() as i32));
    for m in meshes {
        // (A generated mesh's size is its vertices': the renderer looks, so it is never skipped here.)
        let (c, r) = m.mesh.bounding_sphere().map_or((Vec3::ZERO, f32::INFINITY), |s| cull::mesh_sphere(&m, s));
        bins.entry(bin(c, r)).or_default().0.push((m, c, r));
    }
    for s in sdfs {
        let (c, r) = cull::sdf_sphere(&s);
        bins.entry(bin(c, r)).or_default().1.push((s, c, r));
    }
    let round = |(mut meshes, sdfs): Bin, whole: bool| {
        meshes.sort_by_key(|m| m.0.mesh);
        let spheres = || meshes.iter().map(|m| (m.1, m.2)).chain(sdfs.iter().map(|s| (s.1, s.2)));
        let n = spheres().count().max(1) as f32;
        let center = if whole { spheres().map(|s| s.0).sum::<Vec3>() / n } else { Vec3::ZERO };
        let radius = if whole { spheres().map(|s| s.0.distance(center) + s.1).fold(0.0, f32::max) } else { f32::INFINITY };
        let (meshes, sdfs) = (meshes.into_iter().map(|m| m.0).collect(), sdfs.into_iter().map(|s| s.0).collect());
        Cell { center, radius, meshes, sdfs }
    };
    bins.into_iter().map(|(at, bin)| round(bin, at.is_some())).collect()
}

/// Keeps per-region instance caches and short-lived visual effects between frames.
#[derive(Default)]
pub struct ViewBuilder {
    static_cache: HashMap<ChunkKey, RegionCache>,
    effects: Vec<Effect>,
    /// Wall-clock seconds, drives effects.
    pub now: f64,
    /// The player has the picture hold still: heavy blows don't shake it.
    pub still: bool,
    /// Particles from events, born in the next built scene.
    pending_particles: Vec<rs::ParticleBurst>,
    /// Fractional particles owed per emitter: (object, emitter), where an object's own emitter
    /// is `u32::MAX` and a prop part's is its index.
    emit_carry: HashMap<(u32, u32), f32>,
    /// Meshes generated for prop parts.
    generated: GeneratedMeshes,
    /// Shockwaves: centre, radius, start (simulation seconds).
    shocks: Vec<(Vec3, f32, f32)>,
    /// Simulation time of the last built scene.
    last_time: Option<f32>,
    /// Shardfall drawing state (swing trails, emission carry).
    arpg: crate::arpg::ArpgView,
    /// Rippling water surfaces by zone, and dents waiting to drop into them (splashes and
    /// blasts: centre, radius, depth).
    water: HashMap<[i32; 6], crate::water::WaterSurface>,
    water_dents: Vec<(Vec3, f32, f32)>,
    /// Procedural materials in this view: stable rows, attached to every built scene. Shared
    /// while a frame is built, so assets drawn from game code (`assets::emit_asset`) use it too.
    materials: Arc<Mutex<MaterialTable>>,
    /// The player travelled: the next scene is another place.
    travelled: bool,
    /// Build everything, what is out of the picture too (to compare: the picture is the same).
    pub draw_all: bool,
    /// Objects of the next scene drawn just as given, in place of the frame's own of the same id
    /// or besides them: a player's hero played ahead of a shared world, the ghosts of a race.
    pub extra: Vec<RenderObject>,
}

/// Whether an object, its light, its particles or its shadow can be in the picture.
fn in_sight(sight: &cull::Sight, o: &RenderObject, shared: &PuppetDef) -> bool {
    // Fields that glow, emit or bend the air reach past the shape; so do a soft body's points,
    // a guard's sight cone and what a vehicle leaves behind.
    if o.soft.is_some() || o.cone.is_some() || o.vehicle.is_some() {
        return true;
    }
    let v = &o.visual;
    let light = v.light.as_ref().map_or(0.0, |l| l.radius * 1.5);
    let around = if v.particles.is_some() || v.distortion.is_some() { 8.0 } else { 0.0 };
    let body = match (&o.puppet, &o.prop) {
        // A creature with its reach, a weapon at arm's length, a leap over the ground.
        (Some(p), _) => 3.5 * p.def.as_deref().unwrap_or(shared).scale.max(1.0) + 1.0,
        (None, Some(p)) => p.reach(),
        (None, None) => v.shape.half_extents().length() + 1.0,
    };
    let r = body.max(light).max(around);
    sight.matters(o.pos, r)
}

/// An object between two ticks: shortest-arc interpolation of its pose from `was`.
pub fn between(was: Option<&RenderObject>, o: &RenderObject, alpha: f32) -> RenderObject {
    let mut obj = o.clone();
    // Large jumps (teleports, respawns) are not smoothed.
    let Some(p) = was.filter(|p| p.pos.distance_squared(o.pos) < 4.0) else { return obj };
    obj.pos = p.pos.lerp(o.pos, alpha);
    obj.rot = p.rot.slerp(o.rot, alpha);
    if let (Some(a), Some(b)) = (&p.soft, &mut obj.soft) {
        if a.points.len() == b.points.len() {
            for (q, pa) in b.points.iter_mut().zip(&a.points) {
                *q = pa.lerp(*q, alpha);
            }
        }
    }
    if let (Some(a), Some(b)) = (&p.puppet, &o.puppet) {
        obj.puppet = Some(PuppetFrame {
            state: a.state.lerp(&b.state, alpha),
            feet_offset: a.feet_offset + (b.feet_offset - a.feet_offset) * alpha,
            def: b.def.clone(),
            rig: match (&a.rig, &b.rig) {
                (Some(ra), Some(rb)) => Some(ra.lerp(rb, alpha)),
                _ => b.rig.clone(),
            },
            tint: b.tint,
            lean: b.lean.map(|q| a.lean.map_or(q, |was| was.slerp(q, alpha))),
        });
    }
    obj
}

impl ViewBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget particles owed and pending, so the next scene's emitters start in full swing
    /// (pair with `Renderer::clear_particles` when the subject changes).
    pub fn clear_particles(&mut self) {
        self.emit_carry.clear();
        self.pending_particles.clear();
    }

    /// The material table: intern a material here (`MaterialTable::resolve`) and give its
    /// `MatSlot::param(seed)` to the instances that wear it; every built scene carries the
    /// table.
    pub fn materials(&mut self) -> MutexGuard<'_, MaterialTable> {
        lock(&self.materials)
    }

    /// Turns simulation events into visual effects (explosions, dust).
    pub fn add_events(&mut self, events: &[SimEvent]) {
        for e in events {
            crate::fx::event_bursts(e, &mut self.pending_particles);
            if let SimEvent::Explosion { pos, radius } = e {
                self.shocks.push((*pos, radius * 3.5, self.last_time.unwrap_or(0.0)));
                self.water_dents.push((*pos, radius * 1.2, 0.22));
            }
            if let SimEvent::Splash { pos } = e {
                self.water_dents.push((*pos, 0.7, 0.12));
            }
            if let SimEvent::Destroyed { pos, size } = e {
                self.shocks.push((*pos, size.max(0.5) * 5.0, self.last_time.unwrap_or(0.0)));
            }
            match e {
                SimEvent::Slam { pos, radius } => self.shocks.push((*pos, radius * 2.5, self.last_time.unwrap_or(0.0))),
                SimEvent::Blast { pos, .. } => self.shocks.push((*pos, 4.0, self.last_time.unwrap_or(0.0))),
                _ => {}
            }
            match e {
                SimEvent::Explosion { pos, radius } => {
                    self.effects.push(Effect { kind: EffectKind::Explosion { radius: *radius }, pos: *pos, start: self.now })
                }
                SimEvent::Burst { pos, color, size } => self.effects.push(Effect {
                    kind: EffectKind::Flash { color: v3(*color), size: *size },
                    pos: *pos,
                    start: self.now,
                }),
                SimEvent::Land { pos, speed } if *speed > 6.0 => {
                    self.effects.push(Effect { kind: EffectKind::Dust, pos: *pos, start: self.now })
                }
                SimEvent::Hit { pos, .. } => self.effects.push(Effect {
                    kind: EffectKind::Burst { color: [1.0, 0.35, 0.2], up: 0.5 },
                    pos: *pos,
                    start: self.now,
                }),
                SimEvent::Splash { pos } => self.effects.push(Effect {
                    kind: EffectKind::Burst { color: [0.75, 0.88, 1.0], up: 2.5 },
                    pos: *pos + Vec3::Y * 0.3,
                    start: self.now,
                }),
                SimEvent::Break { pos } => self.effects.push(Effect {
                    kind: EffectKind::Burst { color: [0.85, 0.82, 0.75], up: 1.0 },
                    pos: *pos,
                    start: self.now,
                }),
                SimEvent::Bounce { pos } => self.effects.push(Effect {
                    kind: EffectKind::Burst { color: [1.0, 0.6, 0.75], up: 0.5 },
                    pos: *pos + Vec3::Y * 0.1,
                    start: self.now,
                }),
                SimEvent::Respawn { pos } => self.effects.push(Effect {
                    kind: EffectKind::Burst { color: [1.0, 1.0, 1.0], up: 1.5 },
                    pos: *pos + Vec3::Y * 0.4,
                    start: self.now,
                }),
                SimEvent::Travel { .. } => {
                    // What was in the air stays behind; what arrives with the player comes after.
                    self.effects.clear();
                    self.pending_particles.clear();
                    self.shocks.clear();
                    self.travelled = true;
                }
                _ => {}
            }
        }
    }

    fn emit_effects(&mut self, scene: &mut Scene) {
        let now = self.now;
        self.effects.retain(|e| now - e.start < 1.0);
        for e in &self.effects {
            let t = (now - e.start) as f32;
            match e.kind {
                EffectKind::Explosion { radius } => {
                    if t < 0.35 {
                        let grow = (t / 0.08).min(1.0);
                        let fade = 1.0 - ((t - 0.08) / 0.27).clamp(0.0, 1.0);
                        let r = radius * 0.85 * grow * fade.sqrt();
                        if r > 0.01 {
                            let mut s = SdfInstance::sphere(e.pos, r, Vec3::new(1.0, 0.62, 0.2));
                            s.style = Style::Unlit;
                            s.emissive = 2.0 * fade;
                            s.flags = rs::flags::NO_SHADOW | rs::flags::NO_CUT;
                            s.group = 0xfff0;
                            scene.sdfs.push(s);
                        }
                        scene.point_lights.push(rs::PointLight {
                            position: e.pos + Vec3::Y * 0.5,
                            color: Vec3::new(1.0, 0.6, 0.25) * 6.0 * fade,
                            radius: radius * 5.0,
                            shadows: false,
                            halo: true,
                        });
                    }
                    // Smoke puffs drifting up.
                    if t < 0.9 {
                        for k in 0..6 {
                            let a = k as f32 * 1.047 + e.pos.x;
                            let dir = Vec3::new(a.cos(), 0.6, a.sin());
                            let p = e.pos + dir * (radius * 0.9 * (t * 3.0).min(1.0)) + Vec3::Y * t * 1.2;
                            let r = radius * 0.35 * (1.0 - t / 0.9);
                            let mut s = SdfInstance::sphere(p, r.max(0.0), Vec3::splat(0.35));
                            s.flags = rs::flags::NO_SHADOW;
                            s.group = 0xfff1;
                            scene.sdfs.push(s);
                        }
                    }
                }
                EffectKind::Flash { color, size } => {
                    let long = 0.12 + 0.08 * size.min(2.0);
                    if t < long {
                        let fade = 1.0 - t / long;
                        let mut s = SdfInstance::sphere(e.pos, size * 0.32 * (0.5 + 0.5 * fade) * fade.sqrt(), color);
                        s.style = Style::Unlit;
                        s.emissive = 1.2 * fade;
                        s.flags = rs::flags::NO_SHADOW | rs::flags::NO_CUT;
                        s.group = 0xfff2;
                        scene.sdfs.push(s);
                        scene.point_lights.push(rs::PointLight {
                            position: e.pos + Vec3::Y * 0.3,
                            color: color * 2.2 * fade,
                            radius: 1.2 + size * 2.2,
                            shadows: false,
                            halo: false,
                        });
                    }
                }
                EffectKind::Burst { color, up } => {
                    if t < 0.45 {
                        for k in 0..8 {
                            let a = k as f32 * 0.785 + e.pos.x * 3.0;
                            let v = Vec3::new(a.cos() * 2.2, up + (k % 3) as f32 * 0.6, a.sin() * 2.2);
                            let p = e.pos + v * t - Vec3::Y * 5.0 * t * t;
                            let mut s = SdfInstance::sphere(p, 0.07 * (1.0 - t / 0.45), Vec3::from(color));
                            s.style = Style::Unlit;
                            s.emissive = 0.4;
                            s.flags = rs::flags::NO_SHADOW | rs::flags::NO_CUT;
                            s.group = 0xfff3;
                            scene.sdfs.push(s);
                        }
                    }
                }
                EffectKind::Dust => {
                    if t < 0.3 {
                        for k in 0..5 {
                            let a = k as f32 * 1.2566;
                            let p = e.pos + Vec3::new(a.cos(), 0.1, a.sin()) * (0.25 + t * 2.0);
                            let mut s = SdfInstance::sphere(p, 0.12 * (1.0 - t / 0.3), Vec3::splat(0.8));
                            s.flags = rs::flags::NO_SHADOW;
                            s.group = 0xfff2;
                            scene.sdfs.push(s);
                        }
                    }
                }
            }
        }
    }

    /// Water zones' surfaces: rippling meshes (stepped by `dt`), or flat slabs when ripples
    /// are off.
    fn water_surfaces(&mut self, scene: &mut Scene, curr: &RenderFrame, settings: &ViewSettings, dt: f32, to_sun: Vec3) {
        for w in self.water.values_mut() {
            w.used = false;
        }
        let ws =
            crate::water::WaterSettings { speed: settings.water_speed, fade: settings.water_fade, rain: settings.water_rain };
        let dents = std::mem::take(&mut self.water_dents);
        let zones: Vec<&Zone> = curr
            .statics
            .chunks
            .values()
            .flat_map(|c| c.zones.iter())
            .filter(|z| z.kind == ZoneKind::Water && z.color.is_some())
            .collect();
        for z in crate::water::merge_zones(&zones) {
            let Some(color) = z.color else { continue };
            let style = style_of(Look::Flat, settings.style);
            if !settings.water_ripples {
                let size = z.max - z.min;
                let top = Vec3::new((z.min.x + z.max.x) * 0.5, z.max.y - 0.04, (z.min.z + z.max.z) * 0.5);
                scene.meshes.push(MeshInstance {
                    mesh: MeshKey::Cube,
                    transform: Mat4::from_scale_rotation_translation(Vec3::new(size.x, 0.06, size.z), Quat::IDENTITY, top),
                    color: v3(color),
                    emissive: 0.0,
                    style,
                    flags: rs::flags::NO_SHADOW,
                    group: 1,
                    material: 0,
                    ext: Vec3::ZERO,
                });
                continue;
            }
            let w = self.water.entry(crate::water::zone_key(&z)).or_insert_with(|| crate::water::WaterSurface::new(&z));
            w.used = true;
            for &(p, r, d) in &dents {
                if (p.y - w.level()).abs() < r + 1.0 {
                    w.dent(p, r, d);
                }
            }
            w.step(dt, &ws, &curr.objects);
            scene.dynamic.push(rs::DynamicMesh {
                data: w.mesh(v3(color), to_sun),
                color: Vec3::ONE,
                emissive: 0.0,
                style,
                flags: rs::flags::NO_SHADOW,
                group: 1,
                material: 0,
            });
        }
        self.water.retain(|_, w| w.used);
    }

    /// The rippling water surface of the water zone around `p`, if there is one (tests,
    /// tools).
    pub fn water_at(&self, p: Vec3) -> Option<&crate::water::WaterSurface> {
        self.water.values().find(|w| (w.level() - p.y).abs() < 3.0 && w.contains(p))
    }

    /// A placed prop: its compiled parts, their lights, and their particles.
    pub(crate) fn emit_prop(
        &mut self,
        scene: &mut Scene,
        o: &RenderObject,
        prop: &PropFrame,
        settings: &ViewSettings,
        time: f32,
        dt: f32,
    ) {
        let compiled = &prop.parts;
        let scale = prop.scale;
        let at = |pos: Vec3| o.pos + o.rot * (pos * scale);
        let library = Library::current();
        {
            let mut table = lock(&self.materials);
            let mut surfaces = Surfaces { table: &mut table, library: &library, owner: &prop.owner, roles: &prop.roles };
            for (index, part) in compiled.parts.iter().enumerate().filter(|(_, part)| !part.hidden) {
                let (color, material) = surfaces.part(part, materials::seed(o.id.0, index as u32));
                emit_prim(scene, &mut self.generated, part, o, scale, settings.style, color, material);
            }
        }
        for (i, light) in compiled.lights.iter().enumerate() {
            let def = LightDef {
                color: role_hex(&light.color, &prop.roles).to_owned(),
                radius: light.radius * scale,
                intensity: light.intensity,
                flicker: light.flicker,
                pulse: light.pulse,
                shadows: light.shadows,
                offset: Vec3::ZERO,
            };
            scene.point_lights.push(crate::fx::light(&def, at(light.pos), time, o.id.0 as f32 * 1.7 + i as f32));
        }
        if settings.particles {
            for (i, fx) in compiled.fx.iter().enumerate() {
                let def = EmitterDef {
                    preset: fx.preset.clone(),
                    rate: fx.rate,
                    color: role_hex(&fx.color, &prop.roles).to_owned(),
                    size: fx.size * scale,
                    speed: fx.speed,
                    life: fx.life,
                    area: fx.area * scale,
                    offset: Vec3::ZERO,
                    ground: None,
                };
                self.emit_particles(scene, &def, at(fx.pos), (o.id.0, i as u32), dt);
            }
        }
    }

    /// One emitter's particles this frame; a new emitter starts in full swing.
    fn emit_particles(&mut self, scene: &mut Scene, e: &EmitterDef, pos: Vec3, key: (u32, u32), dt: f32) {
        let rate = crate::fx::emitter_rate(e);
        if !self.emit_carry.contains_key(&key) {
            let mut b = crate::fx::emitter_burst(e, pos, 0);
            b.count = (rate * b.life.1).min(800.0) as u32;
            b.prewarm = b.life.1;
            scene.particles.push(b);
        }
        let carry = self.emit_carry.entry(key).or_insert(0.0);
        *carry += rate * dt;
        let n = carry.floor();
        *carry -= n;
        if n >= 1.0 {
            scene.particles.push(crate::fx::emitter_burst(e, pos, n as u32));
        }
    }

    /// Builds the render scene. `alpha` in [0,1] blends `prev` -> `curr`.
    pub fn build(
        &mut self,
        prev: &RenderFrame,
        curr: &RenderFrame,
        alpha: f32,
        rig: &CameraRig,
        aspect: f32,
        settings: &ViewSettings,
        focus: Vec3,
    ) -> Scene {
        let alpha =
            if prev.live_edit_ticket != curr.live_edit_ticket || prev.studio_mode() != curr.studio_mode() { 1.0 } else { alpha };
        // Interpolated simulation time: animations and particles move smoothly between ticks.
        let time = (prev.time + (curr.time - prev.time) * alpha as f64) as f32;
        let new_place = std::mem::take(&mut self.travelled);
        let mut scene = Scene { camera: rig.data(aspect), time, new_place, ..Default::default() };
        let _frame = crate::assets::FrameScope::new(settings.style, self.materials.clone());
        // Screen shake (the game's big hits).
        if let Some(g) = curr.game.as_ref().filter(|_| !self.still) {
            let off = crate::arpg::shake_offset(g, time);
            if off != Vec3::ZERO {
                let mut shaken = rig.clone();
                shaken.target += off;
                scene.camera = shaken.data(aspect);
            }
        }
        let since = self.last_time.map(|t| (time - t).max(0.0)).unwrap_or(0.0);
        let dt = since.min(0.1);
        self.last_time = Some(time);
        self.generated.begin_frame();
        // A workshop edit or reload replaced the library: re-pack the rows it changed.
        let library = Library::current();
        {
            let mut table = lock(&self.materials);
            table.sync(&library);
            table.set_detail(settings.material_detail);
        }
        scene.post.bloom = settings.bloom;
        scene.post.bloom_threshold = settings.bloom_threshold;
        scene.post.distortion = settings.distortion;
        scene.post.gi = settings.gi;
        let f = &settings.filter;
        scene.filter = rs::FilterSettings {
            pixelate: f.pixelate,
            curvature: f.curvature,
            scanlines: f.scanlines,
            scanline_px: f.scanline_px,
            dither: f.dither,
            levels: f.levels,
            palette: f.palette as u32,
            split: f.split,
            temperature: f.temperature,
            tint: f.tint,
            contrast: f.contrast,
            brightness: f.brightness,
            vignette: f.vignette,
            grain: f.grain,
            chroma: f.chroma,
            saturation: f.saturation,
            pixel_art: f.pixel_art,
            pixel_levels: f.pixel_levels,
            pixel_outline: f.pixel_outline,
            color_part: f.color_on.part(),
            grade_part: f.grade_on.part(),
            scanline_part: f.scanlines_on.part(),
            grain_part: f.grain_on.part(),
            chroma_part: f.chroma_on.part(),
            stylize: f.stylize.stylize(),
            stylize_size: f.stylize_size,
            stylize_mix: f.stylize_mix,
            stylize_color: f.stylize_color,
            stylize_part: f.stylize_on.part(),
            ..Default::default()
        };
        scene.post.haze = settings.haze;
        scene.post.haze_height = settings.haze_height;
        scene.post.shafts = settings.shafts;
        scene.post.shafts_forward = settings.shafts_forward;
        scene.post.halos = settings.halos;
        if settings.particles {
            scene.particles = std::mem::take(&mut self.pending_particles);
        } else {
            self.pending_particles.clear();
        }
        self.shocks.retain(|s| time - s.2 < 0.7 && time >= s.2);
        for &(pos, radius, start) in &self.shocks {
            scene.distortions.push(rs::Distortion {
                pos,
                radius,
                strength: 0.35,
                kind: rs::DistortKind::Ring,
                progress: ((time - start) / 0.7).clamp(0.0, 1.0),
            });
        }

        let l = &settings.light;
        let (el, az) = (l.sun_elevation.to_radians(), l.sun_azimuth.to_radians());
        let to_sun = Vec3::new(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos());
        scene.sun.direction = -to_sun;
        let tint = |hex: &str, own: Vec3| Color::try_hex(hex).map_or(own, v3);
        scene.sun.color = tint(&l.sun_color, Vec3::new(1.0, 0.95, 0.86)) * l.sun_intensity;
        scene.sun.shadows = l.shadows;
        scene.sun.shadow_radius = l.shadow_radius;
        scene.sun.shadow_center = rig.center();
        scene.ambient.sky = tint(&l.sky_color, scene.ambient.sky) * l.ambient;
        scene.ambient.ground = tint(&l.ground_color, scene.ambient.ground) * l.ambient;
        scene.clear_color = v3(Color::try_hex(&settings.sky).unwrap_or(Color::hex("#8fb8d8")));
        scene.sky = Color::try_hex(&settings.sky_top).map(|top| rs::Sky { top: v3(top), stars: settings.stars });
        // Smoke and dust take the light they are in: pale in the sun, dim underground.
        let light = (scene.ambient.sky + scene.ambient.ground) * 0.5 + scene.sun.color * 0.5;
        for b in scene.particles.iter_mut().filter(|b| !b.additive) {
            for c in [&mut b.color0, &mut b.color1] {
                *c = (c.truncate() * light).extend(c.w);
            }
        }

        scene.style = rs::StyleSettings {
            flat_shadow: settings.flat_shadow,
            cel_bands: settings.cel_bands,
            rim: settings.rim,
            specular: settings.specular,
        };
        scene.post.outlines = settings.outlines;
        scene.post.outline_part = settings.outlines_on.part();
        scene.post.outline_px = settings.outline_px;
        scene.post.outline_darken = settings.outline_darken;
        scene.post.exposure = settings.exposure;
        scene.post.saturation = settings.saturation;
        scene.post.tonemap = match settings.tonemap {
            TonemapChoice::Clamp => Tonemap::Clamp,
            TonemapChoice::SoftKnee => Tonemap::SoftKnee,
            TonemapChoice::Aces => Tonemap::Aces,
        };
        let c = &settings.cutaway;
        let feet = curr
            .player
            .and_then(|id| curr.objects.iter().find(|o| o.id == id))
            .and_then(|o| o.puppet.as_ref().map(|p| focus - Vec3::Y * p.feet_offset))
            .unwrap_or(focus);
        // A game's own camera opens the walls only from above: through somebody's eyes or over a shoulder a house
        // has its roof, and what stands in front is what one looks at.
        let eye = scene.camera.eye;
        let (above, apart) = match rig.own {
            Some(_) => (eye.y > feet.y + c.cut_above, eye.distance(feet + Vec3::Y * 0.9) > 1.2),
            None => (true, true),
        };
        scene.cutaway = rs::Cutaway {
            focus: feet + Vec3::Y * 0.9,
            // The pavilion's plaza is open sky: nothing over the player to hide, and the rift
            // into Shardfall stands taller than the cut.
            height_cut: c.height_cut && above && curr.focus_is_player && curr.hud.plaza.is_none(),
            cut_height: feet.y + c.cut_above,
            cut_radius: c.cut_radius,
            fade: c.fade && apart && curr.focus_is_player,
            fade_radius: c.fade_radius,
            // Low cameras look through walls: cut away everything in front of the player.
            front_cut: if c.front_cut && rig.own.is_none() && curr.focus_is_player && rig.current().tilt < c.front_cut_below {
                0.9
            } else {
                0.0
            },
            // Kerbs, steps and wall stubs up to this height stay too: walls cut down to a
            // floor plan, rather than a hole into the sky.
            keep_below: feet.y + 0.25,
        };
        // The haze lies on the ground the player stands on.
        scene.post.haze_base = feet.y;
        let wa = settings.wind_angle.to_radians();
        scene.wind = rs::Wind {
            direction: glam::Vec2::new(wa.sin(), -wa.cos()),
            strength: settings.wind,
            gusts: settings.wind_gusts,
            pusher: feet,
            push_radius: if settings.grass_push && curr.focus_is_player { 0.9 } else { 0.0 },
        };
        // A transition playing over and over (to look at one): it closes on the player.
        let tf = &settings.filter;
        if let (true, Some(kind)) = (tf.transition_demo, tf.transition.kind()) {
            scene.filter.transition = transition_loop(time, tf.transition_time);
            scene.filter.transition_kind = kind;
            scene.filter.transition_center = screen_uv(&scene.camera, feet + Vec3::Y * 0.9);
        }

        // What the picture can hold: the rest is not worked out.
        let sight = cull::Sight::new(&scene.camera, scene.sun.shadows.then_some(scene.sun.direction), scene.cutaway.focus)
            .or_all(self.draw_all);
        // Static geometry (cached per region version).
        self.static_cache.retain(|k, _| curr.statics.chunks.contains_key(k));
        let materials = lock(&self.materials).instance_generation();
        // A level's blocks wear its theme's materials in its colours (`$floor` → the theme's).
        let palette_map = curr.game.as_ref().and_then(|g| g.level.as_ref()).map(|l| &l.mood.palette);
        let roles: Vec<(&str, &str)> =
            palette_map.into_iter().flatten().map(|(role, hex)| (role.as_str(), hex.as_str())).collect();
        let palette = palette_hash(&roles);
        for (key, chunk) in &curr.statics.chunks {
            let fresh = self.static_cache.get(key).is_some_and(|c| {
                c.version == chunk.version && c.style == settings.style && c.materials == materials && c.palette == palette
            });
            if !fresh {
                let mut table = lock(&self.materials);
                let mut sdfs = Vec::new();
                let mut lights = Vec::new();
                let mut list = Vec::with_capacity(chunk.blocks.len());
                for b in chunk.blocks.iter().filter(|b| b.alive) {
                    // Blocks are world-mapped with seed 0, so neighbours (4 m floor tiles) join.
                    let material = b
                        .material
                        .as_deref()
                        .map_or(0, |name| static_material(&mut table, &library, name, MapMode::World, 0, &roles));
                    let size = b.max - b.min;
                    let (mesh, scale, ext) = if b.has(block_flags::ROUNDED) {
                        (MeshKey::rounded_box(size * 0.5, (size.min_element() * 0.2).min(0.15)), Vec3::ONE, size * 0.5)
                    } else {
                        (MeshKey::Cube, size, Vec3::ZERO)
                    };
                    list.push(MeshInstance {
                        mesh,
                        transform: Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, b.center()),
                        color: if b.has(block_flags::CRACKED) { v3(b.color) * 0.55 } else { v3(b.color) },
                        emissive: 0.0,
                        style: style_of(b.look, settings.style),
                        flags: 0,
                        group: 1,
                        material,
                        ext,
                    });
                }
                for l in &chunk.ladders {
                    emit_ladder(&mut list, l, style_of(Look::Cel, settings.style));
                }
                for d in &chunk.decor {
                    let style = style_of(d.look, settings.style);
                    let material = d.material.as_deref().map_or(0, |name| {
                        let map = if matches!(d.shape, Shape::Cylinder { .. } | Shape::Capsule { .. }) {
                            MapMode::Axis
                        } else {
                            MapMode::Object
                        };
                        // Decor has no entity: its position seeds it.
                        let at = d.pos.to_array().map(f32::to_bits);
                        let seed = materials::seed(at[0] ^ at[2].rotate_left(16), at[1]);
                        static_material(&mut table, &library, name, map, seed, &roles)
                    });
                    match d.sway {
                        Sway::Grass => list.push(grass_tuft(&d.shape, d.pos, d.rot, v3(d.color), style, material)),
                        sway => {
                            let flags = if sway == Sway::Leaves { rs::flags::SWAY } else { 0 };
                            emit_shape(
                                &mut list,
                                &mut sdfs,
                                &mut lights,
                                &d.shape,
                                d.pos,
                                d.rot,
                                v3(d.color),
                                d.emissive,
                                style,
                                1,
                                flags,
                                material,
                            );
                        }
                    }
                }
                for z in &chunk.zones {
                    emit_zone(&mut list, z, settings.style);
                }
                // Baked props draw as placed copies do, into a scratch scene the cache keeps.
                let mut baked = Scene::default();
                let mut prop_lights = Vec::new();
                let mut generated = GeneratedMeshes { built: std::mem::take(&mut self.generated.built), sent: HashSet::new() };
                for (index, p) in chunk.props.iter().enumerate() {
                    let Some(parts) = p.parts() else { continue };
                    let id = baked_id(*key, index);
                    let o = RenderObject {
                        id: pav_core::EntityId(id),
                        pos: p.pos,
                        rot: p.rot,
                        visual: pav_core::shape::Visual::new(Shape::Sphere { radius: 0.0 }, Color::WHITE),
                        prop: None,
                        puppet: None,
                        pulse: -1.0,
                        soft: None,
                        vehicle: None,
                        cone: None,
                        scenery: false,
                    };
                    let mut surfaces = Surfaces { table: &mut table, library: &library, owner: &p.asset, roles: &chunk.palette };
                    for (i, part) in parts.parts.iter().enumerate().filter(|(_, part)| !part.hidden) {
                        let (color, material) = surfaces.part(part, materials::seed(id, i as u32));
                        emit_prim(&mut baked, &mut generated, part, &o, p.scale, settings.style, color, material);
                    }
                    for (i, light) in parts.lights.iter().enumerate() {
                        let def = LightDef {
                            color: role_hex(&light.color, &chunk.palette).to_owned(),
                            radius: light.radius * p.scale,
                            intensity: light.intensity,
                            flicker: light.flicker,
                            pulse: light.pulse,
                            shadows: light.shadows,
                            offset: Vec3::ZERO,
                        };
                        prop_lights.push((def, p.pos + p.rot * (light.pos * p.scale), id as f32 * 1.7 + i as f32));
                    }
                }
                self.generated.built = generated.built;
                list.append(&mut baked.meshes);
                sdfs.append(&mut baked.sdfs);
                lights.append(&mut baked.point_lights);
                let custom = baked
                    .custom_meshes
                    .into_iter()
                    .filter_map(|(mesh, data)| match mesh {
                        MeshKey::Custom(key) => Some((key, data)),
                        _ => None,
                    })
                    .collect();
                let terrain = chunk.terrain.as_ref().map(|t| {
                    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                    for x in [t.cx as i64 as u64, t.cz as i64 as u64, chunk.version] {
                        h = (h ^ x).wrapping_mul(0x0100_0000_01b3);
                    }
                    (MeshKey::Custom(h), Arc::new(terrain_mesh(t)))
                });
                self.static_cache.insert(
                    *key,
                    RegionCache {
                        version: chunk.version,
                        style: settings.style,
                        materials,
                        palette,
                        cells: cells(list, sdfs),
                        lights,
                        walls: walls_of(chunk),
                        terrain,
                        custom,
                        prop_lights,
                    },
                );
            }
        }
        let lamps = self.static_cache.values().flat_map(|c| {
            let props = c.prop_lights.iter().filter(|(def, ..)| def.shadows).map(|(def, pos, _)| (*pos + def.offset, def.radius));
            c.lights.iter().filter(|l| l.shadows).map(|l| (l.position, l.radius)).chain(props)
        });
        let carried = curr
            .objects
            .iter()
            .filter_map(|o| o.visual.light.as_ref().filter(|l| l.shadows).map(|l| (o.pos + l.offset, l.radius)));
        let sight = sight.with_lamps(lamps.chain(carried), scene.cutaway.focus);
        for (key, chunk) in &curr.statics.chunks {
            for l in &chunk.labels {
                emit_label(&mut scene.texts, l, rig);
            }
            for z in chunk.zones.iter().filter(|z| !z.label.is_empty() || (z.kind == ZoneKind::Start && z.color.is_some())) {
                let text = if !z.label.is_empty() { z.label.clone() } else { "START".into() };
                let (w, d) = (z.max.x - z.min.x, z.max.z - z.min.z);
                // Light text on dark markings, dark text on light ones (or on the bare floor).
                let lum = z.color.map(|c| 0.2126 * c.0[0] + 0.7152 * c.0[1] + 0.0722 * c.0[2]).unwrap_or(1.0);
                let size = z.label_size.unwrap_or_else(|| {
                    // Fit the text along the zone's long side (about 0.58 em per letter).
                    let fit = 0.92 * w.max(d) / (0.58 * text.chars().count().max(1) as f32);
                    (w.min(d) * 0.32).clamp(0.35, 0.7).min(fit).max(0.2)
                });
                let label = Label {
                    text,
                    pos: z.floor_center() + Vec3::Y * 0.035,
                    size,
                    color: if lum > 0.45 { Color::hex("#1d1f24") } else { Color::hex("#f6f3ea") },
                    mode: LabelMode::Floor,
                    facing: Default::default(),
                    lean: 0.0,
                };
                emit_label(&mut scene.texts, &label, rig);
            }
            let c = &self.static_cache[key];
            if !c.walls.0.is_empty() {
                let mut print = std::hash::DefaultHasher::new();
                (scene.walls.print, c.walls.1).hash(&mut print);
                scene.walls.print = print.finish();
                scene.walls.parts.push(c.walls.0.clone());
            }
            for cell in c.cells.iter().filter(|cell| cell.radius.is_infinite() || sight.matters(cell.center, cell.radius)) {
                scene.meshes.extend_from_slice(&cell.meshes);
                scene.sdfs.extend_from_slice(&cell.sdfs);
            }
            scene.point_lights.extend(c.lights.iter().filter(|l| sight.sees(l.position, l.radius)));
            for (mesh, data) in &c.custom {
                if self.generated.sent.insert(*mesh) {
                    scene.custom_meshes.push((MeshKey::Custom(*mesh), data.clone()));
                }
            }
            for (def, pos, phase) in c.prop_lights.iter().filter(|(def, pos, _)| sight.sees(*pos, def.radius * 1.5)) {
                scene.point_lights.push(crate::fx::light(def, *pos, time, *phase));
            }
            if let Some((mk, data)) = &c.terrain {
                scene.custom_meshes.push((*mk, data.clone()));
                scene.meshes.push(MeshInstance {
                    mesh: *mk,
                    transform: Mat4::IDENTITY,
                    color: Vec3::ONE,
                    emissive: 0.0,
                    style: style_of(Look::Cel, settings.style),
                    flags: rs::flags::CUT_VERTEX,
                    group: 1,
                    material: 0,
                    ext: Vec3::ZERO,
                });
            }
        }
        // Water catches up on longer gaps too (tools render a frame now and then).
        self.water_surfaces(&mut scene, curr, settings, since.min(0.5), to_sun);
        // Everything so far is the environment; objects come next.
        let env_end = (scene.meshes.len(), scene.sdfs.len(), scene.dynamic.len());
        scene.fog = rs::Fog {
            enabled: settings.fog,
            center: rig.center(),
            start: settings.fog_start,
            end: settings.fog_end,
            color: scene.clear_color,
        };

        // Dynamic objects.
        let cam_fwd = scene.camera.forward;
        let now = self.now as f32;
        let mut live = Vec::new();
        let mut puppets = Vec::new();
        let mut scenery = Vec::new();
        let smooth = !(prev.live_edit_ticket != curr.live_edit_ticket || prev.studio_mode() != curr.studio_mode());
        let mut before = 0;
        let extra = std::mem::take(&mut self.extra);
        let besides = extra.iter().filter(|x| curr.objects.binary_search_by_key(&x.id, |o| o.id).is_err());
        for now_at in curr.objects.iter().chain(besides) {
            // (Both frames list objects by id.)
            while smooth && prev.objects.get(before).is_some_and(|p| p.id < now_at.id) {
                before += 1;
            }
            let was = prev.objects.get(before).filter(|p| smooth && p.id == now_at.id);
            let (was, now_at) = match extra.iter().find(|x| x.id == now_at.id) {
                Some(x) => (None, x),
                None => (was, now_at),
            };
            if !in_sight(&sight, now_at, &curr.puppet_def) && was.is_none_or(|p| !in_sight(&sight, p, &curr.puppet_def)) {
                continue;
            }
            let o = between(was, now_at, alpha);
            let v = &o.visual;
            if o.puppet.is_some() {
                puppets.push(o.id.0 + 2);
            }
            if o.scenery {
                scenery.push(o.id.0 + 2);
            }
            if let Some(c) = &o.cone {
                crate::vehicles::emit_cone(&mut scene, c, 0xfff8);
            }
            if let Some(l) = &v.light {
                scene.point_lights.push(crate::fx::light(l, o.pos, time, o.id.0 as f32 * 1.7));
            }
            if let Some(d) = &v.distortion {
                scene.distortions.push(crate::fx::distortion(d, o.pos, time));
            }
            if let (Some(e), true) = (&v.particles, settings.particles) {
                self.emit_particles(&mut scene, e, o.pos, (o.id.0, u32::MAX), dt);
                live.push(o.id.0);
            }
            if let Some(s) = &o.soft {
                emit_soft(&mut scene, &o, s, settings.style);
                continue;
            }
            match &o.puppet {
                Some(p) => {
                    let def = p.def.as_deref().unwrap_or(&curr.puppet_def);
                    let (sdfs, meshes) = (scene.sdfs.len(), scene.meshes.len());
                    emit_puppet(&mut scene, def, &o, p, cam_fwd, settings.style);
                    // Through its own eyes nobody sees themselves, but for their shadow.
                    let from = scene.camera.eye - (o.pos - Vec3::Y * p.feet_offset);
                    let tall = 2.0 * p.feet_offset;
                    if rig.own.is_some() && from.x.hypot(from.z) < 0.5 && (0.0..tall + 0.5).contains(&from.y) {
                        scene.sdfs[sdfs..].iter_mut().for_each(|s| s.flags |= rs::flags::ONLY_SHADOW);
                        scene.meshes[meshes..].iter_mut().for_each(|m| m.flags |= rs::flags::ONLY_SHADOW);
                        continue;
                    }
                    // A small hitbox (bullet hell) shows as a glowing dot of its true size over
                    // the head: hits test a vertical column of that radius.
                    let hitbox = curr.config.movement.hitbox;
                    if Some(o.id) == curr.player && hitbox < pav_core::character::RADIUS * 0.6 {
                        let top = o.pos + Vec3::Y * (p.feet_offset + 0.3);
                        scene.sdfs.push(rs::SdfInstance {
                            a: top,
                            b: top,
                            ra: hitbox.max(0.06),
                            rb: hitbox.max(0.06),
                            color: Vec3::new(1.0, 0.35, 0.6),
                            emissive: 2.0,
                            style: Style::Unlit,
                            flags: rs::flags::NO_SHADOW | rs::flags::NO_CUT,
                            group: o.id.0 + 2,
                            material: 0,
                        });
                    }
                }
                None => {
                    match &o.prop {
                        Some(prop) => {
                            self.emit_prop(&mut scene, &o, prop, settings, time, dt);
                            live.push(o.id.0);
                        }
                        None => emit_object(&mut scene, &o, settings.style, now, 0),
                    }
                    if let Some(v) = &o.vehicle {
                        crate::vehicles::emit_vehicle(
                            &mut scene,
                            &o,
                            v,
                            style_of(o.visual.look, settings.style),
                            settings.particles,
                        );
                    }
                }
            }
        }
        if let Some(creature) = crate::creatures::interpolate(prev, curr, alpha) {
            puppets.push(creature.id.0 + 2);
            if let Err(error) = crate::creatures::emit(&mut scene, &creature, style_of(Look::Lit, settings.style)) {
                eprintln!("creature preview: {error}");
            }
        }
        self.emit_carry.retain(|(id, _), _| live.contains(id));
        if let Some(g) = &curr.game {
            self.arpg.emit(&mut scene, curr, g, alpha, time, dt, settings.particles, cam_fwd);
        }
        // Projectiles: drawn where they are between ticks (they move in straight lines).
        let back = (1.0 - alpha) * curr.dt;
        for p in &curr.projectiles {
            let mut sd = SdfInstance::sphere(p.pos - p.vel * back, p.radius, v3(p.color));
            sd.style = Style::Unlit;
            sd.emissive = 0.6;
            sd.flags = rs::flags::NO_SHADOW | rs::flags::NO_CUT;
            sd.group = 0x7f1;
            scene.sdfs.push(sd);
        }
        self.emit_effects(&mut scene);
        emit_held(&mut scene, prev, curr, alpha);
        scenery.sort_unstable();
        mark_objects(&mut scene, env_end, &scenery);
        if settings.style == StyleOverride::PerObject {
            restyle_parts(&mut scene, settings.style_objects, settings.style_environment);
        }
        if f.pixel_art > 1.0 {
            let hero = curr.player.map(|p| p.0 + 2);
            mark_pixel_art(&mut scene, |g, flags| match f.pixel_target {
                PixelTarget::All => true,
                PixelTarget::Characters => puppets.contains(&g),
                PixelTarget::Hero => Some(g) == hero,
                PixelTarget::Others => puppets.contains(&g) && Some(g) != hero,
                PixelTarget::World => !puppets.contains(&g),
                PixelTarget::Entity => g == f.pixel_entity as u32 + 2,
                PixelTarget::Objects => flags & rs::flags::OBJECT != 0,
                PixelTarget::Environment => flags & rs::flags::OBJECT == 0,
            });
        }
        lock(&self.materials).attach(&mut scene);
        scene
    }
}

/// Flags the characters and objects: every instance emitted after the environment (`from`:
/// meshes, SDFs, dynamic meshes) except fixed scenery (outline groups in `scenery`, sorted).
fn mark_objects(scene: &mut Scene, from: (usize, usize, usize), scenery: &[u32]) {
    let object = |g: u32| scenery.binary_search(&g).is_err();
    for m in &mut scene.meshes[from.0..] {
        if object(m.group) {
            m.flags |= rs::flags::OBJECT;
        }
    }
    for s in &mut scene.sdfs[from.1..] {
        if object(s.group) {
            s.flags |= rs::flags::OBJECT;
        }
    }
    for d in &mut scene.dynamic[from.2..] {
        if object(d.group) {
            d.flags |= rs::flags::OBJECT;
        }
    }
}

/// Gives the characters and objects, and the environment, a surface style of their own
/// (unlit markers, decals and glows keep theirs).
fn restyle_parts(scene: &mut Scene, objects: StyleOverride, environment: StyleOverride) {
    if objects == StyleOverride::PerObject && environment == StyleOverride::PerObject {
        return;
    }
    let pick = |style: Style, flags: u32| -> Style {
        let ov = if flags & rs::flags::OBJECT != 0 { objects } else { environment };
        match (style, ov) {
            (Style::Unlit | Style::Rift, _) | (_, StyleOverride::PerObject) => style,
            (_, StyleOverride::Flat) => Style::Flat,
            (_, StyleOverride::Cel) => Style::Cel,
            (_, StyleOverride::Lit) => Style::Lit,
        }
    };
    for m in &mut scene.meshes {
        m.style = pick(m.style, m.flags);
    }
    for s in &mut scene.sdfs {
        s.style = pick(s.style, s.flags);
    }
    for d in &mut scene.dynamic {
        d.style = pick(d.style, d.flags);
    }
}

/// Flags every instance that passes `pick` (outline group, flags) as pixel art (groups are
/// the entity id + 2 for objects and characters, 1 for level geometry).
fn mark_pixel_art(scene: &mut Scene, pick: impl Fn(u32, u32) -> bool) {
    for m in &mut scene.meshes {
        if pick(m.group, m.flags) {
            m.flags |= rs::flags::PIXEL;
        }
    }
    for s in &mut scene.sdfs {
        if pick(s.group, s.flags) {
            s.flags |= rs::flags::PIXEL;
        }
    }
    for d in &mut scene.dynamic {
        if pick(d.group, d.flags) {
            d.flags |= rs::flags::PIXEL;
        }
    }
}

/// A soft body: a deforming surface with smooth normals, or a rope of rounded cones.
fn emit_soft(scene: &mut Scene, o: &RenderObject, s: &pav_core::frame::SoftView, ov: StyleOverride) {
    let color = v3(o.visual.color);
    let style = style_of(o.visual.look, ov);
    let group = o.id.0 + 2;
    if !s.surface.is_empty() {
        let mut normals = vec![Vec3::ZERO; s.points.len()];
        for t in s.surface.iter() {
            let [a, b, c] = t.map(|i| i as usize);
            if a >= s.points.len() || b >= s.points.len() || c >= s.points.len() {
                continue;
            }
            let n = (s.points[b] - s.points[a]).cross(s.points[c] - s.points[a]);
            normals[a] += n;
            normals[b] += n;
            normals[c] += n;
        }
        let vertices = s
            .points
            .iter()
            .zip(&normals)
            .map(|(p, n)| Vertex {
                pos: p.to_array(),
                normal: n.normalize_or(Vec3::Y).to_array(),
                uv: [0.0, 0.0],
                color: [1.0; 4],
            })
            .collect();
        let indices = s.surface.iter().flat_map(|t| t.iter().copied()).filter(|i| (*i as usize) < s.points.len()).collect();
        scene.dynamic.push(rs::DynamicMesh {
            data: MeshData { vertices, indices },
            color,
            emissive: o.visual.emissive,
            style,
            flags: if s.two_sided { rs::flags::TWO_SIDED } else { 0 },
            group,
            material: 0,
        });
    }
    let r = s.radius.max(0.02);
    for seg in s.segments.iter() {
        let (a, b) = (seg[0] as usize, seg[1] as usize);
        if a < s.points.len() && b < s.points.len() {
            scene.sdfs.push(SdfInstance {
                a: s.points[a],
                b: s.points[b],
                ra: r,
                rb: r,
                color,
                emissive: 0.0,
                style,
                flags: 0,
                group,
                material: 0,
            });
        }
    }
}

/// Floor markings, water surfaces and checkpoint flags for a zone.
fn emit_zone(list: &mut Vec<MeshInstance>, z: &Zone, ov: StyleOverride) {
    let Some(color) = z.color else { return };
    let size = z.max - z.min;
    let mut push = |center: Vec3, scale: Vec3, color: Vec3, style: Style, flags: u32| {
        list.push(MeshInstance {
            mesh: MeshKey::Cube,
            transform: Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, center),
            color,
            emissive: 0.0,
            style,
            flags,
            group: 1,
            material: 0,
            ext: Vec3::ZERO,
        })
    };
    let floor = Vec3::new((z.min.x + z.max.x) * 0.5, z.min.y + 0.012, (z.min.z + z.max.z) * 0.5);
    let decal = Vec3::new(size.x - 0.08, 0.02, size.z - 0.08);
    match z.kind {
        // Water surfaces ripple: `ViewBuilder::water_surfaces` draws them every frame.
        ZoneKind::Water => {}
        ZoneKind::Finish => {
            // Checkerboard.
            let n = ((size.x / 0.5).round() as i32).max(1);
            let m = ((size.z / 0.5).round() as i32).max(1);
            let (cw, cd) = (size.x / n as f32, size.z / m as f32);
            for i in 0..n {
                for j in 0..m {
                    let c = if (i + j) % 2 == 0 { v3(color) } else { Vec3::splat(0.02) };
                    let p = Vec3::new(z.min.x + (i as f32 + 0.5) * cw, floor.y, z.min.z + (j as f32 + 0.5) * cd);
                    push(p, Vec3::new(cw, 0.02, cd), c, Style::Flat, rs::flags::NO_SHADOW);
                }
            }
        }
        ZoneKind::Checkpoint => {
            push(floor, decal, v3(color), style_of(Look::Flat, ov), rs::flags::NO_SHADOW);
            // A little flag on a pole at the zone's corner.
            let base = Vec3::new(z.min.x + 0.15, z.min.y, z.min.z + 0.15);
            push(base + Vec3::Y * 0.8, Vec3::new(0.05, 1.6, 0.05), Vec3::splat(0.2), Style::Cel, 0);
            push(base + Vec3::new(0.2, 1.42, 0.0), Vec3::new(0.38, 0.26, 0.03), v3(color), Style::Cel, 0);
        }
        _ => push(floor, decal, v3(color), style_of(Look::Flat, ov), rs::flags::NO_SHADOW),
    }
}

/// A label as renderer text, oriented for the current camera.
fn emit_label(out: &mut Vec<Text3d>, l: &Label, rig: &CameraRig) {
    let (fwd, right) = rig.ground_axes();
    let (r, u) = match l.mode {
        LabelMode::Floor => (right, fwd),
        LabelMode::Wall => {
            let n = l.facing.dir();
            let (s, c) = l.lean.to_radians().sin_cos();
            // Leaning back: the top tips away from the reader.
            (Vec3::Y.cross(n).normalize_or(Vec3::X), Vec3::Y * c - n * s)
        }
        LabelMode::Billboard => {
            let f = rig.forward();
            let r = f.cross(Vec3::Y).normalize_or(right);
            (r, r.cross(f).normalize_or(Vec3::Y))
        }
    };
    out.push(Text3d {
        text: l.text.clone(),
        origin: l.pos,
        right: r,
        up: u,
        size: l.size,
        color: v3(l.color),
        anchor: Anchor::Center,
        flags: 0,
        weight: 0.04,
    });
}

/// Ladder: two rails and rungs against the wall.
fn emit_ladder(list: &mut Vec<MeshInstance>, l: &Ladder, style: Style) {
    let f = l.facing.dir();
    let lat = Vec3::new(-f.z, 0.0, f.x);
    let c = l.center();
    let depth = (l.max - l.min).dot(f.abs());
    let width = (l.max - l.min).dot(lat.abs());
    let wall_side = c + f * (depth * 0.5 - 0.07);
    let color = v3(l.color);
    let h = l.max.y - l.min.y + 0.5;
    let mut push = |center: Vec3, size: Vec3| {
        list.push(MeshInstance {
            mesh: MeshKey::Cube,
            transform: Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, center),
            color,
            emissive: 0.0,
            style,
            flags: 0,
            group: 3,
            material: 0,
            ext: Vec3::ZERO,
        })
    };
    let rail = |s: f32| wall_side + lat * s * (width * 0.5 - 0.04);
    for s in [-1.0f32, 1.0] {
        let p = rail(s);
        let size = lat.abs() * 0.07 + f.abs() * 0.07 + Vec3::Y * h;
        push(Vec3::new(p.x, l.min.y + h * 0.5, p.z), size);
    }
    let mut y = l.min.y + 0.3;
    while y < l.max.y + 0.3 {
        let size = lat.abs() * (width - 0.08) + f.abs() * 0.05 + Vec3::Y * 0.05;
        push(Vec3::new(wall_side.x, y, wall_side.z), size);
        y += 0.3;
    }
}

fn emit_puppet(scene: &mut Scene, def: &PuppetDef, o: &RenderObject, p: &PuppetFrame, cam_fwd: Vec3, ov: StyleOverride) {
    let feet = o.pos - Vec3::Y * p.feet_offset;
    let style = style_of(def.look, ov);
    // Characters are never sliced by the cutaway.
    let flags = rs::flags::NO_CUT;
    let (tint, wash) = p.tint.map(|(c, k)| (Vec3::from(c), k)).unwrap_or((Vec3::ONE, 0.0));
    // An imported figure stands in for the puppet's parts (a figure that does not load: the puppet).
    if !def.figure.is_empty()
        && def.body == pav_core::puppet::BodyPlan::Biped
        && crate::assets::emit_figure_for(scene, def, &p.state, feet, o.id.0, (wash > 0.0).then_some((tint, wash))).is_ok()
    {
        return;
    }
    let (parts, span) = pav_core::puppet::pose_ex(def, &p.state, p.rig.as_ref(), feet, cam_fwd);
    // (A seated rider leans as a whole with what they ride.)
    let lean = |at: Vec3| p.lean.map_or(at, |q| feet + q * (at - feet));
    if let (false, Some((hand, tip))) = (def.weapon.asset.is_empty(), span) {
        held_asset(scene, &def.weapon.asset, lean(hand), lean(tip), o.id.0);
    }
    for part in parts {
        scene.sdfs.push(SdfInstance {
            a: lean(part.a),
            b: lean(part.b),
            ra: part.ra,
            rb: part.rb,
            color: v3(part.color).lerp(tint, wash),
            emissive: part.glow + wash * 0.6,
            style,
            flags,
            group: o.id.0 + 2,
            material: 0,
        });
    }
}

/// What a game holds in view (`Screen::hold`): drawn near and small, which looks the same and goes into no wall.
fn emit_held(scene: &mut Scene, prev: &RenderFrame, curr: &RenderFrame, alpha: f32) {
    const NEAR: f32 = 0.25;
    let held = |f: &'_ RenderFrame| f.hud.screen.as_ref().map(|s| s.held.clone()).unwrap_or_default();
    let (was, now) = (held(prev), held(curr));
    let (eye, ahead) = (scene.camera.eye, scene.camera.forward);
    let up = scene.camera.view.row(1).truncate();
    let right = ahead.cross(up);
    // (A model's front is +z, its +x then lies on the left.)
    let frame = Quat::from_mat3(&glam::Mat3::from_cols(-right, up, ahead));
    for (i, h) in now.iter().enumerate() {
        let (at, turn) = match was.get(i).filter(|w| w.asset == h.asset) {
            Some(w) => (w.at.lerp(h.at, alpha), w.turn.lerp(h.turn, alpha)),
            None => (h.at, h.turn),
        };
        let t = turn * std::f32::consts::PI / 180.0;
        let rot = frame * Quat::from_rotation_y(-t.x) * Quat::from_rotation_x(-t.y) * Quat::from_rotation_z(t.z);
        let grip = pav_core::props::resolve_parts(&h.asset, 0).ok().and_then(|p| p.sockets.get("grip").map(|s| s.pos));
        let pos = eye + (right * at.x + up * at.y + ahead * at.z - rot * grip.unwrap_or_default()) * NEAR;
        let (sdfs, meshes) = (scene.sdfs.len(), scene.meshes.len());
        let place = crate::assets::Placement { pos, rot, scale: NEAR, id: 0x7e00 + i as u32 };
        if let Err(e) = crate::assets::emit_asset(scene, &h.asset, place, 0, &Default::default()) {
            static SAID: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
            let mut said = SAID.lock().unwrap();
            if said.as_deref() != Some(e.as_str()) {
                log::warn!("Screen::hold: {e}");
                *said = Some(e);
            }
        }
        let alone = rs::flags::NO_SHADOW | rs::flags::NO_CUT;
        scene.sdfs[sdfs..].iter_mut().for_each(|s| s.flags |= alone);
        scene.meshes[meshes..].iter_mut().for_each(|m| m.flags |= alone);
    }
}

/// A library prop held in the hand (a look's `weapon.asset`): its `grip` socket at `hand`, the
/// socket's +y toward `tip`, at the prop's own size.
fn held_asset(scene: &mut Scene, name: &str, hand: Vec3, tip: Vec3, id: u32) {
    let Ok(parts) = pav_core::props::resolve_parts(name, 0) else { return };
    let (grip, turn) = parts.sockets.get("grip").map_or((Vec3::ZERO, Quat::IDENTITY), |s| (s.pos, s.rot));
    let rot = Quat::from_rotation_arc((turn * Vec3::Y).normalize_or(Vec3::Y), (tip - hand).normalize_or(Vec3::Y));
    let at = crate::assets::Placement::at(hand - rot * grip).rot(rot).id(id);
    // Names were checked when the look was read; a prop this build lacks is not drawn.
    let _ = crate::assets::emit_asset(scene, name, at, 0, &Default::default());
}

/// Adds one object's instances to the scene (props are drawn by `ViewBuilder::emit_prop`).
/// `material` is the instances' material word (`MatSlot::param(materials::seed(id, 0))`, or 0
/// for the plain colour).
pub fn emit_object(scene: &mut Scene, o: &RenderObject, ov: StyleOverride, now: f32, material: u32) {
    let v = &o.visual;
    let style = style_of(v.look, ov);
    let mut color = v3(v.color);
    let group = o.id.0 + 2;
    let mut v = v.clone();
    if o.pulse >= 0.0 {
        // Bomb fuse: blink faster as it runs out.
        let rate = 4.0 + 14.0 / (o.pulse + 0.25);
        if (now * rate).sin() > 0.0 {
            color = Vec3::new(1.0, 0.25, 0.15);
            v.emissive = 1.2;
            scene.point_lights.push(rs::PointLight {
                position: o.pos,
                color: Vec3::new(1.0, 0.2, 0.1) * 1.5,
                radius: 2.5,
                shadows: false,
                halo: true,
            });
        }
    }
    let v = &v;
    let mut lights = Vec::new();
    match v.sway {
        Sway::Grass => scene.meshes.push(grass_tuft(&v.shape, o.pos, o.rot, color, style, material)),
        sway => {
            // (The cutaway opens walls: what the player rides stays whole, as they do.)
            let whole = if o.vehicle.is_some() { rs::flags::NO_CUT } else { 0 };
            let flags = whole | if sway == Sway::Leaves { rs::flags::SWAY } else { 0 };
            emit_shape(
                &mut scene.meshes,
                &mut scene.sdfs,
                &mut lights,
                &v.shape,
                o.pos,
                o.rot,
                color,
                v.emissive,
                style,
                group,
                flags,
                material,
            );
        }
    }
    scene.point_lights.extend(lights);
}

/// A grass tuft filling a shape's box (it bends in the wind and away from the player; no
/// outline group, so a meadow does not turn into a mesh of outlines).
fn grass_tuft(shape: &Shape, pos: Vec3, rot: Quat, color: Vec3, style: Style, material: u32) -> MeshInstance {
    MeshInstance {
        mesh: MeshKey::Tuft,
        transform: Mat4::from_scale_rotation_translation(shape.half_extents() * 2.0, rot, pos),
        color,
        emissive: 0.0,
        style,
        flags: rs::flags::GRASS | rs::flags::TWO_SIDED | rs::flags::NO_SHADOW,
        group: 0,
        material,
        ext: Vec3::ZERO,
    }
}

/// Meshes generated for prop parts, kept by key and sent to the renderer once per frame.
#[derive(Default)]
pub(crate) struct GeneratedMeshes {
    pub(crate) built: HashMap<u64, Arc<MeshData>>,
    /// Keys this frame's scene already carries.
    pub(crate) sent: HashSet<u64>,
}

impl GeneratedMeshes {
    /// Meshes kept across frames before unused ones are dropped (the renderer keeps its own
    /// copies for 300 frames).
    const KEEP: usize = 256;

    fn begin_frame(&mut self) {
        if self.built.len() > Self::KEEP {
            let sent = &self.sent;
            self.built.retain(|key, _| sent.contains(key));
        }
        self.sent.clear();
    }

    fn key(&mut self, scene: &mut Scene, generated: &Generated) -> MeshKey {
        let key = MeshKey::Custom(generated.key);
        if self.sent.insert(generated.key) {
            let data = self.built.entry(generated.key).or_insert_with(|| Arc::new(mesh_data(&generated.build())));
            scene.custom_meshes.push((key, data.clone()));
        }
        key
    }
}

fn mesh_data(mesh: &GeomMesh) -> MeshData {
    MeshData {
        vertices: mesh
            .positions
            .iter()
            .zip(&mesh.normals)
            .enumerate()
            .map(|(i, (p, n))| {
                // A mesh part's own colours (linear), else white under the part's colour.
                let color = mesh.colors.get(i).map_or([1.0; 4], |c| [c.x, c.y, c.z, 1.0]);
                Vertex { pos: p.to_array(), normal: n.to_array(), uv: [0.0, 0.0], color }
            })
            .collect(),
        indices: mesh.indices.clone(),
    }
}

/// A colour as written, with a theme role (`$light`) through the copy's palette, else the
/// default one.
pub(crate) fn role_hex<'a>(color: &'a str, roles: &'a BTreeMap<String, String>) -> &'a str {
    match color.strip_prefix('$') {
        Some(_) => roles
            .get(color)
            .map(String::as_str)
            .unwrap_or_else(|| DEFAULT_ROLES.iter().find(|(role, _)| *role == color).map_or("#808080", |(_, hex)| *hex)),
        None => color,
    }
}

/// A part's linear colour: its role resolved, then its tint.
pub(crate) fn part_color(color: &str, tint: f32, roles: &BTreeMap<String, String>) -> Vec3 {
    v3(Color::hex(role_hex(color, roles))) * tint
}

/// A baked prop's stand-in entity id (its outline group and material seeds): its region and
/// index, hashed clear of real entity ids, so outlines part it from the floor and its
/// neighbours and its seeds stay put while the region is rebuilt.
fn baked_id(key: ChunkKey, index: usize) -> u32 {
    let (kind, a, b) = match key {
        ChunkKey::Chunk(x, z) => (0, x as i64 as u64, z as i64 as u64),
        ChunkKey::Room(id) => (1, id as u64, 0),
        ChunkKey::Hub => (2, 0, 0),
    };
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in [kind, a, b, index as u64] {
        h = (h ^ x).wrapping_mul(0x0100_0000_01b3);
    }
    0x4000_0000 | ((h ^ (h >> 32)) as u32 & 0x3fff_ffff)
}

/// The view's material table, also after a panic elsewhere left it poisoned.
pub(crate) fn lock(table: &Mutex<MaterialTable>) -> MutexGuard<'_, MaterialTable> {
    table.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The map to ask the table for: none when the material names its own (the row then follows
/// the library), else the surface's automatic one (world for blocks, axis for round parts).
fn auto_map(material: &pav_core::material::Material, auto: MapMode) -> Option<MapMode> {
    material.map.map_or(Some(auto), |_| None)
}

/// A static block's or decor's library material: its instance word (seed `seed`; world maps
/// take 0), or 0 for a plain or missing one. The material's own map wins over `auto`; its
/// layers' roles take the place's palette (`roles`, else the defaults).
fn static_material(
    table: &mut MaterialTable,
    library: &Library,
    name: &str,
    auto: MapMode,
    seed: u32,
    roles: &[(&str, &str)],
) -> u32 {
    match library.get(name) {
        Some(material) if !material.is_plain() => table.intern(name, material, auto_map(material, auto), roles).param(seed),
        _ => 0,
    }
}

/// A palette's hash for caches (0 for none).
fn palette_hash(roles: &[(&str, &str)]) -> u64 {
    use std::hash::{Hash, Hasher};
    if roles.is_empty() {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    roles.hash(&mut h);
    h.finish()
}

/// How one placed prop's parts find their materials: the view's table, the library, the
/// asset that owns its inline materials, and its palette.
pub(crate) struct Surfaces<'a> {
    pub table: &'a mut MaterialTable,
    pub library: &'a Library,
    pub owner: &'a str,
    pub roles: &'a BTreeMap<String, String>,
}

impl Surfaces<'_> {
    /// A part's linear colour (its own, else its material's) and its material word. Round
    /// parts lay patterns along their axis unless the material names a map.
    pub fn part(&mut self, part: &ResolvedPart, seed: u32) -> (Vec3, u32) {
        let Some(mat) = &part.mat else {
            return (part_color(part.surface_color(), part.tint, self.roles), 0);
        };
        let material = if mat.is_inline() { mat.material.as_ref() } else { self.library.get(&mat.name) };
        let Some(material) = material else {
            // Not in the library (any more): its own colour, else magenta, plainly drawn.
            let color = part.color.as_deref().unwrap_or(pav_core::props::compile::MISSING_COLOR);
            return (part_color(color, part.tint, self.roles), 0);
        };
        // The base colour travels in the instance (one row serves every tint and palette).
        let color = part_color(part.color.as_deref().unwrap_or(&material.color), part.tint, self.roles);
        if material.is_plain() {
            return (color, 0);
        }
        let auto = match part.prim {
            Primitive::Cylinder { .. } | Primitive::Capsule { .. } | Primitive::Tube { .. } | Primitive::Lathe { .. } => {
                MapMode::Axis
            }
            _ => MapMode::Object,
        };
        let qualified;
        let name = match mat.name.strip_prefix('#') {
            Some(key) => {
                qualified = format!("{}#{key}", self.owner);
                &qualified
            }
            None => &mat.name,
        };
        let roles: Vec<(&str, &str)> = self.roles.iter().map(|(role, hex)| (role.as_str(), hex.as_str())).collect();
        let slot = self.table.intern(name, material, auto_map(material, auto), &roles);
        (color, slot.param(seed))
    }
}

/// One compiled part of a prop. Format 1's shapes go through `emit_shape`, so a format-1 asset
/// draws exactly what it always drew; ellipsoids, cones and round cones use the renderer's own
/// meshes and distance fields; everything else a generated mesh.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_prim(
    scene: &mut Scene,
    generated: &mut GeneratedMeshes,
    part: &ResolvedPart,
    o: &RenderObject,
    scale: f32,
    ov: StyleOverride,
    color: Vec3,
    material: u32,
) {
    let s = part.scale * scale;
    let pos = o.pos + o.rot * (part.pos * scale);
    let rot = o.rot * part.rot;
    let (emissive, style, group) = (part.emissive, style_of(part.look, ov), o.id.0 + 2);
    if part.sway == Sway::Grass {
        let (centre, half) = part.prim.local_box();
        scene.meshes.push(MeshInstance {
            mesh: MeshKey::Tuft,
            transform: Mat4::from_scale_rotation_translation(half * 2.0 * s, rot, pos + rot * (centre * s)),
            color,
            emissive: 0.0,
            style,
            flags: rs::flags::GRASS | rs::flags::TWO_SIDED | rs::flags::NO_SHADOW,
            group: 0,
            material,
            ext: Vec3::ZERO,
        });
        return;
    }
    let mut flags = if part.sway == Sway::Leaves { rs::flags::SWAY } else { 0 };
    // A mesh part with open surfaces seen from both sides: back faces lit, not capped.
    if let Primitive::Mesh { mesh, .. } = &part.prim
        && mesh.mesh.file.two_sided
    {
        flags |= rs::flags::TWO_SIDED;
    }
    let generated_mesh = Generated::of(&part.prim, part.mirrored);
    if let Some(shape) = part.prim.shape(s).filter(|_| generated_mesh.is_none()) {
        // A part with a light of its own does not also light the scene with its glow.
        let mut unlit = Vec::new();
        let lights = if part.glow_light { &mut scene.point_lights } else { &mut unlit };
        emit_shape(&mut scene.meshes, &mut scene.sdfs, lights, &shape, pos, rot, color, emissive, style, group, flags, material);
        return;
    }
    let mesh = |mesh, size: Vec3| MeshInstance {
        mesh,
        transform: Mat4::from_scale_rotation_translation(size, rot, pos),
        color,
        emissive,
        style,
        flags,
        group,
        material,
        ext: Vec3::ZERO,
    };
    if let Some(g) = generated_mesh {
        let key = generated.key(scene, &g);
        // Generated meshes are unit-sized or absolute: their columns do not give their size.
        let ext = if material != 0 { part.prim.local_box().1 * s } else { Vec3::ZERO };
        scene.meshes.push(MeshInstance { ext, ..mesh(key, g.scale * s) });
    } else {
        match part.prim {
            Primitive::Ellipsoid { half } => scene.meshes.push(mesh(MeshKey::Sphere, half * 2.0 * s)),
            Primitive::Cylinder { half_height, radius, .. } => {
                scene.meshes.push(mesh(MeshKey::Cone, Vec3::new(radius * 2.0, half_height * 2.0, radius * 2.0) * s))
            }
            Primitive::Capsule { a, b, radius, radius_end } => {
                let axis = rot * Vec3::Y;
                scene.sdfs.push(SdfInstance {
                    a: pos + axis * (a * s),
                    b: pos + axis * (b * s),
                    ra: radius * s,
                    rb: radius_end * s,
                    color,
                    emissive,
                    style,
                    flags,
                    group,
                    material,
                });
            }
            // Every other shape is format 1's or generated.
            _ => return,
        }
    }
    if part.glow_light {
        scene.point_lights.extend(glow_light(pos, part.prim.local_box().1 * s, color, emissive));
    }
}

/// What a glowing thing lights round it: as much as it is large. 20 cm across and more is a lamp of 4 m and up;
/// what is under 7 (eyes, a key, a spark) only glows.
fn glow_light(pos: Vec3, half: Vec3, color: Vec3, emissive: f32) -> Option<rs::PointLight> {
    let middle = half.x.max(half.y).min(half.y.max(half.z)).min(half.x.max(half.z));
    let large = (middle / 0.1).min(1.0);
    (emissive > 0.5 && large >= 0.35).then(|| rs::PointLight {
        position: pos,
        color: color * emissive * large,
        radius: (4.0 + emissive * 2.0) * large,
        shadows: false,
        halo: true,
    })
}

/// Instances for one shape (meshes for boxes/cylinders, SDF impostors for spheres/capsules).
/// `material` is their material word (`MatSlot::param`, 0 = the plain colour).
pub fn emit_shape(
    meshes: &mut Vec<MeshInstance>,
    sdfs: &mut Vec<SdfInstance>,
    lights: &mut Vec<rs::PointLight>,
    shape: &Shape,
    pos: Vec3,
    rot: Quat,
    color: Vec3,
    emissive: f32,
    style: Style,
    group: u32,
    flags: u32,
    material: u32,
) {
    let mesh = |mesh, scale: Vec3| MeshInstance {
        mesh,
        transform: Mat4::from_scale_rotation_translation(scale, rot, pos),
        color,
        emissive,
        style,
        flags,
        group,
        material,
        ext: Vec3::ZERO,
    };
    match *shape {
        Shape::Box { half } => meshes.push(mesh(MeshKey::Cube, half * 2.0)),
        // A rounded box is built at its size: its half extents travel with it.
        Shape::RoundedBox { half, radius } => {
            meshes.push(MeshInstance { ext: half, ..mesh(MeshKey::rounded_box(half, radius), Vec3::ONE) })
        }
        Shape::Cylinder { half_height, radius } => {
            meshes.push(mesh(MeshKey::Cylinder, Vec3::new(radius * 2.0, half_height * 2.0, radius * 2.0)))
        }
        Shape::Sphere { radius } => {
            sdfs.push(SdfInstance { a: pos, b: pos, ra: radius, rb: radius, color, emissive, style, flags, group, material })
        }
        Shape::Capsule { half_height, radius } => {
            let axis = rot * Vec3::Y * half_height;
            sdfs.push(SdfInstance {
                a: pos - axis,
                b: pos + axis,
                ra: radius,
                rb: radius,
                color,
                emissive,
                style,
                flags,
                group,
                material,
            })
        }
    }
    lights.extend(glow_light(pos, shape.half_extents(), color, emissive));
}

/// Render mesh for a terrain patch (positions are in world space).
fn terrain_mesh(t: &pav_core::terrain::TerrainPatch) -> MeshData {
    MeshData {
        vertices: t
            .positions
            .iter()
            .zip(&t.normals)
            .zip(&t.colors)
            .map(|((p, n), c)| Vertex { pos: *p, normal: *n, uv: [0.0, 0.0], color: [c[0], c[1], c[2], 1.0] })
            .collect(),
        indices: t.indices.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use pav_core::EntityId;
    use pav_core::props::{self, Doc, PropAsset, PropDef};
    use pav_core::shape::Visual;

    fn object(definition: Arc<PropDef>, scale: f32, pos: Vec3, rot: Quat) -> RenderObject {
        RenderObject {
            id: EntityId(41),
            pos,
            rot,
            visual: Visual::new(Shape::Sphere { radius: 0.0 }, Color::WHITE),
            prop: Some(PropFrame {
                owner: "WORKSHOP/test".into(),
                parts: definition.compiled.clone(),
                definition,
                scale,
                roles: Default::default(),
            }),
            puppet: None,
            pulse: -1.0,
            soft: None,
            vehicle: None,
            cone: None,
            scenery: false,
        }
    }

    fn draw(builder: &mut ViewBuilder, o: &RenderObject) -> Scene {
        let mut scene = Scene::default();
        builder.generated.begin_frame();
        builder.emit_prop(&mut scene, o, o.prop.as_ref().unwrap(), &ViewSettings::default(), 0.0, 0.0);
        scene
    }

    /// A level edited and loaded again: as many walls, drawn for the first time as the others were, are still others.
    #[test]
    fn walls_are_told_apart_by_where_they_stand() {
        let wall = |x: f32| {
            let mut sim = pav_core::Sim::new("empty", 1).unwrap();
            let st = &mut sim.state;
            let b = pav_core::statics::Block::new(Vec3::new(x, 0.0, -3.0), Vec3::new(x + 0.5, 3.0, 3.0), Color::WHITE);
            st.statics.add(&mut st.physics, b);
            let of = |c: &pav_core::statics::StaticChunk| (c.version, walls_of(c));
            st.statics.chunks.values().map(|c| of(c)).find(|c| !c.1.0.is_empty()).unwrap()
        };
        let ((v1, one), (v2, other)) = (wall(1.0), wall(2.0));
        assert_eq!((v1, one.0.len()), (v2, other.0.len()));
        assert_ne!(one.1, other.1);
        assert_eq!(one.1, wall(1.0).1.1);
    }

    #[test]
    fn format1_props_draw_exactly_what_format1_drew() {
        let mut assets: Vec<PropAsset> = ["box", "crate", "bench", "lantern"]
            .map(|name| (**props::get(&format!("BUILTIN/{name}")).unwrap().v1.as_ref().unwrap()).clone())
            .into();
        for text in [
            include_str!("../../pav_core/tests/fixtures/props/dogfood_stall_v1.json"),
            include_str!("../../pav_core/tests/fixtures/props/dogfood_well_v1.json"),
        ] {
            assets.push(PropAsset::parse(text).unwrap());
        }
        let poses = [
            (1.0, Vec3::ZERO, Quat::IDENTITY),
            (0.37, Vec3::new(1.5, 0.25, -2.0), Quat::from_rotation_y(0.7)),
            (2.5, Vec3::new(-3.0, 1.0, 4.0), Quat::from_euler(glam::EulerRot::YXZ, 1.1, 0.2, -0.3)),
        ];
        for asset in assets {
            let def = Arc::new(PropDef::from_v1(Arc::new(asset.clone())).unwrap());
            for (scale, pos, rot) in poses {
                let o = object(def.clone(), scale, pos, rot);
                // What format 1 drew before props compiled.
                let mut format1 = Scene::default();
                for part in asset.parts.values() {
                    let visual = part.visual(scale);
                    emit_shape(
                        &mut format1.meshes,
                        &mut format1.sdfs,
                        &mut format1.point_lights,
                        &visual.shape,
                        o.pos + o.rot * (part.pos * scale),
                        o.rot * part.rotation(),
                        v3(visual.color),
                        visual.emissive,
                        style_of(visual.look, StyleOverride::PerObject),
                        o.id.0 + 2,
                        0,
                        0,
                    );
                }
                let compiled = draw(&mut ViewBuilder::default(), &o);
                let name = &asset.name;
                assert_eq!(format!("{:?}", compiled.meshes), format!("{:?}", format1.meshes), "{name} at {scale}");
                assert_eq!(format!("{:?}", compiled.sdfs), format!("{:?}", format1.sdfs), "{name} at {scale}");
                assert_eq!(format!("{:?}", compiled.point_lights), format!("{:?}", format1.point_lights), "{name} at {scale}");
                assert!(compiled.custom_meshes.is_empty() && compiled.particles.is_empty());
            }
        }
    }

    #[test]
    fn materials_reach_the_instances() {
        let barrel = include_str!("../../pav_core/tests/fixtures/props/materials/banded_barrel.json");
        let mut text = barrel.replace(r#""lid":"MAT/oak_planks""#, r##""lid":{"base":"MAT/oak_planks","color":"#7a5030"}"##);
        text = text.replace(r#""pos":[14,91,6],"mat":"iron"}"#, r##""pos":[14,91,6],"mat":"iron","color":"#202020"}"##);
        let def = Arc::new(PropDef::new(Doc::read(&text).unwrap()).unwrap());
        let mut builder = ViewBuilder::default();
        let o = object(def.clone(), 1.0, Vec3::ZERO, Quat::IDENTITY);
        let mut scene = draw(&mut builder, &o);
        lock(&builder.materials).attach(&mut scene);
        let rows = scene.materials.clone();
        let words: Vec<u32> = scene.meshes.iter().map(|m| m.material).collect();
        assert_eq!(words.len(), 5, "body, bung, two hoops, lid");
        let library = Library::current();
        for (index, (part, mesh)) in def.compiled.parts.iter().zip(&scene.meshes).enumerate() {
            let slot = mesh.material & 0xfff;
            assert_ne!(slot, 0, "{} wears a patterned material", part.id);
            assert_eq!(mesh.material >> 12, materials::seed(o.id.0, index as u32), "{}: seeded by (entity, part)", part.id);
            // Round parts lay patterns along their axis (the lid is a cylinder too).
            assert_eq!(rows[slot as usize].head[1], 2, "{}: axis map", part.id);
            // The instance colour: the part's own, else its material's.
            let expected = match part.id.as_str() {
                "bung" => "#202020",
                "lid" => "#7a5030",
                "body" => library.get("MAT/barrel_staves").unwrap().color.as_str(),
                _ => "#3b3735",
            };
            assert_eq!(mesh.color, v3(Color::hex(expected)), "{}", part.id);
            // Generated meshes carry their size; format 1's cylinders derive it.
            let generated = matches!(part.prim, Primitive::Lathe { .. } | Primitive::Tube { .. });
            assert_eq!(mesh.ext != Vec3::ZERO, generated, "{}", part.id);
        }
        let body = &scene.meshes[0];
        assert!((body.ext - Vec3::new(0.42, 0.45, 0.42)).length() < 1e-4, "the lathe's half size: {}", body.ext);
        // The lid's inline material is this asset's own row; the hoops share the iron row.
        assert_eq!(scene.meshes[2].material & 0xfff, scene.meshes[3].material & 0xfff);
        assert_ne!(scene.meshes[4].material & 0xfff, words[0] & 0xfff);
        // The same frame again: same rows, same words, nothing to upload.
        let version = scene.materials_version;
        let mut again = draw(&mut builder, &o);
        lock(&builder.materials).attach(&mut again);
        assert_eq!(again.meshes.iter().map(|m| m.material).collect::<Vec<_>>(), words);
        assert_eq!(again.materials_version, version);
        // Colour-only materials draw as plain colours: no row.
        let plain = include_str!("../../pav_core/tests/fixtures/props/format2/well.json");
        let well = object(Arc::new(PropDef::new(Doc::read(plain).unwrap()).unwrap()), 1.0, Vec3::ZERO, Quat::IDENTITY);
        let scene = draw(&mut ViewBuilder::default(), &well);
        assert!(scene.meshes.iter().all(|m| m.material == 0) && scene.sdfs.iter().all(|s| s.material == 0));
    }

    #[test]
    fn copies_patched_under_one_key_draw_their_own_materials() {
        use pav_core::prop_instance::PropInstance;
        let stock = props::get("BUILTIN/box").unwrap();
        let cube = |base: &str| {
            let ops = vec![
                serde_json::json!({"op": "add", "material": "skin", "value": {"base": base}}),
                serde_json::json!({"op": "set", "part": "body", "fields": {"mat": "skin"}}),
            ];
            let def = props::patched(&stock, &ops).unwrap();
            let prop = PropInstance::new("BUILTIN/box", def, 1.0, false).unwrap().with_patch(&ops).frame();
            RenderObject { prop: Some(prop), ..object(stock.clone(), 1.0, Vec3::ZERO, Quat::IDENTITY) }
        };
        let (brick, oak) = (cube("MAT/brick_wall"), cube("MAT/oak_planks"));
        let mut builder = ViewBuilder::default();
        let slot = |builder: &mut ViewBuilder, o: &RenderObject| {
            let mut scene = draw(builder, o);
            lock(&builder.materials).attach(&mut scene);
            let slot = (scene.meshes[0].material & 0xfff) as usize;
            assert_ne!(slot, 0);
            (slot, scene.materials[slot])
        };
        let (brick_slot, brick_row) = slot(&mut builder, &brick);
        let (oak_slot, oak_row) = slot(&mut builder, &oak);
        assert_ne!(brick_slot, oak_slot, "each patched copy has its own row");
        assert_ne!(brick_row, oak_row);
        // Drawing the oak copy left the brick copy's row as it was.
        assert_eq!(slot(&mut builder, &brick), (brick_slot, brick_row));
    }

    #[test]
    fn blocks_lay_materials_in_world_space() {
        let mut table = MaterialTable::default();
        let library = Library::current();
        let word = static_material(&mut table, &library, "MAT/flagstones", MapMode::World, 0, &[]);
        assert_ne!(word & 0xfff, 0);
        assert_eq!(word >> 12, 0, "world maps take seed 0, so neighbouring blocks join");
        // A level's palette: the stones take its two floor colours, in a row of their own.
        let ashen = [("$floor", "#4a3f3a"), ("$floor2", "#433834"), ("$wall", "#5a4a44")];
        let themed = static_material(&mut table, &library, "MAT/flagstones", MapMode::World, 0, &ashen);
        assert_ne!(themed & 0xfff, word & 0xfff);
        let decor = static_material(&mut table, &library, "MAT/oak_planks", MapMode::Axis, 77, &[]);
        assert_eq!(decor >> 12, 77);
        assert_eq!(static_material(&mut table, &library, "MAT/nothing", MapMode::World, 0, &[]), 0, "a missing one draws plain");
        let mut scene = Scene::default();
        table.attach(&mut scene);
        assert_eq!(scene.materials[(word & 0xfff) as usize].head[1], 1, "world");
        assert_eq!(scene.materials[(decor & 0xfff) as usize].head[1], 2, "axis");
    }

    #[test]
    fn format2_fixtures_draw_every_part_once_with_shared_generated_meshes() {
        let fixtures = [
            include_str!("../../pav_core/tests/fixtures/props/format2/bench.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/greatsword.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/market_stall.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/wall_torch.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/well.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/probe_attach.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/probe_frames.json"),
            include_str!("../../pav_core/tests/fixtures/props/format2/probe_mirror.json"),
        ];
        let mut builder = ViewBuilder::default();
        let mut generated_total = 0;
        for text in fixtures {
            let def = Arc::new(PropDef::new(Doc::read(text).unwrap()).unwrap());
            let name = def.doc.name.clone();
            let compiled = def.compiled.clone();
            let o = object(def, 1.3, Vec3::new(2.0, 0.0, 1.0), Quat::from_rotation_y(0.4));
            let scene = draw(&mut builder, &o);
            let group = o.id.0 + 2;
            let drawn = compiled.parts.iter().filter(|p| !p.hidden).count();
            let instances =
                scene.meshes.iter().filter(|m| m.group == group).count() + scene.sdfs.iter().filter(|s| s.group == group).count();
            assert_eq!(instances, drawn, "{name}: every drawn part once");
            let keys: BTreeSet<u64> = compiled
                .parts
                .iter()
                .filter(|p| !p.hidden)
                .filter_map(|p| Generated::of(&p.prim, p.mirrored))
                .map(|g| g.key)
                .collect();
            let sent: Vec<MeshKey> = scene.custom_meshes.iter().map(|(key, _)| *key).collect();
            assert_eq!(sent.len(), keys.len(), "{name}: each generated mesh is sent once");
            for (key, data) in &scene.custom_meshes {
                let MeshKey::Custom(key) = key else { panic!("{name}: only generated meshes") };
                assert!(keys.contains(key) && !data.indices.is_empty() && data.indices.len() % 3 == 0, "{name}");
            }
            for mesh in scene.meshes.iter().filter(|m| m.group == group) {
                if let MeshKey::Custom(key) = mesh.mesh {
                    assert!(keys.contains(&key), "{name}: a drawn mesh was sent");
                }
            }
            let lamp = |p: &&pav_core::props::ResolvedPart| {
                let half = p.prim.local_box().1 * p.scale;
                p.glow_light && glow_light(Vec3::ZERO, half, Vec3::ONE, p.emissive).is_some()
            };
            let glow = compiled.parts.iter().filter(|p| !p.hidden).filter(lamp).count();
            assert_eq!(scene.point_lights.len(), compiled.lights.len() + glow, "{name}: part lights and glow");
            if name == "wall_torch" {
                // The flame's light is `$light`: the palette's warm colour, not a fallback white.
                let warm = v3(Color::hex(role_hex("$light", &BTreeMap::new())));
                // Part lights come after the parts' glow.
                let light = scene.point_lights.last().unwrap().color.normalize();
                assert!(light.distance(warm.normalize()) < 1e-4 && warm.x > warm.z, "{light}");
            }
            assert_eq!(scene.particles.len(), compiled.fx.len(), "{name}: each emitter starts in full swing");
            // The next frame reuses the meshes already built.
            let again = draw(&mut builder, &o);
            for ((_, first), (_, second)) in scene.custom_meshes.iter().zip(&again.custom_meshes) {
                assert!(Arc::ptr_eq(first, second), "{name}: generated once");
            }
            generated_total += keys.len();
        }
        assert!(generated_total > 0, "the fixtures use generated shapes");
    }
}
