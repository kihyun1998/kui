use crate::scene::Color;

/// The colours and measures every component reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    /// A shallow hollow that things lie in, such as the bar behind tabs.
    pub well: Color,
    pub text: Color,
    /// Text that comes second, such as a description.
    pub secondary: Color,
    /// The quietest text, such as a note or a placeholder.
    pub muted: Color,
    /// The thin line around a surface.
    pub border: Color,
    /// The outline of a checkbox or switch that is off.
    pub control_outline: Color,
    pub input_outline: Color,
    pub input_outline_hovered: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// The accent as a colour for text.
    pub accent_text: Color,
    /// The colour of danger for text.
    pub danger: Color,
    /// What a dangerous button is filled with.
    pub danger_fill: Color,
    pub on_danger: Color,
    /// What shadows are made of, before their own transparency.
    pub shadow: Color,
    pub control_radius: f32,
    pub panel_radius: f32,
    /// How wide the band is around an input that has the keyboard. 0 takes it away.
    pub focus_band: f32,
    /// How far the arrow of a tooltip reaches towards what it explains, at most 8. 0 takes it away.
    pub tooltip_arrow: f32,
}

impl Theme {
    pub const fn light() -> Self {
        Self {
            background: Color::rgb(255, 255, 255),
            surface: Color::rgb(255, 255, 255),
            well: Color::rgb(243, 243, 243),
            text: Color::rgb(20, 20, 20),
            secondary: Color::rgb(82, 82, 82),
            muted: Color::rgb(112, 112, 112),
            border: Color::rgb(232, 232, 232),
            control_outline: Color::rgb(134, 134, 134),
            input_outline: Color::rgb(222, 222, 222),
            input_outline_hovered: Color::rgb(196, 196, 196),
            accent: Color::rgb(21, 96, 234),
            on_accent: Color::WHITE,
            accent_text: Color::rgb(21, 96, 234),
            danger: Color::rgb(200, 30, 50),
            danger_fill: Color::rgb(196, 43, 43),
            on_danger: Color::WHITE,
            shadow: Color::rgb(0, 0, 0),
            control_radius: 11.0,
            panel_radius: 20.0,
            focus_band: 2.0,
            tooltip_arrow: 0.0,
        }
    }

    pub const fn dark() -> Self {
        Self {
            background: Color::rgb(12, 12, 13),
            surface: Color::rgb(22, 22, 23),
            well: Color::rgb(28, 28, 30),
            text: Color::rgb(240, 240, 240),
            secondary: Color::rgb(183, 183, 183),
            muted: Color::rgb(146, 146, 146),
            border: Color::rgb(41, 41, 43),
            control_outline: Color::rgb(118, 118, 118),
            input_outline: Color::rgb(51, 51, 54),
            input_outline_hovered: Color::rgb(76, 76, 80),
            accent: Color::rgb(43, 109, 240),
            accent_text: Color::rgb(127, 173, 255),
            danger: Color::rgb(248, 113, 125),
            ..Self::light()
        }
    }
}

impl Theme {
    pub(crate) const COLORS: usize = 17;

    pub(crate) fn colors_mut(&mut self) -> [&mut Color; Self::COLORS] {
        let Self {
            background,
            surface,
            well,
            text,
            secondary,
            muted,
            border,
            control_outline,
            input_outline,
            input_outline_hovered,
            accent,
            on_accent,
            accent_text,
            danger,
            danger_fill,
            on_danger,
            shadow,
            control_radius: _,
            panel_radius: _,
            focus_band: _,
            tooltip_arrow: _,
        } = self;
        [
            background,
            surface,
            well,
            text,
            secondary,
            muted,
            border,
            control_outline,
            input_outline,
            input_outline_hovered,
            accent,
            on_accent,
            accent_text,
            danger,
            danger_fill,
            on_danger,
            shadow,
        ]
    }

    pub(crate) fn disabled_fill(&self, on: f32) -> Color {
        self.surface.mix(self.text, 0.09).mix(self.surface.mix(self.text, 0.36), on)
    }

