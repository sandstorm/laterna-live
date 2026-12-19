//! Size limits that stop a patch from allocating without bound (array lengths, canvas cells, text, loop tries).


/// The most elements an op makes from a port's number (an array's length, vertices' components): 200 MB of numbers.
/// Above a 2048 x 2048 RGBA picture; cables itself would be out of memory or unusable well before.
pub const MAX_ELEMENTS: f64 = (3 << 23) as f64;

/// The same for a mesh's cells, each of them several vertices and indices.
pub const MAX_CELLS: f64 = (3 << 21) as f64;

/// The longest text an op makes from a port's number.
pub const MAX_TEXT: f64 = (1 << 20) as f64;

/// Tries of an op that draws random numbers until one fits.
pub const MAX_TRIES: usize = 1000;
