//! Ops.Array.PointArray.*: arrays of xyz points.

mod circular_points;
mod loop_array3;
mod points_sphere_random;
mod subdivide_array3;

use crate::ops::Registry;
use circular_points::circular_points_v2;
use loop_array3::loop_array3;
use points_sphere_random::points_sphere_random;
use subdivide_array3::subdivide_array3_v2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.PointArray.CircularPoints_v2", circular_points_v2);
    r.insert("Ops.Array.PointArray.LoopArray3", loop_array3);
    r.insert("Ops.Array.PointArray.PointsSphereRandom", points_sphere_random);
    r.insert("Ops.Array.PointArray.SubdivideArray3_v2", subdivide_array3_v2);
}
