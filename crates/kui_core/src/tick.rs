//! The shape of a check mark.

/// The side of the square it is drawn in.
pub(crate) const BOX: f32 = 18.0;
const CORNERS: [[f32; 2]; 3] = [[4.6, 9.3], [7.7, 12.3], [13.5, 6.0]];
const HALF_WIDTH: f32 = 0.95;

fn lengths() -> [f32; 2] {
    [0, 1].map(|i| (CORNERS[i + 1][0] - CORNERS[i][0]).hypot(CORNERS[i + 1][1] - CORNERS[i][1]))
}

/// How far to the right it reaches when `share` of its length is drawn.
pub(crate) fn end(share: f32) -> f32 {
    let [a, b, c] = CORNERS;
    let [down, up] = lengths();
    let at = share * (down + up);
    let x = if at < down { a[0] + (b[0] - a[0]) * at / down } else { b[0] + (c[0] - b[0]) * (at - down) / up };
    x + HALF_WIDTH
}

/// The lines around it, with round ends and a round corner, at `unit` pixels for each unit of its box. Up is positive, as in a glyph.
pub(crate) fn outline(unit: f32) -> Vec<[f32; 4]> {
    use std::f32::consts::PI;
    const ARC_STEPS: u8 = 12;
    let [a, b, c] = CORNERS;
    let [down, up] = lengths();
    let normal = |from: [f32; 2], to: [f32; 2], length: f32| [(from[1] - to[1]) / length, (to[0] - from[0]) / length];
    let (first, second) = (normal(a, b, down), normal(b, c, up));
    let angle = |n: [f32; 2]| n[1].atan2(n[0]);
    let mut points = Vec::new();
    let mut arc = |center: [f32; 2], from: f32, sweep: f32| {
        for i in 0..=ARC_STEPS {
            let at = from - sweep * f32::from(i) / f32::from(ARC_STEPS);
            points.push([center[0] + HALF_WIDTH * at.cos(), center[1] + HALF_WIDTH * at.sin()]);
        }
    };
    arc(a, angle(first) + PI, PI);
    arc(b, angle(first), angle(first) - angle(second));
    arc(c, angle(second), PI);
    let inner = HALF_WIDTH / (1.0 + first[0] * second[0] + first[1] * second[1]);
    points.push([0, 1].map(|d| b[d] - (first[d] + second[d]) * inner));
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(p, q)| [p[0] * unit, -p[1] * unit, q[0] * unit, -q[1] * unit]).collect()
}
