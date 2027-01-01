use mukke_api::Id;
use mukke_api::discover::{Suggestion, Suggestions};
use mukke_desktop_core::protocol::{Control, Method};
use rune::{Color, Cursor, El, Tx, col, el, row, text};
use serde_json::Value;

use super::Page;
use crate::icons::Icon;
use crate::link::Link;
use crate::menu::{Entry, with_menu};
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, ICON, Palette, RADIUS, RADIUS_LARGE};
use crate::widgets::{
    Button, Variant, centered_spinner, empty_state, hoverable, icon_button, letter_cover, picture,
};

#[derive(Default)]
pub struct Discover {
    seed: Option<Id>,
    suggestions: Option<Suggestions>,
    error: Option<String>,
}

impl Discover {
    pub fn is_working(&self) -> bool {
        self.suggestions
            .as_ref()
            .is_some_and(|suggestions| suggestions.working)
    }
}

fn list_path(seed: Option<Id>) -> String {
    seed.map_or_else(
        || "suggestions".to_owned(),
        |id| format!("tracks/{id}/suggestions"),
    )
}

pub fn load(s: &mut State, seed: Option<Id>) {
    if s.pages.discover.seed != seed {
        s.pages.discover = Discover {
            seed,
            ..Discover::default()
        };
    }
    fetch(s.link(), seed);
}

pub fn fetch(link: &Link, seed: Option<Id>) {
    link.call(
        Method::Get,
        list_path(seed),
        None,
        move |s: &mut State, result: Result<Suggestions, String>, _| {
            let discover = &mut s.pages.discover;
            if discover.seed != seed {
                return;
            }
            match result {
                Ok(suggestions) => {
                    let searched = suggestions.working || suggestions.refreshed_at.is_some();
                    discover.suggestions = Some(suggestions);
                    discover.error = None;
                    if seed.is_some() && !searched {
                        refresh(s);
                    }
                }
                Err(error) => discover.error = Some(error),
            }
        },
    );
}

fn answer(s: &mut State, id: Id, method: Method, path: String, done: Option<&'static str>) {
    let previewed = s.playback.as_ref().and_then(|playback| playback.preview);
    if previewed == Some(id) {
        s.control(Control::Preview(None));
    }
    if let Some(suggestions) = &mut s.pages.discover.suggestions {
        suggestions.items.retain(|item| item.id != id);
    }
    s.link().call(
        method,
        path,
        None,
        move |s: &mut State, result: Result<Value, String>, tx| match result {
            Ok(_) => {
                if let Some(done) = done {
                    s.toast(done, tx);
                }
            }
            Err(message) => {
                s.toast(message, tx);
                load(s, s.pages.discover.seed);
            }
        },
    );
}

fn refresh(s: &mut State) {
    let seed = s.pages.discover.seed;
    s.link().call(
        Method::Post,
        format!("{}/refresh", list_path(seed)),
        None,
        move |s: &mut State, result: Result<Value, String>, tx| match result {
            Ok(_) => fetch(s.link(), seed),
            Err(message) => s.toast(message, tx),
        },
    );
}

pub fn view(s: &State, p: &Palette, _: Frame) -> Page {
    let header = page_header(
        p,
        "Discover",
        Some("New songs that sound like the ones you love.".to_owned()),
        vec![find_more(s, p)],
    );
    let content = list(s, p, "Like or play more songs so mukke learns what fits.");
    Page::plain(p, "Discover", vec![header, content])
}

pub fn find_more(s: &State, p: &Palette) -> El {
    let discover = &s.pages.discover;
    let working = discover.is_working();
    Button::new(if working { "Listening" } else { "Find more" })
        .icon(Icon::Refresh)
        .variant(Variant::Outline)
        .busy(working)
        .enabled(discover.suggestions.is_some())
        .build(p, "find-more")
        .on_press(|s: &mut State| refresh(s))
}

pub fn list(s: &State, p: &Palette, empty_hint: &str) -> El {
    let discover = &s.pages.discover;
    match (&discover.error, &discover.suggestions) {
        (Some(error), _) => {
            let retry = Button::new("Try again")
                .build(p, "discover-retry")
                .on_press(|s: &mut State| load(s, s.pages.discover.seed));
            empty_state(p, None, "Couldn't load suggestions", error, Some(retry))
        }
        (None, None) => centered_spinner(p),
        (None, Some(suggestions)) if suggestions.items.is_empty() => {
            let (title, description) = if discover.is_working() {
                (
                    "Listening to new music",
                    "This takes a few minutes. You can leave this page.",
                )
            } else {
                ("Nothing close enough", empty_hint)
            };
            empty_state(p, Some(Icon::Discover), title, description, None)
        }
        (None, Some(suggestions)) => col().w_full().children(
            suggestions
                .items
                .iter()
                .map(|suggestion| suggestion_row(s, p, suggestion)),
        ),
    }
}

