use std::{collections::BTreeMap, rc::Rc};

use harfrust::{Buffer, Font, ShapeOptions, ShaperFont, shape};
use skrifa::{DrawMemory, GlyphId, ScalerFont, Tag, font::glyph::outline::PathSink};

use crate::{
    scene::{ATLAS_SIZE, DirtyRows},
    view::{LINE_HEIGHT, Weight},
};

pub(crate) struct Glyph {
    pub face: usize,
    pub id: u32,
    pub x: f32,
    /// Where the text this glyph draws starts.
    pub byte: usize,
}

#[derive(Default)]
pub(crate) struct Run {
    pub glyphs: Vec<Glyph>,
    pub width: f32,
}

impl Run {
    /// How far into the line the text at `byte` starts.
    pub fn x_at(&self, byte: usize) -> f32 {
        self.glyphs.iter().find(|g| g.byte >= byte).map_or(self.width, |g| g.x)
    }

    /// The nearest place for a caret to `x`, given the length of the text.
    pub fn byte_at(&self, x: f32, len: usize) -> usize {
        let ends = self.glyphs.iter().skip(1).map(|g| (g.byte, g.x)).chain([(len, self.width)]);
        self.glyphs.iter().zip(ends).find(|(g, (_, end))| x < (g.x + end) / 2.0).map_or(len, |(g, _)| g.byte)
    }
}

/// Where a glyph sits in the atlas, and its offset from the pen in physical pixels.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cell {
    pub u: usize,
    pub v: usize,
    pub w: usize,
    pub h: usize,
    pub left: f32,
    pub top: f32,
}

/// The size and weight of a piece of text.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Style {
    pub size: f32,
    pub weight: Weight,
}

/// A font at one weight.
struct Face {
    font: Font,
    units_per_em: f32,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum CellKey {
    Glyph { face: usize, glyph: u32, size_bits: u32, phase: u8 },
    Tick { unit_bits: u32 },
}

type RunKey = (u32, Weight, String);

pub(crate) struct Text {
    /// For each font, one for each weight.
    faces: Vec<Face>,
    runs: BTreeMap<RunKey, Rc<Run>>,
    cells: BTreeMap<CellKey, Cell>,
    pub atlas: Vec<u8>,
    dirty: Option<DirtyRows>,
    pen: Pen,
    /// Goes up when the atlas is emptied, which makes quads built before it wrong.
    pub atlas_epoch: u32,
}

#[derive(Clone, Copy)]
struct Pen {
    x: usize,
    y: usize,
    row_height: usize,
}

const START: Pen = Pen { x: 1, y: 1, row_height: 0 };
const WEIGHT_AXIS: Tag = Tag::new(b"wght");
const MAX_RUNS: usize = 4096;
pub(crate) const PHASES: u8 = 4;
pub(crate) const ROUNDING_SLACK: f32 = 0.01;

impl Text {
    pub fn new(fonts: Vec<Vec<u8>>) -> Self {
        let mut faces = Vec::new();
        for data in fonts {
            let units_per_em = units_per_em(&data).expect("a font passed to kui must have a `head` table");
            let font = Font::new(data, 0).expect("a font passed to kui must be OpenType or TrueType");
            for weight in Weight::ALL {
                let font = font.instance_builder().variations([(WEIGHT_AXIS, f32::from(weight.number()))]).build();
                faces.push(Face { font, units_per_em });
            }
        }
        Self {
            faces,
            runs: BTreeMap::new(),
            cells: BTreeMap::new(),
            atlas: vec![0; ATLAS_SIZE * ATLAS_SIZE],
            dirty: None,
            pen: START,
            atlas_epoch: 0,
        }
    }

    pub fn take_dirty(&mut self) -> Option<DirtyRows> {
        self.dirty.take()
    }

    pub fn mark_all_dirty(&mut self) {
        self.dirty = Some(DirtyRows { start: 0, end: ATLAS_SIZE });
    }

    fn family_for(&self, c: char) -> usize {
        self.faces.chunks(Weight::ALL.len()).position(|faces| faces[0].font.charmap().map_unicode(c).is_some()).unwrap_or(0)
    }

