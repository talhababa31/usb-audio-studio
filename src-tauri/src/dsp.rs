// Transposed direct form II, Butterworth Q = 1/sqrt(2), independent stereo state.
#[derive(Default)]
pub struct HighPass {
    hz: u32,
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}
impl HighPass {
    pub fn set(&mut self, hz: u32) {
        if hz == self.hz {
            return;
        }
        self.hz = hz;
        self.z = [[0.; 2]; 2];
        let w = std::f32::consts::TAU * hz as f32 / 48000.;
        let c = w.cos();
        let alpha = w.sin() * std::f32::consts::FRAC_1_SQRT_2;
        let norm = 1. / (1. + alpha);
        let k = (1. + c) * 0.5 * norm;
        self.b = [k, -2. * k, k];
        self.a = [-2. * c * norm, (1. - alpha) * norm];
    }
    pub fn apply(&mut self, channel: usize, x: f32) -> f32 {
        if self.hz == 0 {
            return x;
        }
        let z = &mut self.z[channel];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dc_and_channel_isolation() {
        for hz in [80, 120] {
            let mut f = HighPass::default();
            assert_eq!(f.apply(0, 0.75), 0.75);
            f.set(hz);
            for _ in 0..48000 {
                f.apply(0, 1.);
                assert_eq!(f.apply(1, 0.), 0.);
            }
            assert!(f.apply(0, 1.).abs() < 0.002);
        }
    }
}
