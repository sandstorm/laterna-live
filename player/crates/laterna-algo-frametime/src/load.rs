//! How full each part of a frame is.

/// How much of its limit (1.0) each part of a frame uses. The parts run at the same time, so the fullest one decides
/// how much room is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// the patch on air (its own thread, computing or waiting), of the time it has per render
    pub patch: f32,
    /// CPU of the ME's thread (mix, outputs)
    pub mixer: f32,
    /// the GPU, for everything that runs: all patches and MEs share it (None: the patch's is not measured)
    pub gpu: Option<f32>,
}

impl Load {
    /// What is left, and the part that limits it.
    pub fn headroom(&self) -> (f32, &'static str) {
        let all = [(self.gpu.unwrap_or(0.0), "GPU"), (self.patch, "patch"), (self.mixer, "mixer CPU")];
        // on a tie the earlier part is named
        let mut fullest = (0.0, "GPU");
        for part in all {
            if part.0 > fullest.0 {
                fullest = part;
            }
        }
        let (used, what) = fullest;
        ((1.0 - used).max(0.0), what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headroom_is_what_the_fullest_part_leaves() {
        assert_eq!(Load { patch: 0.25, mixer: 0.1, gpu: Some(0.5) }.headroom(), (0.5, "GPU"));
        assert_eq!(Load { patch: 0.75, mixer: 0.1, gpu: None }.headroom(), (0.25, "patch"));
        assert_eq!(Load { patch: 1.5, mixer: 0.1, gpu: None }.headroom(), (0.0, "patch"));
    }
}
