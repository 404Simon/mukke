use rune::tok::{Family, TextStyle};
use rune::{Color, oklch_mapped};

use crate::tone::Tone;

const POSTER: Family = Family::Named("Sofia Sans Extra Condensed");

pub const RADIUS_SMALL: f32 = 6.0;
pub const RADIUS: f32 = 8.0;
pub const RADIUS_LARGE: f32 = 12.0;
pub const RADIUS_PAGE: f32 = 16.0;
pub const CONTROL: f32 = 36.0;
pub const ROW: f32 = 56.0;
pub const ICON: f32 = 18.0;
pub const TOPBAR: f32 = 56.0;
pub const GUTTER: f32 = 28.0;

pub const BODY: TextStyle = figtree(16.0, 400.0, 23.0);
pub const BODY_MEDIUM: TextStyle = figtree(16.0, 500.0, 23.0);
pub const BODY_STRONG: TextStyle = figtree(16.0, 600.0, 23.0);
pub const LARGE: TextStyle = figtree(18.0, 400.0, 28.0);
pub const SMALL: TextStyle = figtree(14.0, 400.0, 20.0);
pub const SMALL_MEDIUM: TextStyle = figtree(14.0, 500.0, 20.0);
pub const SMALL_STRONG: TextStyle = figtree(14.0, 600.0, 20.0);
pub const TINY: TextStyle = figtree(12.0, 500.0, 16.0);
pub const TINY_STRONG: TextStyle = figtree(12.0, 600.0, 16.0);
pub const BADGE: TextStyle = figtree(10.0, 700.0, 12.0);
pub const LYRICS: TextStyle = figtree(30.0, 700.0, 37.5);
pub const LYRICS_SMALL: TextStyle = figtree(20.0, 700.0, 25.0);

const fn figtree(size: f32, weight: f32, line_height: f32) -> TextStyle {
    let mut style = TextStyle::new(size, weight);
    style.line_height = line_height;
    style
}

pub const fn tabular(mut style: TextStyle) -> TextStyle {
    style.features = "'tnum' 1";
    style
}

pub fn poster(size: f32) -> TextStyle {
    TextStyle {
        family: POSTER,
        line_height: size * 0.92,
        tracking: size * -0.005,
        ..TextStyle::new(size, 800.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Color,
    pub foreground: Color,
    pub popover: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub accent: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub tint: Color,
    pub sidebar: Color,
    pub deck: Color,
    pub poster: Color,
    pub border: Color,
    pub like: Color,
    pub danger: Color,
}

impl Palette {
    pub fn base(dark: bool) -> Self {
        Self::build(dark, 100.0, 0.08, 0.18, false)
    }

    pub fn toned(dark: bool, tone: Tone) -> Self {
        Self::build(dark, tone.hue, tone.strength, 0.15 * tone.strength, false)
    }

    pub fn inked(dark: bool, tone: Tone) -> Self {
        Self::build(dark, tone.hue, tone.strength, 0.15 * tone.strength, true)
    }

    fn build(dark: bool, hue: f32, neutral: f32, vivid: f32, inked: bool) -> Self {
        let mix = |lightness: f32, chroma: f32| oklch_mapped(lightness, chroma * neutral, hue);
        let primary = oklch_mapped(0.88, vivid, hue);
        let primary_foreground = mix(0.2, 0.05);
        if dark {
            return Self {
                dark,
                background: mix(0.17, 0.035),
                foreground: mix(0.97, 0.012),
                popover: mix(0.25, 0.04),
                muted: mix(0.265, 0.045),
                muted_foreground: mix(0.75, 0.045),
                accent: mix(0.31, 0.05),
                border: mix(0.33, 0.05),
                primary,
                primary_foreground,
                tint: primary,
                sidebar: mix(0.125, 0.02),
                deck: mix(0.28, 0.08),
                poster: mix(0.42, 0.15),
                like: oklch_mapped(0.7, 0.2, 15.0),
                danger: oklch_mapped(0.74, 0.16, 25.0),
            };
        }
        Self {
            dark,
            background: mix(0.975, 0.02),
            foreground: mix(0.2, 0.03),
            popover: mix(0.995, 0.006),
            muted: mix(0.935, 0.03),
            muted_foreground: mix(0.45, 0.05),
            accent: mix(0.915, 0.04),
            border: mix(0.88, 0.04),
            primary: if inked {
                oklch_mapped(0.3, 0.6 * vivid, hue)
            } else {
                primary
            },
            primary_foreground: if inked {
                mix(0.98, 0.02)
            } else {
                primary_foreground
            },
            tint: oklch_mapped(0.45, 0.7 * vivid, hue),
            sidebar: mix(0.935, 0.03),
            deck: mix(0.9, 0.09),
            poster: mix(0.86, 0.14),
            like: oklch_mapped(0.58, 0.22, 20.0),
            danger: oklch_mapped(0.5, 0.2, 25.0),
        }
    }

    pub fn wash(&self, strength: f32) -> Color {
        self.foreground.alpha(strength)
    }

    pub fn hover(&self) -> Color {
        self.wash(0.07)
    }

    pub fn cover_hover(&self) -> Color {
        self.wash(0.18)
    }

    pub fn primary_hover(&self) -> Color {
        self.primary.alpha(0.85)
    }
}