fn suggestion_row(s: &State, p: &Palette, suggestion: &Suggestion) -> El {
    let id = suggestion.id;
    let playing = s.playback.as_ref().and_then(|playback| playback.preview) == Some(id);
    let title = &suggestion.title;
    let glyph = if playing { Icon::Pause } else { Icon::Play };
    let image = match (&suggestion.thumbnail_url, &s.artwork) {
        (Some(url), Some(artwork)) => picture(p, artwork.picture(url), title, 64.0),
        _ => letter_cover(p.dark, title, 64.0),
    };
    let preview = el()
        .key(format!("preview-{id}"))
        .role("button")
        .label(if playing {
            format!("Stop {title}")
        } else {
            format!("Preview {title}")
        })
        .hover_group()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(64.0, 64.0)
        .child(image.radius(RADIUS))
        .child(
            el().size(64.0, 64.0)
                .absolute(0.0, 0.0)
                .center()
                .radius(RADIUS)
                .fill(Color::BLACK.alpha(0.4))
                .group_fill(Color::BLACK.alpha(0.15))
                .child(glyph.filled(24.0).color(Color::WHITE)),
        )
        .on_press(move |s: &mut State| {
            s.control(Control::Preview((!playing).then_some(id)));
        });
    let mut lines = col()
        .grow(1.0)
        .shrink()
        .child(
            text(title.clone())
                .font(theme::BODY_MEDIUM)
                .color(p.foreground)
                .truncate(),
        )
        .child(
            text(suggestion.artists.join(", "))
                .font(theme::SMALL)
                .color(p.foreground)
                .truncate(),
        );
    let because = Some(suggestion.because).filter(|id| s.pages.discover.seed != Some(*id));
    if let Some(reason) = because.and_then(|id| s.library.track(id)) {
        let album = reason.album_id;
        lines = lines.child(hoverable(
            text(format!("Because you like {}", reason.title))
                .key(format!("because-{id}"))
                .py(2.0)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .group_color(p.foreground)
                .cursor(Cursor::Pointer)
                .truncate()
                .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Album(album), tx)),
        ));
    }
    let element = row()
        .key(format!("suggestion-{id}"))
        .mx(16.0)
        .px(12.0)
        .py(8.0)
        .gap(16.0)
        .items_center()
        .radius(RADIUS_LARGE)
        .hover_fill(p.hover())
        .child(preview)
        .child(lines)
        .child(
            icon_button(
                p,
                format!("add-{id}"),
                Icon::Plus.draw(ICON).color(p.primary_foreground),
                "Add to library",
                Variant::Primary,
            )
            .on_press(move |s: &mut State| add(s, id)),
        )
        .child(
            icon_button(
                p,
                format!("dismiss-{id}"),
                Icon::Close.draw(ICON).color(p.muted_foreground),
                "Not interested",
                Variant::Ghost,
            )
            .on_press(move |s: &mut State| dismiss(s, id)),
        );
    with_menu(element, move |s| suggestion_entries(s, id))
}

fn add(s: &mut State, id: Id) {
    let path = format!("suggestions/{id}/add");
    answer(s, id, Method::Post, path, Some("Adding to your library"));
}

fn dismiss(s: &mut State, id: Id) {
    answer(s, id, Method::Delete, format!("suggestions/{id}"), None);
}

fn suggestion_entries(s: &State, id: Id) -> Vec<Entry> {
    let playing = s.playback.as_ref().and_then(|playback| playback.preview) == Some(id);
    let (icon, label) = if playing {
        (Icon::Pause, "Stop preview")
    } else {
        (Icon::Play, "Preview")
    };
    vec![
        Entry::new(icon, label, move |s, _| {
            s.control(Control::Preview((!playing).then_some(id)));
        }),
        Entry::new(Icon::Plus, "Add to library", move |s, _| add(s, id)),
        Entry::new(Icon::Close, "Not interested", move |s, _| dismiss(s, id)),
    ]
}
