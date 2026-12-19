//! Ops.Array.*: arrays made from values, strings and other ports, and arrays turned into strings.

mod array;
mod array_buffer;
mod array_pack;
mod array_to_string;
mod empty_array;
mod numbers_to_array_multi_port;
mod parse_array;
mod string_to_array;

use crate::ops::Registry;
use array::{array_v2, array_v3};
use array_buffer::array_buffer;
use array_pack::array_pack;
use array_to_string::array_to_string_v3;
use empty_array::empty_array;
use numbers_to_array_multi_port::numbers_to_array_multi_port_v2;
use parse_array::parse_array_v2;
use string_to_array::{string_to_array_v2, string_to_array_v3};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.Array_v2", array_v2);
    r.insert("Ops.Array.Array_v3", array_v3);
    r.insert("Ops.Array.ArrayBuffer", array_buffer);
    r.insert("Ops.Array.ArrayPack", array_pack);
    r.insert("Ops.Array.ArrayToString_v3", array_to_string_v3);
    r.insert("Ops.Array.EmptyArray", empty_array);
    r.insert("Ops.Array.NumbersToArrayMultiPort_v2", numbers_to_array_multi_port_v2);
    r.insert("Ops.Array.ParseArray_v2", parse_array_v2);
    r.insert("Ops.Array.StringToArray_v2", string_to_array_v2);
    r.insert("Ops.Array.StringToArray_v3", string_to_array_v3);
}
