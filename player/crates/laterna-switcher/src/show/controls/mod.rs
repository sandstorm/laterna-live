//! A scene's controls (a SEL strip, faders): its params (its ISF inputs, its cables
//! variables) take values set by command. They are kept in the show's state and reach every running copy of the scene
//! at once and every new one from its first frame. 14 preset slots per scene store and recall all values and what
//! they follow; reset goes back to the defaults; randomize picks floats, colours and points within their ranges. A
//! value can follow the beat or the sound (`beat::Follow`).

mod cached;
mod controls;
mod follows;
#[cfg(test)]
mod tests;
mod values;

pub use controls::Controls;
