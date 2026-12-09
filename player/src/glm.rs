//! The gl-matrix functions cables uses, ported 1:1. Matrices are column-major f32 (like
//! gl-matrix's Float32Array); arithmetic runs in f64 like JavaScript and is stored as f32.

pub type Mat4 = [f32; 16];
pub type Vec3 = [f32; 3];

pub const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

pub fn identity() -> Mat4 {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

fn d(a: &Mat4) -> [f64; 16] {
    a.map(|x| x as f64)
}

fn f(a: [f64; 16]) -> Mat4 {
    a.map(|x| x as f32)
}

/// mat4.perspective (perspectiveNO). Note: cables passes fovy = 45 as *radians*.
pub fn perspective(fovy: f64, aspect: f64, near: f64, far: f64) -> Mat4 {
    let ff = 1.0 / (fovy / 2.0).tan();
    let nf = 1.0 / (near - far);
    let mut o = [0.0f64; 16];
    o[0] = ff / aspect;
    o[5] = ff;
    o[11] = -1.0;
    o[10] = (far + near) * nf;
    o[14] = 2.0 * far * near * nf;
    f(o)
}

pub fn translate(a: &Mat4, v: Vec3) -> Mat4 {
    let (x, y, z) = (v[0] as f64, v[1] as f64, v[2] as f64);
    let a = d(a);
    let mut o = a;
    o[12] = a[0] * x + a[4] * y + a[8] * z + a[12];
    o[13] = a[1] * x + a[5] * y + a[9] * z + a[13];
    o[14] = a[2] * x + a[6] * y + a[10] * z + a[14];
    o[15] = a[3] * x + a[7] * y + a[11] * z + a[15];
    f(o)
}

pub fn scale(a: &Mat4, v: Vec3) -> Mat4 {
    let (x, y, z) = (v[0] as f64, v[1] as f64, v[2] as f64);
    let a = d(a);
    let mut o = a;
    for i in 0..4 {
        o[i] = a[i] * x;
        o[4 + i] = a[4 + i] * y;
        o[8 + i] = a[8 + i] * z;
    }
    f(o)
}

pub fn rotate_x(a: &Mat4, rad: f64) -> Mat4 {
    let (s, c) = (rad.sin(), rad.cos());
    let a = d(a);
    let mut o = a;
    for i in 0..4 {
        o[4 + i] = a[4 + i] * c + a[8 + i] * s;
        o[8 + i] = a[8 + i] * c - a[4 + i] * s;
    }
    f(o)
}

pub fn rotate_y(a: &Mat4, rad: f64) -> Mat4 {
    let (s, c) = (rad.sin(), rad.cos());
    let a = d(a);
    let mut o = a;
    for i in 0..4 {
        o[i] = a[i] * c - a[8 + i] * s;
        o[8 + i] = a[i] * s + a[8 + i] * c;
    }
    f(o)
}

pub fn rotate_z(a: &Mat4, rad: f64) -> Mat4 {
    let (s, c) = (rad.sin(), rad.cos());
    let a = d(a);
    let mut o = a;
    for i in 0..4 {
        o[i] = a[i] * c + a[4 + i] * s;
        o[4 + i] = a[4 + i] * c - a[i] * s;
    }
    f(o)
}

pub fn multiply(a: &Mat4, b: &Mat4) -> Mat4 {
    let (a, b) = (d(a), d(b));
    let mut o = [0.0f64; 16];
    for col in 0..4 {
        for row in 0..4 {
            o[col * 4 + row] = b[col * 4] * a[row] + b[col * 4 + 1] * a[4 + row] + b[col * 4 + 2] * a[8 + row] + b[col * 4 + 3] * a[12 + row];
        }
    }
    f(o)
}

/// Normal matrix as cables computes it: transpose(invert(modelView)).
pub fn invert(a: &Mat4) -> Option<Mat4> {
    let a = d(a);
    let (a00, a01, a02, a03) = (a[0], a[1], a[2], a[3]);
    let (a10, a11, a12, a13) = (a[4], a[5], a[6], a[7]);
    let (a20, a21, a22, a23) = (a[8], a[9], a[10], a[11]);
    let (a30, a31, a32, a33) = (a[12], a[13], a[14], a[15]);
    let b00 = a00 * a11 - a01 * a10;
    let b01 = a00 * a12 - a02 * a10;
    let b02 = a00 * a13 - a03 * a10;
    let b03 = a01 * a12 - a02 * a11;
    let b04 = a01 * a13 - a03 * a11;
    let b05 = a02 * a13 - a03 * a12;
    let b06 = a20 * a31 - a21 * a30;
    let b07 = a20 * a32 - a22 * a30;
    let b08 = a20 * a33 - a23 * a30;
    let b09 = a21 * a32 - a22 * a31;
    let b10 = a21 * a33 - a23 * a31;
    let b11 = a22 * a33 - a23 * a32;
    let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if det == 0.0 {
        return None;
    }
    let det = 1.0 / det;
    Some(f([
        (a11 * b11 - a12 * b10 + a13 * b09) * det,
        (a02 * b10 - a01 * b11 - a03 * b09) * det,
        (a31 * b05 - a32 * b04 + a33 * b03) * det,
        (a22 * b04 - a21 * b05 - a23 * b03) * det,
        (a12 * b08 - a10 * b11 - a13 * b07) * det,
        (a00 * b11 - a02 * b08 + a03 * b07) * det,
        (a32 * b02 - a30 * b05 - a33 * b01) * det,
        (a20 * b05 - a22 * b02 + a23 * b01) * det,
        (a10 * b10 - a11 * b08 + a13 * b06) * det,
        (a01 * b08 - a00 * b10 - a03 * b06) * det,
        (a30 * b04 - a31 * b02 + a33 * b00) * det,
        (a21 * b02 - a20 * b04 - a23 * b00) * det,
        (a11 * b07 - a10 * b09 - a12 * b06) * det,
        (a00 * b09 - a01 * b07 + a02 * b06) * det,
        (a31 * b01 - a30 * b03 - a32 * b00) * det,
        (a20 * b03 - a21 * b01 + a22 * b00) * det,
    ]))
}

pub fn transpose(a: &Mat4) -> Mat4 {
    let mut o = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            o[c * 4 + r] = a[r * 4 + c];
        }
    }
    o
}

/// mat4.ortho (orthoNO)
pub fn ortho(left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) -> Mat4 {
    let lr = 1.0 / (left - right);
    let bt = 1.0 / (bottom - top);
    let nf = 1.0 / (near - far);
    let mut o = [0.0f64; 16];
    o[0] = -2.0 * lr;
    o[5] = -2.0 * bt;
    o[10] = 2.0 * nf;
    o[12] = (left + right) * lr;
    o[13] = (top + bottom) * bt;
    o[14] = (far + near) * nf;
    o[15] = 1.0;
    f(o)
}
