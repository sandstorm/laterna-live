//! Ops.Array.*: reading, writing and searching elements, length, iteration.

mod arr3_index;
mod array_changed_trigger;
mod array_contains;
mod array_get_number;
mod array_get_string;
mod array_index_between;
mod array_iterator_numbers;
mod array_length;
mod array_set_number;
mod array_trigger;
mod set_number_array;

use crate::ops::Registry;
use array_changed_trigger::array_changed_trigger;
use array_contains::{array_contains, array_contains_v2};
use array_get_number::array_get_number;
use array_get_string::array_get_string;
use array_index_between::array_index_between;
use array_iterator_numbers::array_iterator_numbers;
use array_length::{array_length, array_length_v2};
use array_set_number::{array_set_number, array_set_number_v3};
use array_trigger::array_trigger;
use set_number_array::set_number_array;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayChangedTrigger", array_changed_trigger);
    r.insert("Ops.Array.ArrayContains_v2", array_contains_v2);
    r.insert("Ops.Array.ArrayContains", array_contains);
    r.insert("Ops.Array.ArrayGetNumber", array_get_number);
    r.insert("Ops.Array.ArrayGetString", array_get_string);
    r.insert("Ops.Array.ArrayIndexBetween", array_index_between);
    r.insert("Ops.Array.ArrayIteratorNumbers", array_iterator_numbers);
    r.insert("Ops.Array.ArrayLength_v2", array_length_v2);
    r.insert("Ops.Array.ArrayLength", array_length);
    r.insert("Ops.Array.ArraySetNumber_v3", array_set_number_v3);
    r.insert("Ops.Array.ArraySetNumber", array_set_number);
    r.insert("Ops.Array.ArrayTrigger", array_trigger);
    r.insert("Ops.Array.SetNumberArray", set_number_array);
}
