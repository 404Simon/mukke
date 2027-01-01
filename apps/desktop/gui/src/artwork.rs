use std::cell::RefCell;
use std::collections::HashMap;

use mukke_api::Id;
use mukke_desktop_core::client::Answer;
use mukke_desktop_core::protocol::{Request, Response};
use rune::{Image, ImageCache, Pixels, Waker};

use crate::link::Link;
use crate::state::State;
use crate::tone::Tone;

const REMEMBERED: usize = 600;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Artwork(Id, u32),
    Picture(String),
}

enum Slot {
    Requested,
    Loaded(Image),
    Failed,
}

struct Entry {
    slot: Slot,
    used: u64,
}

pub struct Artwork {
    images: ImageCache,
    link: Link,
    entries: RefCell<HashMap<Key, Entry>>,
    decoding: RefCell<Vec<Image>>,
    tones: RefCell<HashMap<Id, Tone>>,
    clock: RefCell<u64>,
}

pub enum Cover {
    Ready(Pixels),
    Pending,
    Missing,
}

impl Artwork {
    pub fn new(waker: Waker, link: Link) -> Self {
        Self {
            images: ImageCache::new(waker),
            link,
            entries: RefCell::default(),
            decoding: RefCell::default(),
            tones: RefCell::default(),
            clock: RefCell::default(),
        }
    }

    pub fn cover(&self, id: Id, points: f32) -> Cover {
        let size = if points <= 96.0 {
            256
        } else if points <= 300.0 {
            512
        } else {
            1024
        };
        self.look_up(Key::Artwork(id, size), || Request::Artwork { id, size })
    }

    pub fn picture(&self, url: &str) -> Cover {
        self.look_up(Key::Picture(url.to_owned()), || {
            Request::Picture(url.to_owned())
        })
    }

    pub fn tone(&self, id: Id) -> Option<Tone> {
        if let Some(tone) = self.tones.borrow().get(&id) {
            return Some(*tone);
        }
        let Cover::Ready(pixels) = self.cover(id, 96.0) else {
            return None;
        };
        let (width, height, rgba) = pixels.to_rgba()?;
        let tone = Tone::of_pixels(width, height, &rgba);
        self.tones.borrow_mut().insert(id, tone);
        Some(tone)
    }

    fn look_up(&self, key: Key, request: impl FnOnce() -> Request) -> Cover {
        let mut clock = self.clock.borrow_mut();
        *clock += 1;
        let mut entries = self.entries.borrow_mut();
        if let Some(entry) = entries.get_mut(&key) {
            entry.used = *clock;
            return match &entry.slot {
                Slot::Loaded(image) if image.is_ready() => Cover::Ready(image.pixels().clone()),
                Slot::Loaded(image) if image.error().is_some() => Cover::Missing,
                Slot::Loaded(_) | Slot::Requested => Cover::Pending,
                Slot::Failed => Cover::Missing,
            };
        }
        if entries.len() >= REMEMBERED {
            let mut ages: Vec<u64> = entries.values().map(|entry| entry.used).collect();
            let (_, middle, _) = ages.select_nth_unstable(REMEMBERED / 2);
            let oldest = *middle;
            entries.retain(|_, entry| entry.used > oldest);
        }
        let entry = Entry {
            slot: Slot::Requested,
            used: *clock,
        };
        entries.insert(key.clone(), entry);
        self.link
            .send(request(), move |state: &mut State, answer, _| {
                if let Some(artwork) = &state.artwork {
                    artwork.finish(&key, &answer);
                }
            });
        Cover::Pending
    }

    fn finish(&self, key: &Key, answer: &Answer) {
        let slot = match answer {
            Ok(Response::File(path)) => {
                let side = match key {
                    Key::Artwork(_, size) => *size,
                    Key::Picture(_) => 256,
                };
                #[expect(clippy::cast_precision_loss)]
                let points = side as f32;
                let image = self.images.file_scaled(path, points, 1.0);
                self.decoding.borrow_mut().push(image.clone());
                Slot::Loaded(image)
            }
            _ => Slot::Failed,
        };
        if let Some(entry) = self.entries.borrow_mut().get_mut(key) {
            entry.slot = slot;
        }
    }

    pub fn has_arrivals(&self) -> bool {
        let mut decoding = self.decoding.borrow_mut();
        let waiting = decoding.len();
        decoding.retain(|image| !image.is_ready() && image.error().is_none());
        decoding.len() != waiting
    }

    pub fn forget_unfinished(&self) {
        self.entries
            .borrow_mut()
            .retain(|_, entry| matches!(entry.slot, Slot::Loaded(_)));
    }
}
