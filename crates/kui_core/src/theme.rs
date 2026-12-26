use crate::scene::Color;

/// The colours and corner sizes every component reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub border: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    /// What shadows are made of, before their own transparency.
    pub shadow: Color,
    pub control_radius: f32,
    pub panel_radius: f32,
}

impl Theme {
    pub const fn light() -> Self {
        Self {
            background: Color::rgb(246, 247, 249),
            surface: Color::rgb(255, 255, 255),
            text: Color::rgb(23, 26, 33),
            muted: Color::rgb(95, 103, 118),
            border: Color::rgb(214, 218, 226),
            accent: Color::rgb(37, 99, 235),
            on_accent: Color::WHITE,
            danger: Color::rgb(200, 30, 50),
            shadow: Color::rgb(13, 20, 51),
            control_radius: 10.0,
            panel_radius: 16.0,
        }
    }

    pub const fn dark() -> Self {
        Self {
            background: Color::rgb(17, 19, 24),
            surface: Color::rgb(29, 32, 40),
            text: Color::rgb(236, 238, 243),
            muted: Color::rgb(155, 163, 178),
            border: Color::rgb(58, 63, 76),
            accent: Color::rgb(52, 105, 230),
            on_accent: Color::WHITE,
            danger: Color::rgb(248, 113, 125),
            shadow: Color::rgb(0, 0, 0),
            ..Self::light()
        }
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
    Text,
    Muted,
    Border,
    Accent,
    OnAccent,
    Danger,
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
                Token::Text => theme.text,
                Token::Muted => theme.muted,
                Token::Border => theme.border,
                Token::Accent => theme.accent,
                Token::OnAccent => theme.on_accent,
                Token::Danger => theme.danger,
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

    #[test]
    fn text_meets_the_wcag_aa_contrast() {
        for (name, t) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (pair, a, b) in [
                ("text on background", t.text, t.background),
                ("text on surface", t.text, t.surface),
                ("muted on background", t.muted, t.background),
                ("muted on surface", t.muted, t.surface),
                ("on_accent on accent", t.on_accent, t.accent),
                ("danger on surface", t.danger, t.surface),
            ] {
                let (a, b) = (luminance(a), luminance(b));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{name}: {pair} is {ratio:.2}");
            }
        }
    }
}
