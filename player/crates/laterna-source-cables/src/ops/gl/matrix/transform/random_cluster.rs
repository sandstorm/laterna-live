//! Ops.Gl.RandomCluster

use crate::engine::{Builder, Engine, MAX_CELLS, MAX_TRIES, Op, PortId};
use crate::glm;

struct RandomCluster {
    num: PortId,
    seed: PortId,
    round: PortId,
    size: PortId,
    scale: [PortId; 3],
    trigger: PortId,
    idx: PortId,
    rnd: PortId,
    rot: [PortId; 3],
    scroll_x: PortId,
    /// vec3.fromValues: Float32Array
    randoms: Vec<[f32; 3]>,
    orig: Vec<[f32; 3]>,
    rots: Vec<[f32; 3]>,
    floats: Vec<f64>,
}

pub fn random_cluster(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let num = b.in_float("num", 0.0);
    let mut op = RandomCluster {
        num,
        seed: b.in_float("random seed", 1.5),
        round: b.in_bool("round", false),
        size: b.in_float("size", 10.0),
        scale: [b.in_float("scaleX", 1.0), b.in_float("scaleY", 1.0), b.in_float("scaleZ", 1.0)],
        trigger: b.out_trigger("trigger"),
        idx: b.out_number("index"),
        rnd: b.out_number("rnd"),
        rot: [b.in_float("Rotate X", 1.0), b.in_float("Rotate Y", 1.0), b.in_float("Rotate Z", 1.0)],
        scroll_x: b.in_float("Scroll X", 0.0),
        randoms: vec![],
        orig: vec![],
        rots: vec![],
        floats: vec![],
    };
    // num.set(100) after the onChange handlers are assigned: runs reset()
    b.e.set_num(num, 100.0);
    op.reset(b.e);
    Box::new(op)
}

impl RandomCluster {
    fn random_pos(&self, e: &mut Engine) -> [f32; 3] {
        let size = e.num(self.size);
        let mut v = [0f32; 3];
        for (i, s) in self.scale.iter().enumerate() {
            let s = e.num(*s);
            v[i] = (s * (e.seeded_random() - 0.5) * size) as f32;
        }
        v
    }
    fn reset(&mut self, e: &mut Engine) {
        self.randoms.clear();
        self.rots.clear();
        self.floats.clear();
        self.orig.clear();
        e.random_seed = e.num(self.seed);
        let make_round = e.bool(self.round);
        let size = e.num(self.size);
        let deg2rad = std::f64::consts::PI / 180.0;
        let mut i = 0.0;
        let num = e.limit("RandomCluster", e.num(self.num), MAX_CELLS);
        while i < num {
            let f = e.seeded_random();
            self.floats.push(f);
            let mut v = self.random_pos(e);
            let len = |v: &[f32; 3]| (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>()).sqrt();
            if make_round && size > 0.0 {
                for _ in 0..MAX_TRIES {
                    if !(len(&v) > size / 2.0) {
                        break;
                    }
                    v = self.random_pos(e);
                }
            }
            self.orig.push(v);
            self.randoms.push(v);
            let mut r = [0f32; 3];
            for (k, p) in self.rot.iter().enumerate() {
                r[k] = (e.seeded_random() * 360.0 * deg2rad * e.num(*p)) as f32;
            }
            self.rots.push(r);
            i += 1.0;
        }
    }
}

impl Op for RandomCluster {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.scroll_x {
            self.reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let scroll = e.num(self.scroll_x);
        if scroll != 0.0 {
            let size = e.num(self.size);
            for i in 0..self.orig.len() {
                let x = self.orig[i][0] as f64 + scroll;
                self.randoms[i][0] = ((x as f32 as f64) % size - size / 2.0) as f32;
            }
        }
        for i in 0..self.randoms.len() {
            e.cgl.push_model_matrix();
            e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, self.randoms[i]);
            let [rx, ry, rz] = self.rots[i];
            if rx != 0.0 {
                e.cgl.m_matrix = glm::rotate_x(&e.cgl.m_matrix, rx as f64);
            }
            if ry != 0.0 {
                e.cgl.m_matrix = glm::rotate_y(&e.cgl.m_matrix, ry as f64);
            }
            if rz != 0.0 {
                e.cgl.m_matrix = glm::rotate_z(&e.cgl.m_matrix, rz as f64);
            }
            e.set_num(self.idx, i as f64);
            e.set_num(self.rnd, self.floats[i]);
            e.trigger(self.trigger);
            e.cgl.pop_model_matrix();
        }
    }
}
