#![doc = include_str!("../README.md")]

mod compat;
mod model;
mod stream;

pub use compat::v11::Hooks as V11Hooks;
pub use model::*;
#[cfg(not(target_arch = "wasm32"))]
pub use stream::{ReplayStreamWriter, upgrade_stream, upgrade_stream_with};
pub use stream::{STREAM_VERSION, UpgradeHooks, visit_stream_frames};

#[derive(Debug, PartialEq)]
pub struct Replay {
    pub header: ReplayHeader,
    pub frames: Vec<Frame>,
}
