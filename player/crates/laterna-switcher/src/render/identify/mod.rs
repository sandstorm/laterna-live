//! The test image an output shows instead of its feed while Setup asks for it (IDENTIFY held, or the test image on
//! all outputs), or its section of the `grid` over the ME's whole picture: `Identify` keeps one per output and draws its moving parts each frame, `picture` paints it.

mod grid;
mod identify;
mod picture;

pub use identify::Identify;
