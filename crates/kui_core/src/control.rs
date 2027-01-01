use crate::{
    brush::Brush,
    scene::{Color, Rect},
    text::Style,
    theme::Theme,
    view::{FONT_SIZE, LINE_HEIGHT, TabList, Toggle, ToggleKind, Weight},
};

pub(crate) const LABEL: Style = Style { size: FONT_SIZE, weight: Weight::Medium };
const LABEL_GAP: f32 = 10.0;
const TOGGLE_HEIGHT: f32 = 32.0;
const TOGGLE_RADIUS: f32 = 8.0;
const OUTLINE: f32 = 1.25;
const BOX: f32 = 17.0;
const BOX_RADIUS: f32 = 5.2;
const TRACK: [f32; 2] = [40.0, 23.0];
const KNOB: f32 = 17.0;
const KNOB_MARGIN: f32 = 3.0;
const KNOB_STRETCH: f32 = 5.0;
const TAB_HEIGHT: f32 = 34.0;
const TAB_PADDING: f32 = 18.0;
const TAB_RADIUS: f32 = 10.0;
const LIST_PADDING: f32 = 3.0;

/// A press on a part of a control that can be dragged. It becomes a drag once the pointer has gone far enough.
#[derive(Clone, Copy)]
pub(crate) struct Grip {
    pressed_at: f32,
    start: f32,
    per_pixel: f32,
    within: [f32; 2],
    /// Where the part is now, once it is dragged.
    pub at: Option<f32>,
}

impl Grip {
    const SLACK: f32 = 4.0;

    pub fn new(x: f32, start: f32, per_pixel: f32, within: [f32; 2]) -> Self {
        Self { pressed_at: x, start, per_pixel, within, at: None }
    }

    pub fn move_to(&mut self, x: f32) {
        let by = x - self.pressed_at;
        if self.at.is_some() || by.abs() >= Self::SLACK {
            self.at = Some((self.start + by * self.per_pixel).clamp(self.within[0], self.within[1]));
        }
    }
}

/// The state a control is drawn in, each part from 0 to 1 and somewhere between while it moves.
#[derive(Clone, Copy)]
pub(crate) struct Feel {
    pub on: f32,
    pub hover: f32,
    pub press: f32,
    pub off: f32,
    pub ringed: bool,
}

impl ToggleKind {
    fn mark_size(self) -> [f32; 2] {
        match self {
            Self::Checkbox => [BOX; 2],
            Self::Switch => TRACK,
        }
    }

    pub fn room_for_label(self, width: f32) -> f32 {
        (width - self.mark_size()[0] - LABEL_GAP).max(0.0)
    }

    pub fn size_around(self, label: [f32; 2]) -> [f32; 2] {
        [label[0] + LABEL_GAP + self.mark_size()[0], label[1].max(TOGGLE_HEIGHT)]
    }

    /// Takes hold of the knob of a switch, which is `on` of the way over.
    pub fn grip(self, r: Rect, x: f32, y: f32, on: f32) -> Option<Grip> {
        (self == Self::Switch && self.mark(r).contains(x, y)).then(|| Grip::new(x, on, 1.0 / KNOB, [0.0, 1.0]))
    }

    fn mark(self, r: Rect) -> Rect {
        let [w, h] = self.mark_size();
        let x = match self {
            Self::Checkbox => r.x,
            Self::Switch => r.x + r.w - w,
        };
        Rect { x, y: r.y + (r.h - h) / 2.0, w, h }
    }
}

/// Whether a knob let go at `at` with `speed` goes on to the side that is on.
pub(crate) fn knob_lands_on(at: f32, speed: f32) -> bool {
    const THROW: f32 = 0.06;
    at + speed * THROW > 0.5
}

