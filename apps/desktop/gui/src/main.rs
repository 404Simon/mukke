#![forbid(unsafe_code)]

mod activity;
mod artwork;
mod beat_map;
mod cards;
mod commands;
mod dialogs;
mod format;
mod icons;
mod ingest;
mod keys;
mod link;
mod login;
mod menu;
mod now_playing;
mod pages;
mod palette;
mod player_bar;
mod queue;
mod shell;
mod state;
mod theme;
mod tone;
mod tracks;
mod widgets;

#[cfg(test)]
mod tests;

use rune::{App, AppHandle, AppSpec, Key, KeyEvent, Tx};

use artwork::Artwork;
use link::Link;
use state::State;

const FIGTREE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/figtree.ttf"));
const SOFIA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sofia.ttf"));
const SIZE: (f32, f32) = (1440.0, 900.0);
const MIN_SIZE: (f32, f32) = (760.0, 520.0);

fn main() {
    let mut spec = spec();
    spec.setup = Some(|state, waker| {
        if let Some(link) = &state.link {
            state.artwork = Some(Artwork::new(waker, link.clone()));
        }
    });
    app(spec, Link::start).run();
}

fn spec() -> AppSpec<State> {
    let mut spec = AppSpec::new("mukke", SIZE, State::new, shell::view);
    spec.min_size = Some(MIN_SIZE);
    spec.fonts = &[FIGTREE, SOFIA];
    spec.families = ("Figtree", "ui-monospace");
    spec.poll = Some(State::poll);
    spec.on_key = Some(on_key);
    spec
}

fn app(
    spec: AppSpec<State>,
    connect: impl FnOnce(AppHandle<State>) -> Link + 'static,
) -> App<State> {
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || {
        let mut state = State::new();
        state.link = Some(connect(handle));
        state
    })
    .app_id("mukke")
    .on_key_capture(keys::capture)
}

fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key != Key::Escape || !s.takes_keys() {
        return false;
    }
    if tx.text_focused() {
        tx.blur();
    } else if s.now_playing_open {
        s.now_playing_open = false;
    } else if s.pages.is_selecting() {
        s.pages.clear_selection();
    } else {
        return false;
    }
    true
}
