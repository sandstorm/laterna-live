//! Ops.Array.*: copying, cutting, merging, reordering, filtering and switching arrays.

mod array_chunk;
mod array_merge;
mod array_merge_multi_port;
mod array_remove_falsy;
mod array_reverse;
mod array_unique;
mod copy_array;
mod copy_array_simple;
mod crop_array;
mod cut_array;
mod filter_valid_array;
mod flatten_array;
mod gate_array;
mod interpolate_arrays;
mod interpolate_numbers_array;
mod js_slice;
mod rotate_array;
mod smooth_array;
mod switch_array_multi_port;

use crate::ops::Registry;
use array_chunk::array_chunk;
use array_merge::array_merge_v3;
use array_merge_multi_port::array_merge_multi_port;
use array_remove_falsy::array_remove_falsy;
use array_reverse::array_reverse;
use array_unique::array_unique;
use copy_array::copy_array;
use copy_array_simple::copy_array_simple;
use crop_array::crop_array;
use cut_array::cut_array;
use filter_valid_array::filter_valid_array;
use flatten_array::flatten_array;
use gate_array::gate_array_v2;
use interpolate_arrays::interpolate_arrays;
use interpolate_numbers_array::interpolate_numbers_array;
use rotate_array::rotate_array;
use smooth_array::smooth_array;
use switch_array_multi_port::switch_array_multi_port_v2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayChunk", array_chunk);
    r.insert("Ops.Array.ArrayMerge_v3", array_merge_v3);
    r.insert("Ops.Array.ArrayMergeMultiPort", array_merge_multi_port);
    r.insert("Ops.Array.ArrayRemoveFalsy", array_remove_falsy);
    r.insert("Ops.Array.ArrayReverse", array_reverse);
    r.insert("Ops.Array.ArrayUnique", array_unique);
    r.insert("Ops.Array.CopyArray", copy_array);
    r.insert("Ops.Array.CopyArraySimple", copy_array_simple);
    r.insert("Ops.Array.CropArray", crop_array);
    r.insert("Ops.Array.CutArray", cut_array);
    r.insert("Ops.Array.FilterValidArray", filter_valid_array);
    r.insert("Ops.Array.FlattenArray", flatten_array);
    r.insert("Ops.Array.GateArray_v2", gate_array_v2);
    r.insert("Ops.Array.InterpolateArrays", interpolate_arrays);
    r.insert("Ops.Array.InterpolateNumbersArray", interpolate_numbers_array);
    r.insert("Ops.Array.RotateArray", rotate_array);
    r.insert("Ops.Array.SmoothArray", smooth_array);
    r.insert("Ops.Array.SwitchArrayMultiPort_v2", switch_array_multi_port_v2);
}