pub(crate) fn paint_toggle(brush: &mut Brush, toggle: &Toggle, lines: &[String], r: Rect, feel: Feel, theme: &Theme, ground: Color) {
    if feel.ringed {
        brush.scene.ring(brush.snap(r), TOGGLE_RADIUS, theme.accent, ground);
    }
    let x = match toggle.kind {
        ToggleKind::Checkbox => r.x + BOX + LABEL_GAP,
        ToggleKind::Switch => r.x,
    };
    let step = LABEL.size * LINE_HEIGHT;
    let first = r.y + (r.h - step * (lines.len() as f32 - 1.0)) / 2.0;
    let ink = theme.text.mix(theme.muted, feel.off);
    for (i, line) in lines.iter().enumerate() {
        brush.line(line, LABEL, ink, x, first + step * i as f32);
    }
    let mark = brush.snap(toggle.kind.mark(r));
    let on = feel.on.clamp(0.0, 1.0);
    let outline = theme.control_outline.mix(theme.text, feel.hover * 0.6).mix(theme.accent, on).mix(theme.input_outline_hovered.mix(theme.disabled_fill(1.0), on), feel.off);
    match toggle.kind {
        ToggleKind::Checkbox => paint_box(brush, mark, Feel { on, ..feel }, outline, theme, ground),
        ToggleKind::Switch => paint_track(brush, mark, Feel { on, ..feel }, outline, theme),
    }
}

fn paint_box(brush: &mut Brush, r: Rect, feel: Feel, outline: Color, theme: &Theme, ground: Color) {
    let shrunk = |scale: f32| r.inset(BOX * (1.0 - scale) / 2.0, BOX * (1.0 - scale) / 2.0);
    let pressed = 1.0 - 0.07 * feel.press;
    brush.scene.outlined(shrunk(pressed), BOX_RADIUS, OUTLINE, outline, ground.mix(theme.disabled_fill(feel.on), feel.off));
    if feel.on > 0.0 {
        brush.scene.rect(shrunk(pressed * (0.82 + 0.18 * feel.on)), BOX_RADIUS, theme.accent.mix(theme.disabled_fill(1.0), feel.off).alpha((feel.on * 2.5).min(1.0)));
        brush.tick(r, feel.on, theme.on_accent.mix(theme.surface, feel.off).alpha((feel.on * 6.0).min(1.0)));
    }
}

fn paint_track(brush: &mut Brush, r: Rect, feel: Feel, outline: Color, theme: &Theme) {
    let fill = theme.border.mix(theme.accent, feel.on).mix(theme.disabled_fill(feel.on), feel.off);
    brush.scene.outlined(r, r.h / 2.0, OUTLINE, outline, fill);
    let stretch = KNOB_STRETCH * feel.press;
    let x = r.x + KNOB_MARGIN + feel.on * (KNOB - stretch);
    let knob = Rect { x, y: r.y + KNOB_MARGIN, w: KNOB + stretch, h: KNOB };
    let (radius, raised) = (KNOB / 2.0, 1.0 - feel.off);
    brush.scene.shadow(Rect { y: knob.y + 3.0, ..knob }, radius, 7.0, theme.shadow.alpha(0.1 * raised));
    brush.scene.shadow(Rect { y: knob.y + 1.0, ..knob }, radius, 2.0, theme.shadow.alpha(0.2 * raised));
    brush.scene.outlined(knob.inset(-0.5, -0.5), radius + 0.5, 0.5, theme.shadow.alpha(0.12 * raised), theme.on_accent.mix(theme.surface, feel.off));
}

pub(crate) struct RowFeel {
    pub marker: [f32; 2],
    pub off: Vec<f32>,
    pub ringed: bool,
    pub reached: Option<usize>,
}

/// The tabs of a list from left to right, each with its start inside the list and its width.
#[derive(Default)]
pub(crate) struct TabRow(Vec<[f32; 2]>);

impl TabRow {
    pub fn new(names: impl Iterator<Item = f32>) -> Self {
        let mut x = LIST_PADDING;
        let place = |name: f32| {
            let w = name.ceil() + 2.0 * TAB_PADDING;
            x += w;
            [x - w, w]
        };
        Self(names.map(place).collect())
    }

    pub fn size(&self) -> [f32; 2] {
        [self.0.iter().map(|t| t[1]).sum::<f32>() + 2.0 * LIST_PADDING, TAB_HEIGHT + 2.0 * LIST_PADDING]
    }

    pub fn tab_size(&self, i: usize) -> [f32; 2] {
        [self.0[i][1], TAB_HEIGHT]
    }

    pub fn tab_place(&self, i: usize) -> [f32; 2] {
        [self.0[i][0], LIST_PADDING]
    }

    /// Where the marker is when it rests on a tab.
    pub fn marker_on(&self, i: usize) -> Option<[f32; 2]> {
        self.0.get(i).copied()
    }

