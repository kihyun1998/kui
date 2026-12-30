//! The marks that are drawn like glyphs: a check mark, the arrow of a button that opens a menu, and that of a tooltip.

/// The side of the square they are drawn in.
pub(crate) const BOX: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Mark {
    Tick,
    Arrow,
    /// A filled triangle as wide as the box and half as high, in the upper half of it.
    PointDown,
    PointUp,
}

type Corners = [[f32; 2]; 3];

/// The corners of a line, and half of how thick that is.
type Line = (Corners, f32);

const TICK: Line = ([[4.6, 9.3], [7.7, 12.3], [13.5, 6.0]], 0.95);
const ARROW: Line = ([[1.6, 5.3], [9.0, 12.7], [16.4, 5.3]], 1.6);

fn lengths([a, b, c]: Corners) -> [f32; 2] {
    [[a, b], [b, c]].map(|[from, to]| (to[0] - from[0]).hypot(to[1] - from[1]))
}

/// How far to the right a check mark reaches when `share` of its length is drawn.
pub(crate) fn end(share: f32) -> f32 {
    let (corners @ [a, b, c], half_width) = TICK;
    let [down, up] = lengths(corners);
    let at = share * (down + up);
    let x = if at < down { a[0] + (b[0] - a[0]) * at / down } else { b[0] + (c[0] - b[0]) * (at - down) / up };
    x + half_width
}

/// The corners around a line with round ends and a round corner.
fn stroke((corners @ [a, b, c], half_width): Line) -> Vec<[f32; 2]> {
    use std::f32::consts::PI;
    const ARC_STEPS: u8 = 12;
    let [down, up] = lengths(corners);
    let normal = |from: [f32; 2], to: [f32; 2], length: f32| [(from[1] - to[1]) / length, (to[0] - from[0]) / length];
    let (first, second) = (normal(a, b, down), normal(b, c, up));
    let angle = |n: [f32; 2]| n[1].atan2(n[0]);
    let mut points = Vec::new();
    let mut arc = |center: [f32; 2], from: f32, sweep: f32| {
        for i in 0..=ARC_STEPS {
            let at = from - sweep * f32::from(i) / f32::from(ARC_STEPS);
            points.push([center[0] + half_width * at.cos(), center[1] + half_width * at.sin()]);
        }
    };
    arc(a, angle(first) + PI, PI);
    arc(b, angle(first), angle(first) - angle(second));
    arc(c, angle(second), PI);
    let inner = half_width / (1.0 + first[0] * second[0] + first[1] * second[1]);
    points.push([0, 1].map(|d| b[d] - (first[d] + second[d]) * inner));
    points
}

impl Mark {
    /// The lines around it at `unit` pixels for each unit of its box. Up is positive, as in a glyph.
    pub fn outline(self, unit: f32) -> Vec<[f32; 4]> {
        const HALF: f32 = BOX / 2.0;
        let points = match self {
            Self::Tick => stroke(TICK),
            Self::Arrow => stroke(ARROW),
            Self::PointDown => vec![[0.0, 0.0], [BOX, 0.0], [HALF, HALF]],
            Self::PointUp => vec![[0.0, HALF], [BOX, HALF], [HALF, 0.0]],
        };
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(p, q)| [p[0] * unit, -p[1] * unit, q[0] * unit, -q[1] * unit]).collect()
    }
}
