//! A scene's controls (a SEL strip, faders): its params take values set by command, kept in the show's state and sent
//! to every running copy of the scene at once, and to every new one before its first frame (`controls`). Values set,
//! reset, presets, randomize: `values`; what they follow (the beat, the sound): `follows`.

mod cached;
mod controls;
mod follows;
#[cfg(test)]
mod tests;
mod values;

pub use controls::Controls;
