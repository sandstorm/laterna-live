//! Ops.Gl.Meshes.PointCloudFromArray* and PointCloudFromTexture (a point per texel, position read from the texture).

mod point_cloud_from_array;
mod point_cloud_from_texture;

use crate::ops::Registry;
use point_cloud_from_array::{point_cloud_from_array, point_cloud_from_array_v2};
use point_cloud_from_texture::point_cloud_from_texture;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.PointCloudFromArray_v2", point_cloud_from_array_v2);
    r.insert("Ops.Gl.Meshes.PointCloudFromArray", point_cloud_from_array);
    r.insert("Ops.Gl.Meshes.PointCloudFromTexture", point_cloud_from_texture);
}
