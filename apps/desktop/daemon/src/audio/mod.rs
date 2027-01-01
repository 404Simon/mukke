mod clock;
mod deck;
pub mod file;
mod mp4;
mod output;
mod renderer;

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use eternal_walk::Song;
use mukke_api::Id;
use mukke_desktop_core::protocol::Beat;
use tokio::sync::mpsc::UnboundedSender;

use clock::Clock;
use file::MediaFile;
use output::DEFAULT_RATE;
use renderer::Renderer;

#[derive(Clone)]
pub struct Cue {
    pub key: Id,
    pub file: Arc<MediaFile>,
    pub gain: f32,
    pub duration_ms: f64,
}

pub enum Command {
    Load { cue: Cue, position_ms: f64 },
    Next(Option<Cue>),
    Seek(f64),
    Gain { key: Id, gain: f32 },
    Crossfade(f64),
    Eternal { key: Id, song: Option<Arc<Song>> },
    Stop,
    Wake,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Started(Id),
    Ended,
    Failed { key: Id, message: String },
    Buffering(bool),
    Beat { key: Id, beat: Beat },
    NoOutput(String),
}

pub struct Audio {
    commands: Sender<Command>,
    clock: Arc<Clock>,
}

impl Audio {
    pub fn start(notices: UnboundedSender<Notice>) -> Self {
        let (commands, receiver) = channel();
        let clock = Arc::new(Clock::new(DEFAULT_RATE));
        let renderer = Renderer::new(Arc::clone(&clock), notices);
        thread::spawn(move || renderer.run(&receiver));
        Self { commands, clock }
    }

    pub fn send(&self, command: Command) {
        self.commands
            .send(command)
            .expect("the renderer runs as long as the daemon");
    }

    pub fn set_playing(&self, playing: bool) {
        self.clock.set_playing(playing);
        self.send(Command::Wake);
    }

    #[expect(clippy::cast_possible_truncation)]
    pub fn set_volume(&self, volume: f64) {
        self.clock.set_volume(volume as f32);
    }

    pub fn position(&self) -> Option<(Id, f64)> {
        self.clock.position()
    }
}
