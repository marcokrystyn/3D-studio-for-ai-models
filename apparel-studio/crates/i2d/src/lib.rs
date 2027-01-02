//! One picture in, a coloured mesh out. Everything runs on this computer.

pub mod backend;
pub mod gpu;
pub mod models;
pub mod preprocess;

use apparel_engine::Mesh;
use models::{Model, Store};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Image(String),
    #[error("model `{0}` is not downloaded, run `apparel-studio models download {0}`")]
    Missing(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("download failed: {0}")]
    Download(String),
    #[error("inference failed: {0}")]
    Inference(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Samples along each side of the volume, 64 to 320.
    pub resolution: usize,
    pub cuda: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            resolution: 192,
            cuda: false,
        }
    }
}

/// Runs a model on a picture. The mesh comes back raw: unitless, +Z up, facing -Y.
pub fn run(store: &Store, model: &Model, picture: &Path, o: &Options, progress: &mut dyn FnMut(&str)) -> Result<Mesh> {
    store.ready(model)?;
    backend::start_runtime(store, o.cuda)?;
    progress("background");
    let input = preprocess::prepare(store, picture)?;
    match model.backend.as_str() {
        "triposr" => backend::triposr::run(store, model, &input, o, progress),
        other => Err(Error::Unavailable(format!("this version cannot run `{other}` models yet"))),
    }
}
