#![forbid(unsafe_code)]

mod artwork;
mod beat_map;
mod cards;
mod dialogs;
mod format;
mod icons;
mod ingest;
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

use mukke_desktop_core::protocol::Control;
use rune::{App, AppSpec, Key, KeyEvent, Mods, Tx};

use artwork::Artwork;
use link::Link;
use state::State;

const FIGTREE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/figtree.ttf"));
const SOFIA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sofia.ttf"));
const SIZE: (f32, f32) = (1440.0, 900.0);
const MIN_SIZE: (f32, f32) = (760.0, 520.0);

fn main() {
    let mut spec = AppSpec::new("mukke", SIZE, State::new, shell::view);
    spec.min_size = Some(MIN_SIZE);
    spec.fonts = &[FIGTREE, SOFIA];
    spec.families = ("Figtree", "ui-monospace");
    spec.setup = Some(|state, waker| {
        if let Some(link) = &state.link {
            state.artwork = Some(Artwork::new(waker, link.clone()));
        }
    });
    spec.poll = Some(State::poll);
    spec.on_key = Some(on_key);
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || {
        let mut state = State::new();
        state.link = Some(Link::start(handle));
        state
    })
    .app_id("mukke")
    .on_key_capture(on_shortcut)
    .run();
}

fn on_shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.is_command('k') {
        if s.palette.take().is_none() {
            s.open_palette(tx);
        }
        return true;
    }
    if event.mods.alt && event.key == Key::Left {
        s.go_back(tx);
        return true;
    }
    let is_space = event.key == Key::Text(" ".to_owned()) && event.mods == Mods::default();
    if is_space && takes_keys(s) && !tx.text_focused() && !tx.focus_visible() {
        if !tx.key_repeat() {
            s.control(Control::Toggle);
        }
        return true;
    }
    false
}

fn takes_keys(s: &State) -> bool {
    let covered = s.dialog.is_some() || s.menu.is_some() || s.palette.is_some();
    s.account.is_some() && !covered
}

fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !takes_keys(s) {
        return false;
    }
    match &event.key {
        Key::Escape if s.now_playing_open => {
            s.now_playing_open = false;
            true
        }
        Key::Escape if s.pages.is_selecting() => {
            s.pages.clear_selection();
            true
        }
        Key::Text(typed) if !event.mods.cmd && !event.mods.alt => {
            palette::run_shortcut(s, typed, tx)
        }
        _ => false,
    }
}
