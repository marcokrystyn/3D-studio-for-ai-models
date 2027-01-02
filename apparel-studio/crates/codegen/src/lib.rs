//! Models without a picture and without a GPU. Cloth comes from our own pattern
//! and cloth simulation, exact parts from OpenSCAD code the AI model writes.

pub mod garment;
pub mod openscad;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Input(String),
    #[error("OpenSCAD is not installed. Get it at https://openscad.org/downloads.html or set APPAREL_STUDIO_OPENSCAD to its path")]
    NoOpenScad,
    #[error("OpenSCAD: {0}")]
    OpenScad(String),
    #[error("{0}")]
    Engine(#[from] apparel_engine::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
