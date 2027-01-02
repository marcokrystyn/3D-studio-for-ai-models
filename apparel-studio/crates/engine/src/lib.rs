//! Mesh processing for 3D printing. Units are millimetres, +Z is up.
//! Every operation is deterministic: no threads, no random numbers and no
//! iteration over hash maps in an order that reaches the output.

pub mod bvh;
pub mod export;
pub mod import;
pub mod mesh;
pub mod repair;
pub mod texture;
pub mod validate;

pub use mesh::{HalfEdge, Mesh, V3};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the mesh is empty")]
    Empty,
    #[error("{0}")]
    Format(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
