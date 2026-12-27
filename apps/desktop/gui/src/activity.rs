use mukke_api::library::{ActivityPeriod, SongTotal};
use rune::{El, col, el, row, text};

use crate::format::bytes;
use crate::icons::Icon;
use crate::theme::{self, Palette, poster, tabular};

type Column = (&'static str, Icon, fn(&ActivityPeriod) -> SongTotal);

const COLUMNS: [Column; 3] = [
    ("Liked", Icon::Heart, |period| period.liked),
    ("Listened", Icon::Headphones, |period| period.listened),
    ("Added", Icon::Plus, |period| period.added),
];
const HEADER: f32 = 32.0;
const LINE: f32 = 36.0;
const SIZE: f32 = 72.0;

fn period_name(days: i64) -> String {
    match days {
        1 => "24 hours".to_owned(),
        365 => "Year".to_owned(),
        _ => format!("{days} days"),
    }
}

pub fn activity_table(p: &Palette, activity: &[ActivityPeriod]) -> El {
    let names = COLUMNS.iter().map(|(name, icon, _)| {
        cell()
            .gap(6.0)
            .items_center()
            .child(icon.draw(14.0).color(p.tint))
            .child(
                text(*name)
                    .font(theme::SMALL_MEDIUM)
                    .color(p.muted_foreground),
            )
    });
    let header = row()
        .w_full()
        .h(HEADER)
        .items_center()
        .child(el().w_frac(0.25))
        .children(names);
    let periods = activity.iter().map(|period| {
        let name = text(period_name(period.days))
            .font(theme::SMALL_MEDIUM)
            .color(p.foreground);
        let totals = COLUMNS
            .iter()
            .map(|(.., total)| song_total(p, total(period)));
        col()
            .w_full()
            .child(el().w_full().h(1.0).fill(p.wash(0.08)))
            .child(
                row()
                    .w_full()
                    .h(LINE)
                    .items_center()
                    .child(el().w_frac(0.25).child(name))
                    .children(totals),
            )
    });
    col().w_full().child(header).children(periods)
}

fn cell() -> El {
    row().w_frac(0.25).justify_end()
}

fn song_total(p: &Palette, total: SongTotal) -> El {
    let color = if total.songs == 0 {
        p.muted_foreground
    } else {
        p.foreground
    };
    let size = bytes(total.bytes.try_into().unwrap_or(0));
    cell()
        .items_center()
        .child(
            text(total.songs.to_string())
                .font(poster(24.0))
                .color(color),
        )
        .child(
            row().w(SIZE).justify_end().child(
                text(format!("({size})"))
                    .font(tabular(theme::TINY))
                    .color(p.muted_foreground),
            ),
        )
}
