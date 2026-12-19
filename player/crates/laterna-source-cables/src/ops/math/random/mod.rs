//! Ops.Math.*: random numbers (Math.random draws as in the JavaScript ops) and noise.

mod gaussian_random_array;
mod perlin_noise_math;
mod random_counter;
mod random_numbers;
mod trigger_random_number;

use crate::ops::Registry;
use gaussian_random_array::gaussian_random_array;
use perlin_noise_math::perlin_noise_math_v2;
use random_counter::random_counter_v4;
use random_numbers::{random_numbers, random_numbers_v2, random_numbers_v3, random_numbers_v4};
use trigger_random_number::{trigger_random_number_v2, trigger_random_number_v3, trigger_random_number_v4};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.GaussianRandomArray", gaussian_random_array);
    r.insert("Ops.Math.PerlinNoise_v2", perlin_noise_math_v2);
    r.insert("Ops.Math.RandomCounter_v4", random_counter_v4);
    r.insert("Ops.Math.RandomNumbers_v2", random_numbers_v2);
    r.insert("Ops.Math.RandomNumbers_v3", random_numbers_v3);
    r.insert("Ops.Math.RandomNumbers_v4", random_numbers_v4);
    r.insert("Ops.Math.RandomNumbers", random_numbers);
    r.insert("Ops.Math.TriggerRandomNumber_v2", trigger_random_number_v2);
    r.insert("Ops.Math.TriggerRandomNumber_v3", trigger_random_number_v3);
    r.insert("Ops.Math.TriggerRandomNumber_v4", trigger_random_number_v4);
}