    pub fn run(&mut self, text: &str, style: Style) -> Rc<Run> {
        let key = run_key(text, style);
        if let Some(run) = self.runs.get(&key) {
            return run.clone();
        }
        let run = Rc::new(self.shape(text, style));
        if self.runs.len() >= MAX_RUNS {
            self.runs.clear();
        }
        self.runs.insert(key, run.clone());
        run
    }

    /// [`Run::x_at`] for a line that was already shaped.
    pub fn cached_x(&self, text: &str, style: Style, byte: usize) -> Option<f32> {
        self.runs.get(&run_key(text, style)).map(|run| run.x_at(byte))
    }

    fn shape(&self, text: &str, style: Style) -> Run {
        let mut run = Run::default();
        if self.faces.is_empty() {
            return run;
        }
        let mut start = 0;
        let mut chars = text.char_indices().peekable();
        while let Some((_, c)) = chars.next() {
            let family = self.family_for(c);
            while chars.next_if(|(_, next)| self.family_for(*next) == family).is_some() {}
            let end = chars.peek().map_or(text.len(), |(at, _)| *at);
            let at = family * Weight::ALL.len() + style.weight as usize;
            let face = &self.faces[at];
            let mut buffer = Buffer::new();
            buffer.push_str(&text[start..end]);
            buffer.guess_segment_properties();
            shape(&ShaperFont::new(&face.font), &mut buffer, ShapeOptions::new()).expect("the default shaper accepts any text");
            let k = style.size / face.units_per_em;
            for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
                run.glyphs.push(Glyph { face: at, id: info.glyph_id, x: run.width + pos.x_offset as f32 * k, byte: start + info.cluster as usize });
                run.width += pos.x_advance as f32 * k;
            }
            start = end;
        }
        run
    }

    /// [`wrap`](Self::wrap), with the size of all lines together.
    pub fn block(&mut self, text: &str, style: Style, max: f32) -> (Vec<String>, [f32; 2]) {
        let lines = self.wrap(text, style, max);
        let width = lines.iter().map(|l| self.run(l, style).width).fold(0.0, f32::max);
        let height = lines.len() as f32 * style.size * LINE_HEIGHT;
        (lines, [width, height])
    }

    /// Breaks text into lines no wider than `max`, at spaces, or inside a word that is too long on its own.
    fn wrap(&mut self, text: &str, style: Style, max: f32) -> Vec<String> {
        let max = max + ROUNDING_SLACK;
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_inclusive(' ') {
                if self.run(format!("{line}{word}").trim_end(), style).width <= max {
                    line.push_str(word);
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                for c in word.chars() {
                    line.push(c);
                    if line.chars().count() > 1 && self.run(line.trim_end(), style).width > max {
                        line.pop();
                        lines.push(std::mem::replace(&mut line, c.to_string()));
                    }
                }
            }
            lines.push(line);
        }
        for line in &mut lines {
            line.truncate(line.trim_end().len());
        }
        lines
    }

    pub fn cell(&mut self, face: usize, glyph: u32, size: f32, phase: u8) -> Cell {
        let key = CellKey::Glyph { face, glyph, size_bits: size.to_bits(), phase };
        if let Some(cell) = self.cells.get(&key) {
            return *cell;
        }
        let mut path = Lines::default();
        if let Some(outline) = ScalerFont::unhinted(self.faces[face].font.clone(), Some(size)).outline(GlyphId::new(glyph)) {
            let _ = outline.draw(DrawMemory::Scratch, &mut path);
        }
        let cell = self.rasterize(&path.segs, f32::from(phase) / f32::from(PHASES));
        self.cells.insert(key, cell);
        cell
    }

    /// The check mark, with `unit` pixels for each unit of its box. It hangs from the top left corner of the box.
    pub fn tick(&mut self, unit: f32) -> Cell {
        let key = CellKey::Tick { unit_bits: unit.to_bits() };
        if let Some(cell) = self.cells.get(&key) {
            return *cell;
        }
        let cell = self.rasterize(&tick_outline(unit), 0.0);
        self.cells.insert(key, cell);
        cell
    }

