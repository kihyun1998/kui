use crate::{
    scene::{ATLAS_SIZE, Color, Rect, Scene},
    text::{Cell, PHASES, Style, Text},
    tick::{self, Mark},
};

const BASELINE: f32 = 0.36;

/// Puts text and shapes into a scene, on whole physical pixels where that makes them sharp.
pub(crate) struct Brush<'a> {
    pub text: &'a mut Text,
    pub scene: &'a mut Scene,
    pub scale: f32,
}

impl Brush<'_> {
    pub fn line(&mut self, line: &str, style: Style, ink: Color, x: f32, middle: f32) {
        let scale = self.scale;
        let run = self.text.run(line, style);
        let phases = if scale < 1.5 { f32::from(PHASES) } else { 1.0 };
        let baseline = ((middle + style.size * BASELINE) * scale).round();
        for glyph in &run.glyphs {
            let steps = ((x + glyph.x) * scale * phases).round();
            let (pixel, phase) = ((steps / phases).floor(), steps.rem_euclid(phases) as u8);
            let cell = self.text.cell(glyph.face, glyph.id, style.size * scale, phase);
            self.cell(cell, pixel, baseline, ink);
        }
    }

    /// Draws the first part of a check mark, `share` of its length, into a square box.
    pub fn tick(&mut self, r: Rect, share: f32, ink: Color) {
        let clip = self.scene.narrow(Rect { w: tick::end(share) * r.w / tick::BOX, ..r });
        self.mark(Mark::Tick, r, ink);
        self.scene.clip = clip;
    }

    /// Draws a mark into a square box on whole physical pixels.
    pub fn mark(&mut self, mark: Mark, r: Rect, ink: Color) {
        let cell = self.text.mark(mark, r.w / tick::BOX * self.scale);
        self.cell(cell, r.x * self.scale, r.y * self.scale, ink);
    }

    fn cell(&mut self, cell: Cell, x: f32, y: f32, ink: Color) {
        if cell.w == 0 {
            return;
        }
        let (w, h) = (cell.w as f32, cell.h as f32);
        let rect = Rect { x: (x + cell.left) / self.scale, y: (y - cell.top) / self.scale, w: w / self.scale, h: h / self.scale };
        let uv = [cell.u as f32, cell.v as f32, w, h].map(|v| v / ATLAS_SIZE as f32);
        self.scene.glyph(rect, uv, ink);
    }

    pub fn snap(&self, r: Rect) -> Rect {
        snap(r, self.scale)
    }
}

pub(crate) fn snap(r: Rect, scale: f32) -> Rect {
    let s = |v: f32| (v * scale).round() / scale;
    let (x, y) = (s(r.x), s(r.y));
    Rect { x, y, w: s(r.x + r.w) - x, h: s(r.y + r.h) - y }
}
