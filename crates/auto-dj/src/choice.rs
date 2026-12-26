use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::harmony::Harmony;
use crate::profile::{BAR, Profile};
use crate::recipe::{Entrance, Exit, Look};
use crate::transition::{Length, Play, Request};

const LARGEST_SPEED_CHANGE: f64 = 0.06;
const MOST_OF_A_SONG: f64 = 0.6;
const LARGEST_SKIP: f64 = 0.2;
const LARGEST_SKIP_TO_HIGHLIGHT: f64 = 0.5;
const LEAST_HEARD: f64 = 60.0;
const WELL_HEARD: f64 = 75.0;
const HEARD_ENOUGH: f64 = 150.0;
const LONGEST_DROP_WAIT: usize = 8 * BAR;
const LEAD: f64 = 0.4;
const LONGEST_LINE: f64 = 5.0;
const LINE_EDGE: f64 = 0.35;
const TIRED_STYLE: [f32; 8] = [4.0, 2.2, 1.5, 1.0, 0.7, 0.5, 0.35, 0.2];
const TIRED_DETAIL: [f32; 4] = [0.9, 0.5, 0.3, 0.15];
const DRAMA_REST: usize = 4;
const MEMORY: usize = 16;
const TASTE: f32 = 0.5;
const NATURAL_OVERLAP: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    Blend,
    Sweep,
    Swap,
    Tease,
    Loop,
    Echo,
    Roll,
    Brake,
    Wash,
    Cut,
    Double,
    Chop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    TempoFits,
    KeysFit,
    SingingDone,
    DropSwap,
    LandsOnDrop,
    DropOver,
    NewSection,
    EnergyRises,
    EnergyFalls,
    EndsAbruptly,
    QuietMoment,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Fit {
    pub rate: f64,
    pub beats_per_beat: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Choice {
    pub look: Look,
    pub place: Place,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub style: Style,
    pub beats: usize,
    pub out: usize,
    pub entry: usize,
    pub lands: usize,
}

pub(crate) struct Judge<'a> {
    request: &'a Request,
    pub fit: Option<Fit>,
    pub harmony: Harmony,
}

impl Style {
    pub(crate) const ALL: [Self; 12] = [
        Self::Blend,
        Self::Sweep,
        Self::Swap,
        Self::Tease,
        Self::Loop,
        Self::Echo,
        Self::Roll,
        Self::Brake,
        Self::Wash,
        Self::Cut,
        Self::Double,
        Self::Chop,
    ];

    pub(crate) fn overlaps(self) -> bool {
        matches!(
            self,
            Self::Blend | Self::Sweep | Self::Swap | Self::Loop | Self::Double | Self::Chop
        )
    }

    fn needs_matching_tempo(self) -> bool {
        self.overlaps() || self == Self::Tease
    }

    fn is_dramatic(self) -> bool {
        matches!(self, Self::Roll | Self::Brake | Self::Chop)
    }

    fn lengths(self, length: Length) -> &'static [usize] {
        let [short, normal, long]: [&[usize]; 3] = match self {
            Self::Blend | Self::Sweep => [&[24], &[48, 96], &[96, 144]],
            Self::Swap => [&[12], &[24, 48], &[48, 96]],
            Self::Double => [&[32], &[64, 128], &[128]],
            Self::Chop => [&[16], &[32], &[32]],
            Self::Tease | Self::Loop => [&[8, 16], &[16, 32, 64], &[32, 64]],
            Self::Roll => [&[8], &[16], &[32]],
            Self::Echo => [&[4], &[4, 8], &[16]],
            Self::Brake => [&[4], &[4], &[8]],
            Self::Wash => [&[8], &[16], &[24]],
            Self::Cut => [&[4], &[4], &[4]],
        };
        match length {
            Length::Short => short,
            Length::Normal => normal,
            Length::Long => long,
        }
    }

    fn entrances(self) -> &'static [Entrance] {
        match self {
            Self::Blend | Self::Loop | Self::Double => {
                &[Entrance::Airy, Entrance::Muffled, Entrance::Thin]
            }
            Self::Swap => &[Entrance::Thin, Entrance::Airy],
            Self::Sweep | Self::Tease | Self::Wash => &[Entrance::Muffled],
            Self::Echo | Self::Roll | Self::Brake | Self::Cut | Self::Chop => &[Entrance::Full],
        }
    }

    fn looks(self) -> impl Iterator<Item = Look> {
        self.entrances().iter().flat_map(move |&entrance| {
            self.exits().iter().map(move |&exit| Look {
                style: self,
                entrance,
                exit,
            })
        })
    }

    fn exits(self) -> &'static [Exit] {
        match self {
            Self::Blend | Self::Swap | Self::Loop | Self::Double => {
                &[Exit::Echo, Exit::Thin, Exit::Sink, Exit::Fade]
            }
            Self::Sweep => &[Exit::Thin, Exit::Sink],
            Self::Tease => &[Exit::Echo, Exit::Thin, Exit::Sink],
            Self::Echo => &[Exit::Echo, Exit::Thin],
            Self::Roll => &[Exit::Thin, Exit::Echo],
            Self::Brake | Self::Wash => &[Exit::Sink],
            Self::Cut => &[Exit::Echo, Exit::Fade],
            Self::Chop => &[Exit::Echo],
        }
    }
}