    fn ends(&self) -> Option<[f32; 2]> {
        let (first, last) = (self.0.first()?, self.0.last()?);
        Some([first[0], last[0] + last[1]])
    }

    /// Whether the row is long enough for a marker that starts at `x` to be in it.
    pub fn reaches(&self, x: f32) -> bool {
        self.ends().is_some_and(|[_, end]| x < end)
    }

    /// The start and width of a marker that is pressed together where it would leave the row.
    fn squeeze(&self, [x, w]: [f32; 2]) -> Option<[f32; 2]> {
        const LEAST: f32 = 2.0 * TAB_RADIUS;
        let [start, end] = self.ends()?;
        let from = x.clamp(start, end - LEAST);
        Some([from, (x + w).clamp(from + LEAST, end) - from])
    }

    fn middles(&self) -> impl Iterator<Item = f32> {
        self.0.iter().map(|[x, w]| x + w / 2.0)
    }

    /// Which tab `middle` is over, with the part of the way to the next one.
    fn position(&self, middle: f32) -> f32 {
        let after = self.middles().take_while(|m| *m <= middle).count();
        let (Some(before), Some(next)) = (after.checked_sub(1), self.middles().nth(after)) else { return after.saturating_sub(1) as f32 };
        let start = self.0[before][0] + self.0[before][1] / 2.0;
        before as f32 + (middle - start) / (next - start)
    }

    /// The marker around `middle`, as wide as the tabs beside it.
    pub fn marker_around(&self, middle: f32) -> [f32; 2] {
        let position = self.position(middle);
        let (i, part) = (position as usize, position.fract());
        let w = self.0[i][1];
        let w = w + (self.0.get(i + 1).map_or(w, |t| t[1]) - w) * part;
        [middle - w / 2.0, w]
    }

    pub fn grip(&self, [marker_x, marker_w]: [f32; 2], x: f32) -> Option<Grip> {
        let within = [self.middles().next()?, self.middles().last()?];
        Some(Grip::new(x, marker_x + marker_w / 2.0, 1.0, within))
    }

    /// The tab a marker goes on to when it is let go around `middle` with `speed`, that of its start and its width,
    /// out of those that are `usable`.
    pub fn lands_on(&self, middle: f32, speed: [f32; 2], usable: impl Fn(usize) -> bool) -> Option<usize> {
        const THROW: f32 = 0.08;
        let to = middle + (speed[0] + speed[1] / 2.0) * THROW;
        let away = |m: &(usize, f32)| (m.1 - to).abs();
        self.middles().enumerate().filter(|(i, _)| usable(*i)).min_by(|a, b| away(a).total_cmp(&away(b))).map(|(i, _)| i)
    }
}

pub(crate) fn paint_tabs(brush: &mut Brush, list: &TabList, row: &TabRow, r: Rect, feel: RowFeel, theme: &Theme) {
    let r = brush.snap(r);
    brush.scene.outlined(r, TAB_RADIUS + LIST_PADDING, 1.0, theme.border.over(theme.well), theme.well);
    let Some([start, w]) = row.squeeze(feel.marker) else { return };
    let body = Rect { x: r.x + start, y: r.y + LIST_PADDING, w, h: TAB_HEIGHT };
    let reached = feel.reached.and_then(|i| row.marker_on(i));
    if feel.ringed && reached.is_none() {
        brush.scene.ring(body, TAB_RADIUS, theme.accent, theme.well);
    }
    brush.scene.shadow(Rect { y: body.y + 1.0, ..body }, TAB_RADIUS, 2.0, theme.shadow.alpha(0.07));
    brush.scene.outlined(body.inset(-1.0, -1.0), TAB_RADIUS + 1.0, 1.0, theme.border.over(theme.well), theme.surface);
    if let Some([x, w]) = reached.filter(|_| feel.ringed) {
        brush.scene.ring(Rect { x: r.x + x, w, ..body }, TAB_RADIUS, theme.accent, theme.well);
    }
    let position = row.position(start + w / 2.0);
    for (i, (tab, [x, _])) in list.names.iter().zip(&row.0).enumerate() {
        let near = (1.0 - (position - i as f32).abs()).max(0.0);
        let ink = theme.secondary.mix(theme.accent_text, near).mix(theme.muted, feel.off[i]);
        brush.line(&tab.name, LABEL, ink, r.x + x + TAB_PADDING, r.y + r.h / 2.0);
    }
}
