use std::collections::HashMap;
use std::fmt;

use mukke_desktop_core::protocol::{KeyProfile, KeySettings};
use mukke_desktop_core::text::{matches, tokenize};
use rune::{Key, KeyEvent, Tx};

use crate::commands::{COMMANDS, Command, Run, SEARCH};
use crate::dialogs::{Dialog, SHORTCUT_SEARCH};
use crate::pages::{content_key, is_list};
use crate::state::State;

const NAMED: [(&str, &str, Key); 14] = [
    ("enter", "Enter", Key::Enter),
    ("backspace", "Backspace", Key::Backspace),
    ("delete", "Del", Key::Delete),
    ("insert", "Ins", Key::Insert),
    ("left", "←", Key::Left),
    ("right", "→", Key::Right),
    ("up", "↑", Key::Up),
    ("down", "↓", Key::Down),
    ("home", "Home", Key::Home),
    ("end", "End", Key::End),
    ("pageup", "PgUp", Key::PageUp),
    ("pagedown", "PgDn", Key::PageDown),
    ("tab", "Tab", Key::Tab),
    ("menu", "Menu", Key::ContextMenu),
];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

impl Chord {
    pub fn of(event: &KeyEvent) -> Option<Self> {
        let mut shift = event.mods.shift;
        let key = match &event.key {
            Key::Text(text) if text == " " => "space".to_owned(),
            Key::Text(text) if text == "+" => "plus".to_owned(),
            Key::Text(text) => {
                let lower = text.to_lowercase();
                shift = lower != *text;
                lower
            }
            Key::Command(letter) => letter.to_lowercase().to_string(),
            Key::Function(number) => format!("f{number}"),
            key => {
                let (name, ..) = NAMED.iter().find(|(.., named)| named == key)?;
                (*name).to_owned()
            }
        };
        Some(Self {
            ctrl: event.mods.cmd,
            alt: event.mods.alt,
            shift,
            key,
        })
    }

    pub fn parse(text: &str) -> Self {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = parts.pop().unwrap_or_default().to_owned();
        Self {
            ctrl: parts.contains(&"ctrl"),
            alt: parts.contains(&"alt"),
            shift: parts.contains(&"shift"),
            key,
        }
    }

    pub fn label(&self) -> String {
        let named = NAMED.iter().find(|(name, ..)| *name == self.key);
        let key = match (named, self.key.as_str()) {
            (Some((_, label, _)), _) => (*label).to_owned(),
            (None, "plus") => "+".to_owned(),
            (None, "space") => "Space".to_owned(),
            (None, key) => key.to_uppercase(),
        };
        self.with_modifiers(["Ctrl ", "Alt ", "Shift "], &key)
    }

    fn with_modifiers(&self, names: [&str; 3], key: &str) -> String {
        let held = [self.ctrl, self.alt, self.shift];
        let names = names.into_iter().zip(held);
        let mut text: String = names
            .filter(|(_, held)| *held)
            .map(|(name, _)| name)
            .collect();
        text.push_str(key);
        text
    }

    fn types_text(&self) -> bool {
        let is_function = self.key.len() > 1 && self.key.starts_with('f');
        !self.ctrl && !self.alt && !is_function
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.with_modifiers(["ctrl+", "alt+", "shift+"], &self.key))
    }
}

pub fn matches_shortcut(settings: &KeySettings, command: &Command, query: &str) -> bool {
    let labels: Vec<String> = chords(settings, command).iter().map(Chord::label).collect();
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return query.is_empty() || labels.iter().any(|label| label == query);
    }
    let text = format!("{} {}", command.description(), labels.join(" "));
    matches(&text, &tokens)
}

pub fn chords(settings: &KeySettings, command: &Command) -> Vec<Chord> {
    let changed = settings
        .changes
        .get(&settings.profile)
        .and_then(|changes| changes.get(command.title));
    if let Some(changed) = changed {
        return changed.iter().map(|chord| Chord::parse(chord)).collect();
    }
    let defaults = match settings.profile {
        KeyProfile::Standard => command.standard,
        KeyProfile::Vim => command.vim,
    };
    defaults.iter().map(|chord| Chord::parse(chord)).collect()
}

#[derive(Default)]
pub struct Keymap {
    commands: HashMap<Chord, &'static Command>,
    labels: HashMap<&'static str, String>,
}

impl Keymap {
    pub fn new(settings: &KeySettings) -> Self {
        let mut keymap = Self::default();
        for command in COMMANDS {
            for chord in chords(settings, command) {
                let label = chord.label();
                keymap.labels.entry(command.title).or_insert(label);
                keymap.commands.entry(chord).or_insert(command);
            }
        }
        keymap
    }

    pub fn command(&self, chord: &Chord) -> Option<&'static Command> {
        self.commands.get(chord).copied()
    }

    pub fn label(&self, command: &Command) -> Option<String> {
        self.labels.get(command.title).cloned()
    }

    pub fn entries(&self, event: &KeyEvent) -> Option<&'static [&'static str]> {
        match self.command(&Chord::of(event)?)?.run {
            Run::Item(entries) => Some(entries),
            _ => None,
        }
    }
}

