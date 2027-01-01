use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use mukke_api::Id;
use mukke_desktop_core::protocol::Beat;
use rtrb::Producer;
use tokio::sync::mpsc::UnboundedSender;

use super::clock::Clock;
use super::deck::{Block, CHANNELS, Deck, Pull};
use super::output::Speaker;
use super::{Command, Cue, Notice};

const CHUNK: usize = 480;
const BUFFERED: usize = 9600;
const TICK: Duration = Duration::from_millis(5);
const IDLE_TICK: Duration = Duration::from_millis(500);
const SUSPEND_AFTER: Duration = Duration::from_secs(5);
const REOPEN_AFTER: Duration = Duration::from_secs(2);
const BUFFERING_AFTER: Duration = Duration::from_millis(200);
const MIN_CROSSFADE_MS: f64 = 500.0;

struct Voice {
    cue: Cue,
    deck: Deck,
    block: Option<(Block, usize)>,
    head_ms: f64,
}

enum Fill {
    Full,
    Starved,
    Ended,
    Failed(String),
}

#[expect(clippy::cast_precision_loss)]
impl Voice {
    fn new(cue: Cue, position_ms: f64, rate: u32) -> Self {
        Self {
            deck: Deck::linear(Arc::clone(&cue.file), position_ms, rate),
            cue,
            block: None,
            head_ms: position_ms,
        }
    }

    fn replace(&mut self, deck: Deck) {
        self.deck = deck;
        self.block = None;
    }

    fn fill(
        &mut self,
        output: &mut [f32],
        rate: u32,
        mut on_block: impl FnMut(usize, Option<Beat>, f64),
    ) -> (usize, Fill) {
        let wanted = output.len() / CHANNELS;
        let mut filled = 0;
        while filled < wanted {
            if self.block.is_none() {
                match self.deck.pull() {
                    Pull::Block(block) => self.block = Some((block, 0)),
                    Pull::Pending => return (filled, Fill::Starved),
                    Pull::Ended => return (filled, Fill::Ended),
                    Pull::Failed(message) => return (filled, Fill::Failed(message)),
                }
            }
            let Some((block, offset)) = &mut self.block else {
                continue;
            };
            let position_ms = block.source_ms + *offset as f64 * 1000.0 / f64::from(rate);
            on_block(filled, block.beat.take(), position_ms);
            let frames = (block.samples.len() / CHANNELS - *offset).min(wanted - filled);
            let source = block.samples.iter().skip(*offset * CHANNELS);
            let targets = output.iter_mut().skip(filled * CHANNELS);
            for (target, sample) in targets.zip(source).take(frames * CHANNELS) {
                *target += sample * self.cue.gain;
            }
            filled += frames;
            *offset += frames;
            self.head_ms = position_ms + frames as f64 * 1000.0 / f64::from(rate);
            if *offset * CHANNELS == block.samples.len() {
                self.block = None;
            }
        }
        (filled, Fill::Full)
    }
}

struct Fade {
    voice: Voice,
    done: usize,
    length: usize,
}

pub struct Renderer {
    clock: Arc<Clock>,
    notices: UnboundedSender<Notice>,
    speaker: Option<(Speaker, Producer<f32>)>,
    retry_at: Option<Instant>,
    suspended: bool,
    idle_since: Option<Instant>,
    current: Option<Voice>,
    next: Option<Voice>,
    fade: Option<Fade>,
    crossfade_ms: f64,
    eternal: bool,
    written: u64,
    marks: VecDeque<(u64, Notice)>,
    starved_since: Option<Instant>,
    buffering: bool,
}

impl Renderer {
    pub fn new(clock: Arc<Clock>, notices: UnboundedSender<Notice>) -> Self {
        Self {
            clock,
            notices,
            speaker: None,
            retry_at: None,
            suspended: true,
            idle_since: None,
            current: None,
            next: None,
            fade: None,
            crossfade_ms: 0.0,
            eternal: false,
            written: 0,
            marks: VecDeque::new(),
            starved_since: None,
            buffering: false,
        }
    }

