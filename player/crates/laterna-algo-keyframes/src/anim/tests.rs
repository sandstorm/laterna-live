use super::*;
use crate::easing;

fn anim(keys: &[(f64, f64, u32)], looping: Loop) -> Anim {
    Anim::new(keys.iter().map(|&(t, v, e)| Key::new(t, v, e)).collect(), looping)
}

#[test]
fn linear_and_clamping() {
    let a = anim(&[(1.0, 10.0, 0), (3.0, 30.0, 0)], Loop::Off);
    assert_eq!(a.value_at(0.0), 10.0);
    assert_eq!(a.value_at(2.0), 20.0);
    assert_eq!(a.value_at(5.0), 30.0);
}

#[test]
fn loops() {
    let a = anim(&[(0.0, 0.0, 0), (1.0, 1.0, 0)], Loop::Repeat);
    assert!((a.value_at(1.25) - 0.25).abs() < 1e-12);
    assert!((a.with_looping(Loop::Mirror).value_at(1.25) - 0.75).abs() < 1e-12);
    assert!((a.with_looping(Loop::Offset).value_at(2.5) - 2.5).abs() < 1e-12);
}

#[test]
fn absolute_holds() {
    let a = anim(&[(0.0, 5.0, easing::ABSOLUTE), (1.0, 9.0, 0)], Loop::Off);
    assert_eq!(a.value_at(0.99), 5.0);
}

#[test]
fn constant() {
    let a = Anim::constant(4.0);
    assert_eq!((a.value_at(-1.0), a.value_at(0.0), a.value_at(9.0)), (4.0, 4.0, 4.0));
}

#[test]
fn clip_keys() {
    let mut keys = vec![Key::new(1.0, 5.0, easing::CLIP), Key::new(3.0, 9.0, 0)];
    keys[0].clip_id = Some("_clipx".into());
    let a = Anim::new(keys, Loop::Off);
    // the clip plays over the key's span; without one the key holds its value
    assert_eq!(a.value_at_with(2.5, &mut |id, perc| (id == "_clipx").then_some(perc * 10.0)), 7.5);
    assert_eq!(a.value_at_with(2.5, &mut |_, _| None), 5.0);
    assert_eq!(a.value_at(2.5), 5.0);
    assert_eq!(a.loop_index(2.0), 0.5);
    assert_eq!(a.length(), 3.0);
    assert!(a.has_ended(3.0) && !a.has_ended(2.9));
}

#[test]
fn spline_hits_keys() {
    let a = anim(&[(0.0, 0.0, easing::CUBICSPLINE), (2.0, 4.0, 0)], Loop::Off);
    assert!(a.value_at(0.001).abs() < 0.05);
    assert!((a.value_at(1.0) - 2.0).abs() < 0.05);
}