    pub(crate) fn disabled_placeholder(&self) -> Color {
        self.surface.mix(self.muted, 0.72)
    }

    pub(crate) fn colors(&self) -> [Color; Self::COLORS] {
        self.clone().colors_mut().map(|c| *c)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

/// A colour of the [`Theme`] by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Background,
    Surface,
    Well,
    Text,
    Secondary,
    Muted,
    Border,
    ControlOutline,
    InputOutline,
    InputOutlineHovered,
    Accent,
    OnAccent,
    AccentText,
    Danger,
    DangerFill,
    OnDanger,
}

/// A colour from the theme, which follows it when it changes, or a fixed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Theme(Token),
    Fixed(Color),
}

impl From<Token> for Paint {
    fn from(token: Token) -> Self {
        Self::Theme(token)
    }
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Fixed(color)
    }
}

impl Paint {
    pub(crate) fn color(self, theme: &Theme) -> Color {
        match self {
            Self::Fixed(color) => color,
            Self::Theme(token) => match token {
                Token::Background => theme.background,
                Token::Surface => theme.surface,
                Token::Well => theme.well,
                Token::Text => theme.text,
                Token::Secondary => theme.secondary,
                Token::Muted => theme.muted,
                Token::Border => theme.border,
                Token::ControlOutline => theme.control_outline,
                Token::InputOutline => theme.input_outline,
                Token::InputOutlineHovered => theme.input_outline_hovered,
                Token::Accent => theme.accent,
                Token::OnAccent => theme.on_accent,
                Token::AccentText => theme.accent_text,
                Token::Danger => theme.danger,
                Token::DangerFill => theme.danger_fill,
                Token::OnDanger => theme.on_danger,
            },
        }
    }
}

/// How round corners are: a size from the theme, or a fixed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radius {
    Control,
    Panel,
    Fixed(f32),
}

impl From<f32> for Radius {
    fn from(radius: f32) -> Self {
        Self::Fixed(radius)
    }
}

impl Radius {
    pub(crate) fn size(self, theme: &Theme) -> f32 {
        match self {
            Self::Control => theme.control_radius,
            Self::Panel => theme.panel_radius,
            Self::Fixed(radius) => radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color) -> f32 {
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.0[0]) + 0.7152 * f(c.0[1]) + 0.0722 * f(c.0[2])
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_meets_the_wcag_aa_contrast() {
        for (name, t) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (pair, a, b) in [
                ("text on background", t.text, t.background),
                ("text on surface", t.text, t.surface),
                ("text on well", t.text, t.well),
                ("background on text", t.background, t.text),
                ("secondary on background", t.secondary, t.background),
                ("secondary on surface", t.secondary, t.surface),
                ("secondary on well", t.secondary, t.well),
                ("muted on background", t.muted, t.background),
                ("muted on surface", t.muted, t.surface),
                ("on_accent on accent", t.on_accent, t.accent),
                ("accent_text on background", t.accent_text, t.background),
                ("accent_text on surface", t.accent_text, t.surface),
                ("danger on surface", t.danger, t.surface),
                ("on_danger on danger_fill", t.on_danger, t.danger_fill),
                ("accent_text on well", t.accent_text, t.well),
            ] {
                let ratio = contrast(a, b);
                assert!(ratio >= 4.5, "{name}: {pair} is {ratio:.2}");
            }
        }
    }

    #[test]
    fn what_is_disabled_can_still_be_read() {
        for (name, t) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (behind, color) in [("a button", t.disabled_fill(0.0)), ("a quiet button or a tab", t.well), ("a label or a menu item", t.surface)] {
                let ratio = contrast(t.muted, color);
                assert!(ratio >= 4.1, "{name}: on {behind} it is {ratio:.2}");
            }
        }
    }

    #[test]
    fn the_outline_of_a_control_meets_the_wcag_contrast_for_controls() {
        for (name, t) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (behind, color) in [("background", t.background), ("surface", t.surface)] {
                let ratio = contrast(t.control_outline, color);
                assert!(ratio >= 3.0, "{name}: on {behind} it is {ratio:.2}");
            }
        }
    }
}