    fn rasterize(&mut self, segs: &[[f32; 4]], dx: f32) -> Cell {
        if segs.is_empty() {
            return Cell::default();
        }
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in segs.iter().flat_map(|s| [[s[0], s[1]], [s[2], s[3]]]) {
            min = [min[0].min(p[0]), min[1].min(p[1])];
            max = [max[0].max(p[0]), max[1].max(p[1])];
        }
        let (left, top) = ((min[0] + dx).floor() - 1.0, max[1].ceil() + 1.0);
        let w = (max[0] + dx - left).ceil() as usize + 2;
        let h = (top - min[1]).ceil() as usize + 2;
        if w + 2 > ATLAS_SIZE || h + 2 > ATLAS_SIZE {
            return Cell::default();
        }
        let mut acc = vec![0f32; w * h + 4];
        for s in segs {
            line(&mut acc, w, [s[0] + dx - left, top - s[1]], [s[2] + dx - left, top - s[3]]);
        }
        let Pen { x: u, y: v, .. } = self.reserve(w, h);
        let mut sum = 0.0;
        for y in 0..h {
            for x in 0..w {
                sum += acc[y * w + x];
                self.atlas[(v + y) * ATLAS_SIZE + u + x] = (sum.abs().min(1.0) * 255.0) as u8;
            }
        }
        let old = self.dirty.unwrap_or(DirtyRows { start: v, end: v + h });
        self.dirty = Some(DirtyRows { start: old.start.min(v), end: old.end.max(v + h) });
        Cell { u, v, w, h, left, top }
    }

    fn reserve(&mut self, w: usize, h: usize) -> Pen {
        if self.pen.x + w + 1 > ATLAS_SIZE {
            self.pen = Pen { x: 1, y: self.pen.y + self.pen.row_height + 1, row_height: 0 };
        }
        if self.pen.y + h + 1 > ATLAS_SIZE {
            self.cells.clear();
            self.atlas.fill(0);
            self.mark_all_dirty();
            self.atlas_epoch += 1;
            self.pen = START;
        }
        let at = self.pen;
        self.pen.x += w + 1;
        self.pen.row_height = self.pen.row_height.max(h);
        at
    }
}

fn run_key(text: &str, style: Style) -> RunKey {
    (style.size.to_bits(), style.weight, text.to_string())
}

fn units_per_em(data: &[u8]) -> Option<f32> {
    let u16_at = |at: usize| Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let base = if data.get(..4)? == b"ttcf" { u32_at(12)? } else { 0 };
    let tables = u16_at(base + 4)? as usize;
    let head = (0..tables).map(|i| base + 12 + i * 16).find(|at| data.get(*at..at + 4) == Some(b"head"))?;
    u16_at(u32_at(head + 8)? + 18).map(f32::from)
}

/// The side of the square a check mark is drawn in.
pub(crate) const TICK_BOX: f32 = 18.0;
const TICK: [[f32; 2]; 3] = [[4.6, 9.3], [7.7, 12.3], [13.5, 6.0]];
const TICK_HALF_WIDTH: f32 = 0.95;

fn tick_lengths() -> [f32; 2] {
    [0, 1].map(|i| (TICK[i + 1][0] - TICK[i][0]).hypot(TICK[i + 1][1] - TICK[i][1]))
}

/// How far to the right a check mark reaches when `share` of its length is drawn.
pub(crate) fn tick_end(share: f32) -> f32 {
    let [down, up] = tick_lengths();
    let at = share * (down + up);
    let x = if at < down { TICK[0][0] + (TICK[1][0] - TICK[0][0]) * at / down } else { TICK[1][0] + (TICK[2][0] - TICK[1][0]) * (at - down) / up };
    x + TICK_HALF_WIDTH
}

