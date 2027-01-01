use kui_core::Quad;

const KNOB: [f32; 2] = [20.0, 20.0];

pub fn knob_x(quads: &[Quad]) -> Option<f32> {
    quads.iter().find(|q| q.rect[2..] == KNOB && q.params[2] == 0.0).map(|q| q.rect[0])
}
