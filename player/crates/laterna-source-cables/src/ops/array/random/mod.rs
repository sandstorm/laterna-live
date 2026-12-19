//! Ops.Array.*: random arrays and random selections (Math.random draws as in the JavaScript ops).

mod array3_random_selection;
mod array_random_selection;
mod random_numbers_array3;
mod random_numbers_array;
mod shuffle;

use crate::ops::Registry;
use array3_random_selection::array3_random_selection;
use array_random_selection::array_random_selection;
use random_numbers_array3::{random_numbers_array3, random_numbers_array3_v2};
use random_numbers_array::{random_numbers_array_v3, random_numbers_array_v4};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.Array3RandomSelection", array3_random_selection);
    r.insert("Ops.Array.ArrayRandomSelection", array_random_selection);
    r.insert("Ops.Array.RandomNumbersArray_v3", random_numbers_array_v3);
    r.insert("Ops.Array.RandomNumbersArray_v4", random_numbers_array_v4);
    r.insert("Ops.Array.RandomNumbersArray3_v2", random_numbers_array3_v2);
    r.insert("Ops.Array.RandomNumbersArray3", random_numbers_array3);
}