/// One line around the check mark, with round ends and a round corner. Up is positive, as in a glyph.
fn tick_outline(unit: f32) -> Vec<[f32; 4]> {
    use std::f32::consts::PI;
    const ARC_STEPS: u8 = 12;
    let [a, b, c] = TICK;
    let [down, up] = tick_lengths();
    let normal = |from: [f32; 2], to: [f32; 2], length: f32| [(from[1] - to[1]) / length, (to[0] - from[0]) / length];
    let (first, second) = (normal(a, b, down), normal(b, c, up));
    let angle = |n: [f32; 2]| n[1].atan2(n[0]);
    let mut points = Vec::new();
    let mut arc = |center: [f32; 2], from: f32, sweep: f32| {
        for i in 0..=ARC_STEPS {
            let at = from - sweep * f32::from(i) / f32::from(ARC_STEPS);
            points.push([center[0] + TICK_HALF_WIDTH * at.cos(), center[1] + TICK_HALF_WIDTH * at.sin()]);
        }
    };
    arc(a, angle(first) + PI, PI);
    arc(b, angle(first), angle(first) - angle(second));
    arc(c, angle(second), PI);
    let inner = TICK_HALF_WIDTH / (1.0 + first[0] * second[0] + first[1] * second[1]);
    points.push([0, 1].map(|d| b[d] - (first[d] + second[d]) * inner));
    let mut path = Lines::default();
    path.move_to(points[0][0] * unit, -points[0][1] * unit);
    points[1..].iter().for_each(|p| path.line_to(p[0] * unit, -p[1] * unit));
    path.close();
    path.segs
}

/// Adds the signed area a segment covers to each pixel, so a running sum along a row gives coverage.
fn line(acc: &mut [f32], w: usize, p0: [f32; 2], p1: [f32; 2]) {
    if p0[1] == p1[1] {
        return;
    }
    let (dir, p0, p1) = if p0[1] < p1[1] { (1.0, p0, p1) } else { (-1.0, p1, p0) };
    let dxdy = (p1[0] - p0[0]) / (p1[1] - p0[1]);
    let mut x = p0[0];
    for y in p0[1] as usize..p1[1].ceil() as usize {
        let row = y * w;
        let dy = ((y + 1) as f32).min(p1[1]) - (y as f32).max(p0[1]);
        let xn = x + dxdy * dy;
        let d = dy * dir;
        let (x0, x1) = if x < xn { (x, xn) } else { (xn, x) };
        let (x0f, x1c) = (x0.floor(), x1.ceil());
        let (i0, i1) = (x0f as usize, x1c as usize);
        if i1 <= i0 + 1 {
            let m = 0.5 * (x + xn) - x0f;
            acc[row + i0] += d - d * m;
            acc[row + i0 + 1] += d * m;
        } else {
            let s = 1.0 / (x1 - x0);
            let f0 = x0 - x0f;
            let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0);
            let f1 = x1 - x1c + 1.0;
            let am = 0.5 * s * f1 * f1;
            acc[row + i0] += d * a0;
            if i1 == i0 + 2 {
                acc[row + i0 + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - f0);
                acc[row + i0 + 1] += d * (a1 - a0);
                for i in i0 + 2..i1 - 1 {
                    acc[row + i] += d * s;
                }
                let a2 = a1 + (i1 - i0 - 3) as f32 * s;
                acc[row + i1 - 1] += d * (1.0 - a2 - am);
            }
            acc[row + i1] += d * am;
        }
        x = xn;
    }
}

#[derive(Default)]
struct Lines {
    segs: Vec<[f32; 4]>,
    at: [f32; 2],
    start: [f32; 2],
}
impl PathSink for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = [x, y];
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segs.push([self.at[0], self.at[1], x, y]);
        self.at = [x, y];
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let a = self.at;
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            let m = 1.0 - t;
            self.line_to(m * m * a[0] + 2.0 * m * t * cx + t * t * x, m * m * a[1] + 2.0 * m * t * cy + t * t * y);
        }
    }
    fn curve_to(&mut self, cx: f32, cy: f32, dx: f32, dy: f32, x: f32, y: f32) {
        let a = self.at;
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let m = 1.0 - t;
            let k = [m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t];
            self.line_to(k[0] * a[0] + k[1] * cx + k[2] * dx + k[3] * x, k[0] * a[1] + k[1] * cy + k[2] * dy + k[3] * y);
        }
    }
    fn close(&mut self) {
        let s = self.start;
        if s != self.at {
            self.line_to(s[0], s[1]);
        }
    }
}