pub fn capture(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.recording.is_some() {
        return record(s, event);
    }
    let Some(chord) = Chord::of(event) else {
        return false;
    };
    let searches_shortcuts = matches!(s.dialog, Some(Dialog::Shortcuts(_))) && chord.key == "/";
    if searches_shortcuts && !tx.text_focused() {
        tx.focus(SHORTCUT_SEARCH, false);
        return true;
    }
    let command = s.keymap.command(&chord);
    let Some(command) = command.filter(|command| s.allows(command)) else {
        return false;
    };
    let is_app = command.run.app().is_some();
    if tx.text_focused() && (chord.types_text() || !is_app) {
        return false;
    }
    match &command.run {
        Run::Item(_) => false,
        Run::Focus(key, times) => move_focus(s, &chord, key, *times, tx),
        Run::App(run) | Run::Held(run) => {
            let closes_search = s.palette.is_some() && command.title == SEARCH;
            if !closes_search && !s.takes_keys() {
                return false;
            }
            if !tx.key_repeat() || matches!(command.run, Run::Held(_)) {
                run(s, tx);
            }
            true
        }
    }
}

fn move_focus(s: &mut State, chord: &Chord, key: &Key, times: usize, tx: &mut Tx) -> bool {
    let event = KeyEvent::from(key.clone());
    let is_arrow = matches!(key, Key::Up | Key::Down | Key::Left | Key::Right);
    if is_arrow && tx.focused().is_none() && s.takes_keys() && !s.now_playing_open {
        tx.focus_next_in(content_key(s.route), true);
        return true;
    }
    let in_list = is_list(s.route) && tx.focus_within(&content_key(s.route));
    if *key == Key::Right && in_list && s.panel.is_none() {
        return true;
    }
    if Chord::of(&event).as_ref() == Some(chord) && times == 1 {
        return false;
    }
    for _ in 0..times {
        tx.send_key(event.clone());
    }
    true
}

fn record(s: &mut State, event: &KeyEvent) -> bool {
    if matches!(event.key, Key::Modifier { .. }) {
        return true;
    }
    let recording = s.recording.take();
    if let Some((command, chord)) = recording.zip(Chord::of(event)) {
        s.change_keys(|settings| {
            for other in COMMANDS {
                let mut chords = chords(settings, other);
                if other.title == command.title {
                    if !chords.contains(&chord) {
                        chords.push(chord.clone());
                    }
                } else if chords.contains(&chord) {
                    chords.retain(|known| *known != chord);
                } else {
                    continue;
                }
                set_chords(settings, other, &chords);
            }
        });
    }
    true
}

pub fn set_chords(settings: &mut KeySettings, command: &Command, chords: &[Chord]) {
    let chords = chords.iter().map(ToString::to_string).collect();
    settings
        .changes
        .entry(settings.profile)
        .or_default()
        .insert(command.title.to_owned(), chords);
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    fn typed(text: &str, mods: Mods) -> String {
        let event = KeyEvent {
            key: Key::Text(text.to_owned()),
            mods,
        };
        Chord::of(&event).unwrap().to_string()
    }

    #[test]
    fn typed_keys_become_chords() {
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        assert_eq!(typed("j", Mods::default()), "j");
        assert_eq!(typed("G", shift), "shift+g");
        assert_eq!(typed("?", shift), "?");
        assert_eq!(typed("+", Mods::default()), "plus");
        assert_eq!(typed(" ", Mods::default()), "space");
    }

    #[test]
    fn default_keys_are_canonical_and_used_once() {
        for profile in [KeyProfile::Standard, KeyProfile::Vim] {
            let settings = KeySettings {
                profile,
                ..KeySettings::default()
            };
            let mut seen = HashMap::new();
            for command in COMMANDS {
                for chord in chords(&settings, command) {
                    assert_eq!(Chord::parse(&chord.to_string()), chord);
                    let other = seen.insert(chord.clone(), command.title);
                    assert_eq!(other, None, "{chord} is used twice in {profile:?}");
                }
            }
        }
    }

    #[test]
    fn shortcuts_are_found_by_name_keyword_and_key() {
        let settings = KeySettings::default();
        let find = |query: &str| -> Vec<&str> {
            let found = COMMANDS
                .iter()
                .filter(|command| matches_shortcut(&settings, command, query));
            found.map(|command| command.title).collect()
        };
        assert_eq!(find("").len(), COMMANDS.len());
        assert_eq!(find("next tr"), ["Next track"]);
        assert_eq!(find("random mix"), ["Toggle shuffle"]);
        assert_eq!(find("CTRL q"), ["Close window"]);
        assert_eq!(find("<"), ["Previous track"]);
        assert_eq!(find("nothing like this"), Vec::<&str>::new());
    }

    #[test]
    fn changes_belong_to_one_profile() {
        let mut settings = KeySettings::default();
        set_chords(&mut settings, &COMMANDS[0], &[Chord::parse("ctrl+shift+w")]);
        let up = |settings: &KeySettings| Keymap::new(settings).label(&COMMANDS[0]);
        assert_eq!(up(&settings).as_deref(), Some("Ctrl Shift W"));
        settings.profile = KeyProfile::Vim;
        assert_eq!(up(&settings).as_deref(), Some("K"));
    }
}
