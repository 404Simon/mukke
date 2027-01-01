use mukke_api::Id;
use rune::tok::TextStyle;
use rune::{
    Align, Color, Cursor, El, Link, LinkPaint, LoopSpec, Shadow, SurfaceFit, TextEdit, Transition,
    Tx, col, el, row, text, text_input,
};

use crate::artwork::Cover;
use crate::icons::Icon;
use crate::state::State;
use crate::theme::{self, CONTROL, ICON, Palette, RADIUS, RADIUS_SMALL, poster};
use crate::tone::Tone;

const SPIN_SECONDS: f64 = 1.0;
const LARGE: f32 = CONTROL + 10.0;
const SMALL: f32 = CONTROL - 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Outline,
    Ghost,
    Danger,
}

struct Paint {
    fill: Color,
    hover: Color,
    ink: Color,
}

impl Variant {
    fn ring(self, element: El, p: &Palette) -> El {
        match self {
            Self::Primary | Self::Secondary | Self::Danger => {
                element.focus_ring(2.0, 2.0, p.foreground)
            }
            Self::Outline | Self::Ghost => element,
        }
    }

    fn paint(self, p: &Palette) -> Paint {
        let solid = |fill: Color, ink| Paint {
            fill,
            hover: fill.alpha(0.85),
            ink,
        };
        match self {
            Self::Primary => solid(p.primary, p.primary_foreground),
            Self::Secondary => solid(p.foreground, p.background),
            Self::Danger => solid(p.danger, p.background),
            Self::Outline => Paint {
                fill: p.wash(0.1),
                hover: p.wash(0.16),
                ink: p.foreground,
            },
            Self::Ghost => Paint {
                fill: Color::TRANSPARENT,
                hover: p.wash(0.1),
                ink: p.foreground,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Normal,
    Large,
}

pub struct Button {
    label: String,
    icon: Option<Icon>,
    filled: bool,
    variant: Variant,
    size: Size,
    busy: bool,
    enabled: bool,
    ink: Option<Color>,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            filled: false,
            variant: Variant::Primary,
            size: Size::Normal,
            busy: false,
            enabled: true,
            ink: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn filled(mut self) -> Self {
        self.filled = true;
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    pub fn build(self, p: &Palette, key: impl Into<String>) -> El {
        let paint = self.variant.paint(p);
        let ink = self.ink.unwrap_or(paint.ink);
        let (height, padding, font) = match self.size {
            Size::Small => (SMALL, 12.0, theme::TINY_STRONG),
            Size::Normal => (CONTROL, 16.0, theme::SMALL_STRONG),
            Size::Large => (LARGE, 24.0, theme::BODY_STRONG),
        };
        let mut content = row()
            .key(key.into())
            .role("button")
            .label(self.label.clone())
            .h(height)
            .px(padding)
            .gap(8.0)
            .center()
            .radius(height / 2.0)
            .fill(paint.fill)
            .hover_fill(paint.hover)
            .press_scale(0.97);
        content = self.variant.ring(content, p);
        content = pressable(content, self.enabled && !self.busy);
        if self.busy {
            content = content.child(spinner(ICON, ink));
        } else if let Some(icon) = self.icon {
            let drawn = if self.filled {
                icon.filled(ICON)
            } else {
                icon.draw(ICON)
            };
            content = content.child(drawn.color(ink));
        }
        content.child(text(self.label).font(font).color(ink))
    }
}

pub fn hoverable(text: El) -> El {
    row().shrink().hover_group().child(text)
}

pub fn hover_wash(p: &Palette, radius: f32) -> El {
    let edge = Some(0.0);
    el().pin(edge, edge, edge, edge)
        .radius(radius)
        .group_fill(p.cover_hover())
}

pub fn text_link(p: &Palette, label: String) -> El {
    let paint = LinkPaint::default().underline(p.foreground);
    let link = Link::new(0..label.len(), "open").hover(paint);
    text(label).color(p.foreground).link(link)
}

pub fn pressable(element: El, enabled: bool) -> El {
    if enabled {
        element
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
    } else {
        element.disabled(true).opacity(0.64)
    }
}

pub fn icon_button(
    p: &Palette,
    key: impl Into<String>,
    glyph: El,
    label: impl Into<String>,
    variant: Variant,
) -> El {
    let paint = variant.paint(p);
    let label = label.into();
    let element = el()
        .key(key.into())
        .role("button")
        .label(label.clone())
        .help(label)
        .size(CONTROL, CONTROL)
        .center()
        .radius(CONTROL / 2.0)
        .fill(paint.fill)
        .hover_fill(paint.hover)
        .press_scale(0.97)
        .child(glyph);
    pressable(variant.ring(element, p), true)
}

pub fn toggle_button(
    p: &Palette,
    key: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    pressed: bool,
) -> El {
    let ink = if pressed { p.foreground } else { p.wash(0.75) };
    let button = icon_button(p, key, icon.draw(ICON).color(ink), label, Variant::Ghost);
    if pressed {
        button.fill(p.wash(0.15)).a11y_selected(true)
    } else {
        button
    }
}

pub fn spinner(size: f32, color: Color) -> El {
    Icon::Spinner
        .draw(size)
        .color(color)
        .looping(LoopSpec::rotation(SPIN_SECONDS))
}

pub fn pill(p: &Palette, key: impl Into<String>, label: &str, icon: Option<Icon>, on: bool) -> El {
    let (fill, hover, ink) = if on {
        (p.foreground, p.foreground, p.background)
    } else {
        (p.wash(0.08), p.wash(0.14), p.foreground)
    };
    let mut element = row()
        .key(key.into())
        .role("tab")
        .label(label)
        .a11y_selected(on)
        .h(CONTROL)
        .px(16.0)
        .gap(8.0)
        .center()
        .radius(CONTROL / 2.0)
        .fill(fill)
        .hover_fill(hover);
    if let Some(icon) = icon {
        element = element.child(icon.draw(16.0).color(ink));
    }
    pressable(element, true).child(text(label).font(theme::SMALL_STRONG).color(ink))
}

pub fn field(p: &Palette, edit: &TextEdit, key: &str, placeholder: &str) -> El {
    text_input(edit, theme::SMALL)
        .key(key)
        .label(placeholder)
        .placeholder(placeholder, p.muted_foreground)
        .color(p.foreground)
        .caret(p.foreground, p.primary.alpha(0.5))
        .single_line()
        .h(CONTROL)
        .w_full()
        .px(16.0)
        .align_y(Align::Center)
        .radius(CONTROL / 2.0)
        .fill(p.wash(0.08))
        .hover_fill(p.wash(0.11))
        .focus_border(p.tint)
}

pub fn search_field(p: &Palette, input: El, height: f32) -> El {
    let icon_size = if height > CONTROL { 20.0 } else { 16.0 };
    let font = if height > CONTROL {
        theme::LARGE
    } else {
        theme::SMALL
    };
    el().w_full()
        .h(height)
        .child(
            input
                .font(font)
                .h(height)
                .radius(height / 2.0)
                .pl(icon_size + 24.0),
        )
        .child(
            Icon::Search
                .draw(icon_size)
                .color(p.muted_foreground)
                .absolute(14.0, (height - icon_size) / 2.0)
                .hit(),
        )
}

pub fn clearable(
    p: &Palette,
    search: El,
    key: &str,
    filled: bool,
    clear: fn(&mut State, &mut Tx),
) -> El {
    let button = filled.then(|| {
        let glyph = Icon::Close.draw(ICON).color(p.foreground);
        icon_button(p, key, glyph, "Clear search", Variant::Ghost)
            .pin(None, Some(8.0), Some(6.0), None)
            .on_press(clear)
    });
    search.children(button)
}

pub fn password_field(
    s: &State,
    p: &Palette,
    label: &str,
    edit: &TextEdit,
    key: &'static str,
    lens: fn(&mut State) -> Option<&mut TextEdit>,
    submit: fn(&mut State),
) -> El {
    let revealed = s.revealed == Some(key);
    let mut input = field(p, edit, key, "")
        .label(label)
        .pr(CONTROL + 8.0)
        .on_edit_opt(lens)
        .on_submit(move |s: &mut State, _: &mut Tx| submit(s));
    if !revealed {
        input = input.secure();
    }
    let (icon, label) = if revealed {
        (Icon::EyeOff, "Hide password")
    } else {
        (Icon::Eye, "Show password")
    };
    let glyph = icon.draw(ICON).color(p.muted_foreground);
    el().w_full().h(CONTROL).child(input).child(
        icon_button(p, format!("reveal-{key}"), glyph, label, Variant::Ghost)
            .pin(None, Some(0.0), Some(4.0), None)
            .on_press(move |s: &mut State| s.revealed = (!revealed).then_some(key)),
    )
}

pub fn badge(p: &Palette, label: &str) -> El {
    el().px(8.0)
        .py(2.0)
        .radius(10.0)
        .fill(p.wash(0.12))
        .child(text(label).font(theme::TINY_STRONG).color(p.foreground))
}

pub fn progress_bar(p: &Palette, progress: f32) -> El {
    el().w_full()
        .h(6.0)
        .radius(3.0)
        .fill(p.wash(0.15))
        .child(el().h(6.0).radius(3.0).w_frac(progress).fill(p.tint))
}

pub fn select(p: &Palette, key: &str, label: &str, value: &str) -> El {
    let element = row()
        .key(key)
        .role("button")
        .label(format!("{label}: {value}"))
        .h(CONTROL)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .radius(CONTROL / 2.0)
        .fill(p.wash(0.1))
        .hover_fill(p.wash(0.16));
    pressable(element, true)
        .child(
            text(value)
                .font(theme::SMALL_STRONG)
                .color(p.foreground)
                .truncate(),
        )
        .child(Icon::ChevronDown.draw(16.0).color(p.muted_foreground))
}

pub fn switch(p: &Palette, key: &str, label: &str, on: bool) -> El {
    let (width, height) = (CONTROL * 1.2, CONTROL * 2.0 / 3.0);
    let knob = height - 4.0;
    let element = el()
        .key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .size(width, height)
        .radius(height / 2.0)
        .fill(if on {
            p.primary
        } else {
            p.muted_foreground.alpha(0.35)
        });
    pressable(element, true).child(
        el().key(format!("{key}-knob"))
            .size(knob, knob)
            .radius(knob / 2.0)
            .fill(p.background)
            .absolute(if on { width - knob - 2.0 } else { 2.0 }, 2.0),
    )
}

pub fn slider(p: &Palette, key: &str, label: &str, value: f32) -> El {
    const KNOB: f32 = 14.0;
    let value = value.clamp(0.0, 1.0);
    let track = |color| el().h(4.0).radius(2.0).fill(color);
    row()
        .key(key)
        .role("slider")
        .label(label)
        .range_value(value.into(), 0.0, 1.0)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .h(CONTROL)
        .grow(1.0)
        .items_center()
        .child(track(p.foreground).grow(value.max(0.0001)))
        .child(el().size(KNOB, KNOB).radius(KNOB / 2.0).fill(p.foreground))
        .child(track(p.wash(0.2)).grow((1.0 - value).max(0.0001)))
}

pub fn keycap(p: &Palette, label: &str) -> El {
    row()
        .h(20.0)
        .min_w(20.0)
        .px(6.0)
        .center()
        .radius(RADIUS_SMALL)
        .fill(p.muted)
        .border(1.0, p.border)
        .child(
            text(label)
                .font(TextStyle {
                    size: 11.0,
                    ..theme::TINY
                })
                .color(p.muted_foreground),
        )
}

pub fn empty_state(
    p: &Palette,
    icon: Option<Icon>,
    title: &str,
    description: &str,
    action: Option<El>,
) -> El {
    let mut element = col()
        .w_full()
        .items_center()
        .justify_center()
        .gap(12.0)
        .px(24.0)
        .py(56.0);
    if let Some(icon) = icon {
        element = element.child(icon.draw(32.0).color(p.tint));
    }
    element = element.child(text(title).font(poster(30.0)).color(p.foreground));
    if !description.is_empty() {
        element = element.child(
            text(description)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .align(Align::Center)
                .wrap()
                .max_w(384.0),
        );
    }
    element.children(action.map(|action| el().mt(8.0).child(action)))
}

pub fn centered_spinner(p: &Palette) -> El {
    el().w_full()
        .py(96.0)
        .center()
        .child(spinner(20.0, p.muted_foreground))
}

pub fn alert(p: &Palette, message: &str) -> El {
    el().w_full()
        .px(12.0)
        .py(8.0)
        .radius(RADIUS)
        .fill(p.danger.alpha(0.15))
        .role("alert")
        .child(text(message).font(theme::SMALL).color(p.danger).wrap())
}

pub fn shadow(dark: bool, large: bool) -> Shadow {
    let strength = if dark { 0.45 } else { 0.18 };
    Shadow {
        x: 0.0,
        y: if large { 25.0 } else { 12.0 },
        blur: if large { 50.0 } else { 28.0 },
        spread: if large { -12.0 } else { -4.0 },
        color: Color::BLACK.alpha(strength),
        inset: false,
    }
}

pub fn popover(p: &Palette) -> El {
    col()
        .radius(RADIUS + 4.0)
        .padding(6.0)
        .fill(p.popover.alpha(0.96))
        .border(1.0, p.wash(0.1))
        .box_shadow(shadow(p.dark, false))
        .transition(Transition::scale(0.96))
}

pub fn letter_cover(dark: bool, name: &str, size: f32) -> El {
    let p = Palette::toned(dark, Tone::of_text(name));
    let letter: String = name
        .trim()
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    el().size(size, size).center().fill(p.poster).child(
        text(letter)
            .font(TextStyle {
                line_height: size * 0.88,
                ..poster(size * 0.88)
            })
            .color(p.foreground.alpha(0.8))
            .mt(size * 0.1),
    )
}

pub fn cover(s: &State, p: &Palette, artwork: Option<Id>, name: &str, size: f32) -> El {
    let Some((id, artworks)) = artwork.zip(s.artwork.as_ref()) else {
        return letter_cover(p.dark, name, size).radius(RADIUS_SMALL);
    };
    picture(p, artworks.cover(id, size), name, size)
}

pub fn picture(p: &Palette, image: Cover, name: &str, size: f32) -> El {
    let element = match image {
        Cover::Ready(pixels) => el().size(size, size).pixels_fit(&pixels, SurfaceFit::Fill),
        Cover::Pending => el().size(size, size).fill(p.wash(0.08)),
        Cover::Missing => letter_cover(p.dark, name, size),
    };
    element.radius(RADIUS_SMALL)
}

pub fn playing_bars(color: Color, playing: bool) -> El {
    let bar = |phase: f64| {
        let element = el().w(4.0).h(14.0).fill(color).origin(0.5, 1.0);
        if playing {
            element.looping(LoopSpec::opacity(0.9, phase, 0.35, 1.0))
        } else {
            element.h(5.0)
        }
    };
    row()
        .size(16.0, 14.0)
        .gap(2.0)
        .items_end()
        .child(bar(0.0))
        .child(bar(0.35))
        .child(bar(0.65))
}
