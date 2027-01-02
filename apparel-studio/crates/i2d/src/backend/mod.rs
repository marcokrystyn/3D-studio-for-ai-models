//! ONNX Runtime sessions and the models that run in them.

pub mod triposr;

use crate::models::Store;
use crate::{Error, Result};
use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use std::path::Path;
use std::sync::OnceLock;

static RUNTIME: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();

fn fail(e: impl std::fmt::Display) -> Error {
    Error::Inference(e.to_string())
}

/// Loads the library once per process.
pub fn start_runtime(store: &Store, _cuda: bool) -> Result<()> {
    let path = store.library()?;
    RUNTIME
        .get_or_init(|| {
            let env = ort::init_from(&path).map_err(|e| format!("cannot load {}: {e}", path.display()))?;
            env.with_telemetry(false).build().map_err(|e| e.to_string())
        })
        .as_ref()
        .map(|_| ())
        .map_err(|e| Error::Inference(e.clone()))
}

pub fn session(model: &Path, cuda: bool) -> Result<Session> {
    let env = RUNTIME
        .get()
        .and_then(|r| r.as_ref().ok())
        .ok_or_else(|| fail("the runtime was not started"))?;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).div_ceil(2).max(2);
    let mut b = Session::builder(env)
        .map_err(fail)?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(fail)?
        .with_intra_threads(threads)
        .map_err(fail)?
        // Results must not depend on thread timing, and memory matters more than speed.
        .with_deterministic_compute(true)
        .map_err(fail)?
        .with_memory_pattern(false)
        .map_err(fail)?;
    if cuda {
        // Falls back to the processor when the CUDA build of the runtime is missing.
        b = b.with_execution_providers([ort::ep::CUDA::default().build()]).map_err(fail)?;
    }
    b.commit_from_file(model).map_err(fail)
}

/// Runs a session and copies one output. An empty input name means the first input.
pub fn tensor(s: &mut Session, inputs: Vec<(&str, Vec<usize>, Vec<f32>)>, output: usize) -> Result<Vec<f32>> {
    let first = s.inputs()[0].name().to_string();
    let values = inputs
        .into_iter()
        .map(|(name, shape, data)| {
            let name = if name.is_empty() { first.clone() } else { name.to_string() };
            Ok((name, Tensor::from_array((shape, data)).map_err(fail)?.into_dyn()))
        })
        .collect::<Result<Vec<_>>>()?;
    let out = s.run(values).map_err(fail)?;
    let (_, data) = out[output].try_extract_tensor::<f32>().map_err(fail)?;
    Ok(data.to_vec())
}