impl Fit {
    pub(crate) fn between(from: &Profile, to: &Profile) -> Option<Self> {
        if !from.steady || !to.steady {
            return None;
        }
        [1.0, 2.0, 0.5]
            .into_iter()
            .map(|beats_per_beat| Self {
                rate: from.tempo * beats_per_beat / to.tempo,
                beats_per_beat,
            })
            .find(|fit| (fit.rate - 1.0).abs() <= LARGEST_SPEED_CHANGE)
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub(crate) fn incoming(&self, beats: usize) -> usize {
        (beats as f64 * self.beats_per_beat).round() as usize
    }

    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn closeness(&self) -> f32 {
        1.0 - ((self.rate - 1.0).abs() / LARGEST_SPEED_CHANGE / 2.0) as f32
    }
}

impl<'a> Judge<'a> {
    pub(crate) fn new(request: &'a Request) -> Self {
        let fit = Fit::between(&request.from, &request.to);
        Self {
            request,
            fit,
            harmony: Harmony::between(
                request.from.key,
                request.to.key,
                fit.map_or(1.0, |fit| fit.rate),
            ),
        }
    }

    pub(crate) fn available(&self) -> Vec<Style> {
        Style::ALL
            .into_iter()
            .filter(|style| self.places(*style).next().is_some())
            .collect()
    }

    pub(crate) fn best(&self) -> Option<Choice> {
        self.request
            .style
            .and_then(|style| self.best_with(style))
            .or_else(|| {
                Style::ALL
                    .into_iter()
                    .filter_map(|style| self.best_with(style))
                    .max_by(|(_, a), (_, b)| a.total_cmp(b))
            })
            .map(|(choice, _)| choice)
    }

    fn best_with(&self, style: Style) -> Option<(Choice, f32)> {
        let (place, fits) = self
            .places(style)
            .map(|place| (place, self.fits(&place)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b))?;
        let (look, appeals) = style
            .looks()
            .map(|look| (look, self.freshness(look) + self.taste(look)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b))?;
        Some((Choice { look, place }, fits + appeals))
    }

    pub(crate) fn reasons(&self, place: &Place) -> Vec<Reason> {
        let Request { from, to, .. } = self.request;
        let style = place.style;
        let (before, after) = (
            from.energy_at(place.out.saturating_sub(1)),
            to.energy_at(place.lands),
        );
        let sung = &self.request.from_sung;
        let lands_on_drop = to.drops.contains(&place.lands);
        let builds_up = from.drops.contains(&place.out);
        let facts = [
            (Reason::DropSwap, lands_on_drop && builds_up),
            (Reason::DropOver, from.breaks.contains(&place.out)),
            (Reason::LandsOnDrop, lands_on_drop && !builds_up),
            (Reason::TempoFits, style.needs_matching_tempo()),
            (
                Reason::KeysFit,
                style.needs_matching_tempo()
                    && matches!(self.harmony, Harmony::Same | Harmony::Close),
            ),
            (
                Reason::SingingDone,
                sung.last()
                    .is_some_and(|line| *line < time(from, place.out)),
            ),
            (
                Reason::EndsAbruptly,
                !self.request.now && style == Style::Loop && ends_abruptly(from),
            ),
            (Reason::NewSection, from.sections.contains(&place.out)),
            (Reason::EnergyRises, after > before + 0.15),
            (Reason::EnergyFalls, after < before - 0.15),
            (Reason::QuietMoment, before < 0.7),
        ];
        facts
            .into_iter()
            .filter_map(|(reason, holds)| holds.then_some(reason))
            .collect()
    }

