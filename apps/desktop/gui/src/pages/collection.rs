use rune::{El, col, el, row, text};

use crate::theme::{self, GUTTER, Palette, TOPBAR, poster, tabular};
use crate::widgets::shadow;

const WIDE: f32 = 1024.0;

pub fn cover_size(width: f32) -> f32 {
    if width >= WIDE { 288.0 } else { 224.0 }
}

pub fn title_size(title: &str, width: f32) -> f32 {
    let wide = width >= WIDE;
    match title.chars().count() {
        0..=14 => {
            if wide {
                144.0
            } else {
                96.0
            }
        }
        15..=28 => {
            if wide {
                120.0
            } else {
                72.0
            }
        }
        _ => {
            if wide {
                72.0
            } else {
                60.0
            }
        }
    }
}

pub fn title(p: &Palette, title: &str, width: f32) -> El {
    text(title)
        .role("heading")
        .font(poster(title_size(title, width)))
        .color(p.foreground)
        .wrap()
        .max_lines(3)
}

pub fn dot(p: &Palette) -> El {
    text("·").font(theme::BODY).color(p.wash(0.8))
}

pub fn detail(p: &Palette, content: impl Into<String>) -> El {
    text(content.into())
        .font(tabular(theme::BODY))
        .color(p.wash(0.8))
}

pub fn header(
    p: &Palette,
    width: f32,
    cover: El,
    round: bool,
    heading: El,
    meta: Vec<El>,
    actions: Vec<El>,
) -> El {
    let size = cover_size(width);
    let radius = if round {
        size / 2.0
    } else {
        theme::RADIUS_LARGE
    };
    row()
        .w_full()
        .px(GUTTER)
        .pt(TOPBAR + 20.0)
        .pb(24.0)
        .gap(32.0)
        .items_end()
        .child(
            el().size(size, size)
                .radius(radius)
                .box_shadow(shadow(p.dark, true))
                .child(cover.radius(radius)),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(16.0)
                .child(
                    col().w_full().child(heading).child(
                        row()
                            .w_full()
                            .mt(10.0)
                            .gap(8.0)
                            .flex_wrap()
                            .items_center()
                            .children(meta),
                    ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .flex_wrap()
                        .items_center()
                        .children(actions),
                ),
        )
}
