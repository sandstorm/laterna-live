//! Ops.Math.*: trigonometry, angles, vectors, distances and map coordinates.

mod angle_between_points;
mod atan2;
mod butterfly_curve;
mod circle_coordinates;
mod cross;
mod degree_to_vector;
mod degrees;
mod distance_2d;
mod distance_3d;
mod js_math;
mod map_geo_coords_spherical;
mod mercator_coord;
mod mul_matrix_xyz;
mod normalize;
mod pi;
mod point_in_rectangle_2d;
mod rotation_from_normal;
mod sine;
mod trig;
mod vector_length;

use crate::ops::Registry;
use angle_between_points::angle_between_points;
use atan2::atan2;
use butterfly_curve::butterfly_curve_v2;
use circle_coordinates::circle_coordinates;
use cross::cross;
use degree_to_vector::degree_to_vector;
use degrees::{degrees, radians};
use distance_2d::distance_2d;
use distance_3d::distance_3d_v2;
use map_geo_coords_spherical::map_geo_coords_spherical;
use mercator_coord::mercator_coord;
use mul_matrix_xyz::mul_matrix_xyz;
use normalize::normalize;
use pi::pi;
use point_in_rectangle_2d::point_in_rectangle_2d;
use rotation_from_normal::rotation_from_normal;
use sine::sine;
use trig::{cosine, tangent};
use vector_length::vector_length;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.AngleBetweenPoints", angle_between_points);
    r.insert("Ops.Math.Atan2", atan2);
    r.insert("Ops.Math.ButterflyCurve_v2", butterfly_curve_v2);
    r.insert("Ops.Math.CircleCoordinates", circle_coordinates);
    r.insert("Ops.Math.Cosine", cosine);
    r.insert("Ops.Math.Cross", cross);
    r.insert("Ops.Math.Degrees", degrees);
    r.insert("Ops.Math.DegreeToVector", degree_to_vector);
    r.insert("Ops.Math.Distance2d", distance_2d);
    r.insert("Ops.Math.Distance3d_v2", distance_3d_v2);
    r.insert("Ops.Math.MapGeoCoordsSpherical", map_geo_coords_spherical);
    r.insert("Ops.Math.MercatorCoord", mercator_coord);
    r.insert("Ops.Math.MulMatrixXyz", mul_matrix_xyz);
    r.insert("Ops.Math.Normalize", normalize);
    r.insert("Ops.Math.Pi", pi);
    r.insert("Ops.Math.PointInRectangle2d", point_in_rectangle_2d);
    r.insert("Ops.Math.Radians", radians);
    r.insert("Ops.Math.RotationFromNormal", rotation_from_normal);
    r.insert("Ops.Math.Sine", sine);
    r.insert("Ops.Math.Tangent", tangent);
    r.insert("Ops.Math.VectorLength", vector_length);
}