    fn is_possible(&self, style: Style) -> bool {
        let steady_enough = match style {
            Style::Wash | Style::Brake => true,
            Style::Echo | Style::Roll | Style::Cut => self.request.from.steady,
            _ => self.fit.is_some(),
        };
        steady_enough
            && self.request.from.beats.len() >= 16 * BAR
            && !self.request.to.beats.is_empty()
    }

    fn places(&self, style: Style) -> impl Iterator<Item = Place> {
        let lengths = if self.is_possible(style) {
            style.lengths(self.request.length)
        } else {
            &[]
        };
        lengths.iter().flat_map(move |&beats| {
            let entries = self.entries(style, beats);
            self.outs(style, beats).into_iter().flat_map(move |out| {
                entries
                    .clone()
                    .into_iter()
                    .map(move |(entry, lands)| Place {
                        style,
                        beats,
                        out,
                        entry,
                        lands,
                    })
            })
        })
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn outs(&self, style: Style, beats: usize) -> Vec<usize> {
        let from = &self.request.from;
        let before = beats_before_handover(style, beats);
        let after = if style.overlaps() && style != Style::Loop {
            beats - before
        } else {
            0
        };
        let ready = from.bar_after(self.request.position + LEAD) + before;
        let last = from.last_bar();
        let fits = |out: &usize| *out >= ready && out + after <= last;
        if self.request.now {
            return Some(ready).filter(fits).into_iter().collect();
        }
        if style == Style::Double {
            return from.drops.iter().copied().filter(fits).collect();
        }
        let earliest = match self.request.play {
            Play::Highlights => from.bar_after(self.request.since + LEAST_HEARD),
            Play::Most => (from.beats.len() as f64 * MOST_OF_A_SONG) as usize,
        };
        let mut outs: Vec<usize> = from
            .sections
            .iter()
            .chain(&from.drops)
            .chain(&from.breaks)
            .copied()
            .chain([
                from.outro_start,
                last.saturating_sub(after).max(from.first_bar),
            ])
            .map(|beat| from.bar_at(beat))
            .filter(|beat| *beat >= earliest)
            .filter(fits)
            .collect();
        if outs.is_empty() {
            outs.extend(Some(ready).filter(fits));
        }
        outs.sort_unstable();
        outs.dedup();
        outs
    }

    fn entries(&self, style: Style, beats: usize) -> Vec<(usize, usize)> {
        let to = &self.request.to;
        let run_up = self
            .fit
            .map_or(0, |fit| fit.incoming(beats_until_landing(style, beats)));
        let furthest = match self.request.play {
            Play::Highlights => {
                (to.duration * LARGEST_SKIP_TO_HIGHLIGHT).min(to.duration - WELL_HEARD)
            }
            Play::Most => to.duration * LARGEST_SKIP,
        };
        let furthest = to.beats.partition_point(|start| *start <= furthest);
        let others = [to.intro_end, to.first_bar + run_up];
        let mut entries: Vec<(usize, usize)> = to
            .drops
            .iter()
            .chain(
                to.sections
                    .iter()
                    .chain(&others)
                    .filter(|_| style != Style::Double),
            )
            .copied()
            .filter(|lands| *lands >= to.first_bar + run_up)
            .map(|lands| (lands - run_up, lands))
            .filter(|(entry, lands)| {
                *entry == to.first_bar || (*entry <= furthest && *lands + BAR < to.beats.len())
            })
            .collect();
        entries.sort_unstable();
        entries.dedup();
        entries
    }

    fn fits(&self, place: &Place) -> f32 {
        self.liking(place) + self.leaving(place) + self.arriving(place) + self.singing(place)
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn liking(&self, place: &Place) -> f32 {
        let Request { from, to, .. } = self.request;
        let harmony = self.harmony.score();
        let before = from.energy_at(place.out.saturating_sub(1));
        let after = to.energy_at(place.lands);
        let lift = after - before;
        let closeness = self.fit.map_or(0.0, |fit| fit.closeness());
        let run_up = to
            .energy_at(place.entry)
            .midpoint(to.energy_at(place.entry.midpoint(place.lands)));
        let style = match place.style {
            Style::Blend => 1.9 + 1.8 * harmony,
            Style::Sweep => 2.4 + 0.8 * harmony,
            Style::Swap => 2.2 + 0.9 * harmony + lift.max(0.0),
            Style::Tease => 2.3 + 0.7 * harmony + lift.clamp(0.0, 0.5) * 2.0,
            Style::Loop => 1.7 + harmony + if ends_abruptly(from) { 1.2 } else { 0.0 },
            Style::Echo => 2.7 - lift.abs() * 0.5,
            Style::Roll => 1.9 + lift.clamp(-0.5, 0.5) * 3.0 + after * 0.4,
            Style::Brake => 1.2 - lift.clamp(-0.5, 0.5) * 2.0,
            Style::Wash => 0.8 + (0.85 - before).max(0.0) * 3.5,
            Style::Cut => 1.2 + before.midpoint(after),
            Style::Double => 2.4 + 1.2 * harmony,
            Style::Chop => 1.3 + 0.8 * harmony + (run_up - 0.6) * 2.5,
        };
        if !place.style.needs_matching_tempo() {
            return style;
        }
        let seconds = place.beats as f64 * from.interval();
        let natural = (NATURAL_OVERLAP * f64::from(0.6 + 0.4 * harmony) / seconds).ln();
        style + closeness - 0.5 - natural.abs() as f32 * 0.5
    }

    fn leaving(&self, place: &Place) -> f32 {
        if self.request.now {
            return 0.0;
        }
        let from = &self.request.from;
        let on_drop = from.drops.contains(&place.out);
        let moment = if from.breaks.contains(&place.out) {
            1.2
        } else if on_drop || place.out == from.outro_start {
            0.7
        } else if from.sections.contains(&place.out) {
            0.5
        } else {
            0.0
        };
        let silence = 1.0 - from.energy_at(place.out.saturating_sub(1));
        let discomfort = match place.style {
            Style::Loop | Style::Roll => 3.0,
            _ if on_drop => 0.0,
            Style::Wash => 0.8,
            _ => 1.5,
        };
        moment + self.hearing(place.out) - silence * discomfort
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn hearing(&self, out: usize) -> f32 {
        let from = &self.request.from;
        if self.request.play == Play::Most {
            let share = |beats: usize| beats as f32 / from.beats.len() as f32;
            return -share(from.outro_start.saturating_sub(out)) * 6.0
                - share(out.saturating_sub(from.outro_start)) * 4.0;
        }
        let heard = time(from, out) - self.request.since;
        let begun = from.bar_after(self.request.since);
        let ahead = || from.drops.iter().filter(|drop| **drop + BAR >= begun);
        let missed =
            ahead().next().is_some() && !ahead().any(|drop| drop + LONGEST_DROP_WAIT <= out);
        let short = (WELL_HEARD - heard).max(0.0) / WELL_HEARD * 6.0;
        let long = (heard - HEARD_ENOUGH).max(0.0) / 30.0;
        -(short + long) as f32 - if missed { 2.5 } else { 0.0 }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn arriving(&self, place: &Place) -> f32 {
        let to = &self.request.to;
        let landing = if to.drops.contains(&place.lands) {
            1.8
        } else if place.lands == to.intro_end {
            0.7
        } else if to.sections.contains(&place.lands) {
            0.5
        } else {
            0.0
        };
        let quiet = 1.0
            - to.energy_at(place.lands)
                .midpoint(to.energy_at(place.lands + BAR));
        let entry = time(to, place.entry);
        let skipped = match self.request.play {
            Play::Highlights => (entry / to.duration) as f32,
            Play::Most => {
                let missed = self
                    .request
                    .to_sung
                    .iter()
                    .any(|line| *line < entry - LINE_EDGE);
                entry as f32 * 0.02 + if missed { 2.0 } else { 0.0 }
            }
        };
        landing - quiet * 2.0 - skipped
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn singing(&self, place: &Place) -> f32 {
        let Request {
            from,
            to,
            from_sung,
            to_sung,
            ..
        } = self.request;
        let out = time(from, place.out);
        let cuts = |sung: &[f64], at: f64| {
            lines(sung).any(|(start, end)| start + LINE_EDGE < at && at < end - LINE_EDGE)
        };
        let interrupted = cuts(from_sung, out);
        if !place.style.overlaps() {
            let begins_inside = cuts(to_sung, time(to, place.entry));
            return if interrupted { -2.5 } else { 0.0 } - if begins_inside { 0.8 } else { 0.0 };
        }
        let before = beats_before_handover(place.style, place.beats) as f64 * from.interval();
        let length = place.beats as f64 * from.interval();
        let begins = out - before;
        let entry = time(to, place.entry);
        let together: f64 = lines(from_sung)
            .map(|(start, end)| (start - begins, end - begins))
            .flat_map(|(start, end)| {
                lines(to_sung).map(move |(other_start, other_end)| {
                    let start = start.max(other_start - entry).max(0.0);
                    let end = end.min(other_end - entry).min(length);
                    (end - start).max(0.0)
                })
            })
            .sum();
        -(together as f32 * 0.8).min(5.0) - if interrupted { 0.8 } else { 0.0 }
    }

    fn freshness(&self, look: Look) -> f32 {
        let recent = || self.request.recent.iter().rev();
        let tired = |weights: &[f32], same: &dyn Fn(&Look) -> bool| {
            recent()
                .zip(weights)
                .filter(|(used, _)| same(used))
                .map(|(_, weight)| weight)
                .sum::<f32>()
        };
        let too_much_drama = look.style.is_dramatic()
            && recent()
                .take(DRAMA_REST)
                .any(|used| used.style.is_dramatic());
        -tired(&TIRED_STYLE, &|used| used.style == look.style)
            - tired(&TIRED_DETAIL, &|used| used.entrance == look.entrance)
            - tired(&TIRED_DETAIL, &|used| used.exit == look.exit)
            - if too_much_drama { 1.5 } else { 0.0 }
            - if recent().take(MEMORY).any(|used| *used == look) {
                1.2
            } else {
                0.0
            }
    }

    #[allow(clippy::cast_precision_loss)]
    fn taste(&self, look: Look) -> f32 {
        let mut hasher = DefaultHasher::new();
        self.request.from.duration.to_bits().hash(&mut hasher);
        self.request.to.duration.to_bits().hash(&mut hasher);
        look.hash(&mut hasher);
        (hasher.finish() % 1000) as f32 / 1000.0 * TASTE
    }
}

pub(crate) fn beats_before_handover(style: Style, beats: usize) -> usize {
    match style {
        Style::Loop => 0,
        Style::Double => beats / 2,
        Style::Blend | Style::Sweep | Style::Swap => beats * 2 / 3,
        _ => beats,
    }
}

fn beats_until_landing(style: Style, beats: usize) -> usize {
    match style {
        Style::Loop => beats / 2,
        style if style.overlaps() => beats_before_handover(style, beats),
        _ => 0,
    }
}

fn ends_abruptly(song: &Profile) -> bool {
    song.last_bar() < song.outro_start + 2 * BAR
}

fn time(song: &Profile, beat: usize) -> f64 {
    song.beats.get(beat).copied().unwrap_or(song.duration)
}

fn lines(starts: &[f64]) -> impl Iterator<Item = (f64, f64)> + '_ {
    starts.iter().enumerate().map(|(index, start)| {
        let next = starts.get(index + 1).copied().unwrap_or(f64::MAX);
        (*start, next.min(start + LONGEST_LINE))
    })
}
