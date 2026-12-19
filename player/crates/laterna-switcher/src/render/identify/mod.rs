//! The test image an output shows instead of its feed while Setup asks for it (IDENTIFY held, or the test image on
//! all outputs): `Identify` keeps one per output and draws its moving parts each frame, `picture` paints it.

mod identify;
mod picture;

pub use identify::Identify;
