//! Turns simulation frames into render scenes: camera rig, interpolation, style settings.

pub mod arpg;
pub mod assets;
pub mod build;
pub mod camera;
pub mod creatures;
pub mod fx;
pub mod look;
pub mod materials;
pub mod place;
pub mod split;
pub mod vehicles;
pub mod water;

pub use build::{ViewBuilder, ViewSettings};
pub use camera::{CameraParams, CameraRig};