    pub fn run(mut self, commands: &Receiver<Command>) {
        loop {
            let tick = if self.clock.is_playing() || self.idle_since.is_some() {
                TICK
            } else {
                IDLE_TICK
            };
            match commands.recv_timeout(tick) {
                Ok(command) => {
                    self.obey(command);
                    while let Ok(command) = commands.try_recv() {
                        self.obey(command);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.manage_speaker();
            self.render();
            self.report();
        }
    }

    fn obey(&mut self, command: Command) {
        let rate = self.clock.rate();
        match command {
            Command::Load { cue, position_ms } => {
                self.flush();
                self.eternal = false;
                self.next = None;
                self.start(Voice::new(cue, position_ms, rate));
            }
            Command::Next(cue) => self.prepare(cue),
            Command::Seek(position_ms) => {
                let Some(voice) = self.current.take() else {
                    return;
                };
                self.flush();
                self.eternal = false;
                self.start(Voice::new(voice.cue, position_ms, rate));
            }
            Command::Gain { key, gain } => {
                for voice in self.current.iter_mut().chain(&mut self.next) {
                    if voice.cue.key == key {
                        voice.cue.gain = gain;
                    }
                }
            }
            Command::Crossfade(length_ms) => self.crossfade_ms = length_ms,
            Command::Eternal { key, song } => {
                let Some(voice) = self.current.as_mut().filter(|voice| voice.cue.key == key) else {
                    return;
                };
                self.eternal = song.is_some();
                let deck = match song {
                    Some(song) => Deck::eternal(song, voice.head_ms, rate, seed()),
                    None => Deck::linear(Arc::clone(&voice.cue.file), voice.head_ms, rate),
                };
                voice.replace(deck);
            }
            Command::Stop => {
                self.flush();
                self.current = None;
                self.next = None;
                self.eternal = false;
            }
            Command::Wake => {}
        }
    }

    fn start(&mut self, voice: Voice) {
        self.clock.mark(self.written, voice.cue.key, voice.head_ms);
        self.current = Some(voice);
    }

    fn prepare(&mut self, cue: Option<Cue>) {
        let Some(cue) = cue else {
            self.next = None;
            return;
        };
        match &mut self.next {
            Some(voice) if voice.cue.key == cue.key && Arc::ptr_eq(&voice.cue.file, &cue.file) => {
                voice.cue = cue;
            }
            _ => self.next = Some(Voice::new(cue, 0.0, self.clock.rate())),
        }
    }

    fn flush(&mut self) {
        self.clock.flush(self.written);
        self.marks.clear();
        self.fade = None;
    }

    fn manage_speaker(&mut self) {
        let playing = self.clock.is_playing() && self.current.is_some();
        if self
            .speaker
            .as_ref()
            .is_some_and(|(speaker, _)| speaker.is_lost())
        {
            self.drop_speaker();
        }
        if playing {
            self.idle_since = None;
            if self.speaker.is_none() && self.retry_at.is_none_or(|at| at <= Instant::now()) {
                self.open_speaker();
            }
            if self.suspended
                && let Some((speaker, _)) = &self.speaker
            {
                self.suspended = false;
                if speaker.resume().is_err() {
                    self.drop_speaker();
                }
            }
            return;
        }
        if self.suspended {
            self.idle_since = None;
            return;
        }
        let idle_since = *self.idle_since.get_or_insert_with(Instant::now);
        if idle_since.elapsed() >= SUSPEND_AFTER
            && let Some((speaker, _)) = &self.speaker
        {
            self.suspended = speaker.suspend().is_ok();
        }
    }

    fn open_speaker(&mut self) {
        match Speaker::open(&self.clock, BUFFERED) {
            Ok(speaker) => {
                self.speaker = Some(speaker);
                self.retry_at = None;
                self.suspended = true;
            }
            Err(error) => {
                if self.retry_at.is_none() {
                    self.notices.send(Notice::NoOutput(error.to_string())).ok();
                }
                self.retry_at = Some(Instant::now() + REOPEN_AFTER);
            }
        }
    }

    fn drop_speaker(&mut self) {
        self.speaker = None;
        self.suspended = true;
        self.clock
            .consume(self.written.saturating_sub(self.clock.consumed()));
    }

    fn render(&mut self) {
        while let Some((_, producer)) = &self.speaker {
            if self.current.is_none() || producer.slots() < CHUNK * CHANNELS {
                return;
            }
            let mut mix = [0.0; CHUNK * CHANNELS];
            let frames = self.mix(&mut mix);
            if frames == 0 {
                return;
            }
            if let Some((_, producer)) = &mut self.speaker
                && let Ok(chunk) = producer.write_chunk_uninit(frames * CHANNELS)
            {
                chunk.fill_from_iter(mix.iter().copied().take(frames * CHANNELS));
            }
            self.written += frames as u64;
        }
    }

    fn mix(&mut self, output: &mut [f32]) -> usize {
        self.maybe_start_crossfade();
        let rate = self.clock.rate();
        let wanted = output.len() / CHANNELS;
        let mut filled = 0;
        while filled < wanted {
            let free = output.get_mut(filled * CHANNELS..);
            let (Some(voice), Some(free)) = (&mut self.current, free) else {
                break;
            };
            let key = voice.cue.key;
            let base = self.written + filled as u64;
            let (clock, marks) = (&self.clock, &mut self.marks);
            let (frames, state) = voice.fill(free, rate, |offset, beat, position_ms| {
                let frame = base + offset as u64;
                clock.mark(frame, key, position_ms);
                if let Some(beat) = beat {
                    marks.push_back((frame, Notice::Beat { key, beat }));
                }
            });
            filled += frames;
            match state {
                Fill::Full | Fill::Starved => break,
                Fill::Ended => self.advance(base + frames as u64),
                Fill::Failed(message) => {
                    self.current = None;
                    let notice = Notice::Failed { key, message };
                    self.marks.push_back((base + frames as u64, notice));
                }
            }
        }
        if let Some(mixed) = output.get_mut(..filled * CHANNELS) {
            self.mix_fade(mixed);
        }
        filled
    }

    fn advance(&mut self, frame: u64) {
        self.current = self.next.take();
        let notice = match &self.current {
            Some(voice) => Notice::Started(voice.cue.key),
            None => Notice::Ended,
        };
        self.marks.push_back((frame, notice));
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn maybe_start_crossfade(&mut self) {
        if self.eternal || self.crossfade_ms < MIN_CROSSFADE_MS || self.fade.is_some() {
            return;
        }
        let (Some(current), Some(next)) = (&self.current, &self.next) else {
            return;
        };
        let length = self
            .crossfade_ms
            .min(current.cue.duration_ms / 2.0)
            .min(next.cue.duration_ms / 2.0);
        let remaining = current.cue.duration_ms - current.head_ms;
        if length < MIN_CROSSFADE_MS || !(MIN_CROSSFADE_MS..=length).contains(&remaining) {
            return;
        }
        let Some(voice) = self.current.take() else {
            return;
        };
        self.advance(self.written);
        self.fade = Some(Fade {
            voice,
            done: 0,
            length: (remaining * f64::from(self.clock.rate()) / 1000.0) as usize,
        });
    }

    #[expect(clippy::cast_precision_loss)]
    fn mix_fade(&mut self, output: &mut [f32]) {
        let Some(fade) = &mut self.fade else {
            return;
        };
        let mut outgoing = vec![0.0; output.len()];
        fade.voice
            .fill(&mut outgoing, self.clock.rate(), |_, _, _| {});
        let frames = output
            .as_chunks_mut::<CHANNELS>()
            .0
            .iter_mut()
            .zip(outgoing.as_chunks::<CHANNELS>().0);
        for (target, source) in frames {
            let progress = (fade.done as f32 / fade.length as f32).min(1.0);
            let (rising, falling) = (progress * std::f32::consts::FRAC_PI_2).sin_cos();
            for (sample, old) in target.iter_mut().zip(source) {
                *sample = *sample * rising + old * falling;
            }
            fade.done += 1;
        }
        if fade.done >= fade.length {
            self.fade = None;
        }
    }

    fn report(&mut self) {
        let consumed = self.clock.consumed();
        let heard = self.clock.heard();
        while self.marks.front().is_some_and(|(frame, notice)| {
            let is_beat = matches!(notice, Notice::Beat { .. });
            *frame <= if is_beat { heard } else { consumed }
        }) {
            if let Some((_, notice)) = self.marks.pop_front() {
                self.notices.send(notice).ok();
            }
        }
        let starved = self.clock.is_playing() && self.current.is_some() && consumed >= self.written;
        self.starved_since = starved.then(|| self.starved_since.unwrap_or_else(Instant::now));
        let buffering = self
            .starved_since
            .is_some_and(|since| since.elapsed() >= BUFFERING_AFTER);
        if buffering != self.buffering {
            self.buffering = buffering;
            self.notices.send(Notice::Buffering(buffering)).ok();
        }
    }
}

fn seed() -> u64 {
    let (_, low) = Id::new().0.as_u64_pair();
    low
}

#[cfg(test)]
mod tests;
