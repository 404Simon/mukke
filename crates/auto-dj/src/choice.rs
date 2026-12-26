use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::harmony::Harmony;
use crate::profile::{BAR, Profile};
use crate::recipe::{Entrance, Exit, Look};
use crate::transition::{Length, Request};

const LARGEST_SPEED_CHANGE: f64 = 0.06;
const LEAST_PLAYED: f64 = 0.6;
const LARGEST_SKIP: f64 = 0.2;
const LEAD: f64 = 0.4;
const LONGEST_LINE: f64 = 5.0;
const LINE_EDGE: f64 = 0.35;
const TIRED_STYLE: [f32; 8] = [4.0, 2.2, 1.5, 1.0, 0.7, 0.5, 0.35, 0.2];
const TIRED_DETAIL: [f32; 4] = [0.9, 0.5, 0.3, 0.15];
const DRAMA_REST: usize = 4;
const MEMORY: usize = 16;
const TASTE: f32 = 0.5;
const NATURAL_OVERLAP: f64 = 18.0;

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    TempoFits,
    KeysFit,
    SingingDone,
    LandsOnDrop,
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
    const ALL: [Self; 10] = [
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
    ];

    pub(crate) fn overlaps(self) -> bool {
        matches!(self, Self::Blend | Self::Sweep | Self::Swap | Self::Loop)
    }

    fn needs_matching_tempo(self) -> bool {
        self.overlaps() || self == Self::Tease
    }

    fn is_dramatic(self) -> bool {
        matches!(self, Self::Roll | Self::Brake)
    }

    fn lengths(self, length: Length) -> &'static [usize] {
        let [short, normal, long]: [&[usize]; 3] = match self {
            Self::Blend => [&[16], &[32, 64], &[64, 96]],
            Self::Sweep | Self::Tease | Self::Loop => [&[8, 16], &[16, 32, 64], &[32, 64]],
            Self::Swap => [&[8], &[16, 32], &[32]],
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
            Self::Blend | Self::Loop => &[Entrance::Airy, Entrance::Muffled, Entrance::Thin],
            Self::Swap => &[Entrance::Thin, Entrance::Airy],
            Self::Sweep | Self::Tease | Self::Wash => &[Entrance::Muffled],
            Self::Echo | Self::Roll | Self::Brake | Self::Cut => &[Entrance::Full],
        }
    }

    fn exits(self) -> &'static [Exit] {
        match self {
            Self::Blend | Self::Swap | Self::Loop => {
                &[Exit::Echo, Exit::Thin, Exit::Sink, Exit::Fade]
            }
            Self::Sweep => &[Exit::Thin, Exit::Sink],
            Self::Tease => &[Exit::Echo, Exit::Thin, Exit::Sink],
            Self::Echo => &[Exit::Echo, Exit::Thin],
            Self::Roll => &[Exit::Thin, Exit::Echo],
            Self::Brake | Self::Wash => &[Exit::Sink],
            Self::Cut => &[Exit::Echo, Exit::Fade],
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
            .filter(|style| self.is_possible(*style))
            .collect()
    }

    pub(crate) fn best(&self) -> Option<Choice> {
        let wanted = self.request.style.filter(|style| self.is_possible(*style));
        let styles = wanted.map_or_else(|| self.available(), |style| vec![style]);
        styles
            .into_iter()
            .flat_map(|style| self.choices(style))
            .map(|choice| (choice, self.score(&choice)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(choice, _)| choice)
    }

    pub(crate) fn reasons(&self, choice: &Choice) -> Vec<Reason> {
        let Request { from, to, .. } = self.request;
        let style = choice.look.style;
        let (before, after) = (
            from.energy_at(choice.out.saturating_sub(1)),
            to.energy_at(choice.lands),
        );
        let sung = &self.request.from_sung;
        let facts = [
            (Reason::TempoFits, style.needs_matching_tempo()),
            (
                Reason::KeysFit,
                style.needs_matching_tempo()
                    && matches!(self.harmony, Harmony::Same | Harmony::Close),
            ),
            (
                Reason::SingingDone,
                sung.last()
                    .is_some_and(|line| *line < time(from, choice.out)),
            ),
            (
                Reason::LandsOnDrop,
                choice.lands == to.intro_end && to.intro_end >= 4 * BAR,
            ),
            (
                Reason::EndsAbruptly,
                !self.request.now && style == Style::Loop && ends_abruptly(from),
            ),
            (Reason::NewSection, from.sections.contains(&choice.out)),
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

    fn choices(&self, style: Style) -> impl Iterator<Item = Choice> {
        let mut found = Vec::new();
        for &beats in style.lengths(self.request.length) {
            for out in self.outs(style, beats) {
                for (entry, lands) in self.entries(style, beats) {
                    for &entrance in style.entrances() {
                        for &exit in style.exits() {
                            found.push(Choice {
                                look: Look {
                                    style,
                                    entrance,
                                    exit,
                                },
                                beats,
                                out,
                                entry,
                                lands,
                            });
                        }
                    }
                }
            }
        }
        found.into_iter()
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
        let earliest = (from.beats.len() as f64 * LEAST_PLAYED) as usize;
        let mut outs: Vec<usize> = from
            .sections
            .iter()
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

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn entries(&self, style: Style, beats: usize) -> Vec<(usize, usize)> {
        let to = &self.request.to;
        let run_up = match self.fit {
            Some(fit) if style.overlaps() => fit.incoming(beats_before_handover(style, beats)),
            _ => 0,
        };
        let furthest = to
            .beats
            .partition_point(|start| *start <= to.duration * LARGEST_SKIP);
        let mut entries: Vec<(usize, usize)> = to
            .sections
            .iter()
            .copied()
            .chain([to.intro_end, to.first_bar + run_up])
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

    fn score(&self, choice: &Choice) -> f32 {
        self.liking(choice)
            + self.leaving(choice)
            + self.arriving(choice)
            + self.singing(choice)
            + self.freshness(choice.look)
            + self.taste(choice.look)
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn liking(&self, choice: &Choice) -> f32 {
        let Request { from, to, .. } = self.request;
        let harmony = self.harmony.score();
        let before = from.energy_at(choice.out.saturating_sub(1));
        let after = to.energy_at(choice.lands);
        let lift = after - before;
        let closeness = self.fit.map_or(0.0, |fit| fit.closeness());
        let style = match choice.look.style {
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
        };
        if !choice.look.style.needs_matching_tempo() {
            return style;
        }
        let seconds = choice.beats as f64 * from.interval();
        let natural = (NATURAL_OVERLAP * f64::from(0.6 + 0.4 * harmony) / seconds).ln();
        style + closeness - 0.5 - natural.abs() as f32 * 0.5
    }

    #[allow(clippy::cast_precision_loss)]
    fn leaving(&self, choice: &Choice) -> f32 {
        let from = &self.request.from;
        if self.request.now {
            return 0.0;
        }
        let lost = from.outro_start.saturating_sub(choice.out) as f32 / from.beats.len() as f32;
        let late = choice.out.saturating_sub(from.outro_start) as f32 / from.beats.len() as f32;
        let new_section = from.sections.contains(&choice.out) || choice.out == from.outro_start;
        let silence = 1.0 - from.energy_at(choice.out.saturating_sub(1));
        let discomfort = if choice.look.style == Style::Wash {
            0.8
        } else {
            1.5
        };
        (if new_section { 0.6 } else { 0.0 }) - lost * 6.0 - late * 4.0 - silence * discomfort
    }

    #[allow(clippy::cast_possible_truncation)]
    fn arriving(&self, choice: &Choice) -> f32 {
        let to = &self.request.to;
        let on_drop = choice.lands == to.intro_end;
        let new_section = to.sections.contains(&choice.lands);
        let skipped = time(to, choice.entry) as f32;
        let missed = self
            .request
            .to_sung
            .iter()
            .filter(|line| **line < time(to, choice.entry) - LINE_EDGE)
            .count();
        let quiet = 1.0
            - to.energy_at(choice.lands)
                .midpoint(to.energy_at(choice.lands + BAR));
        (if on_drop { 0.7 } else { 0.0 }) + (if new_section { 0.3 } else { 0.0 })
            - quiet * 1.5
            - skipped * 0.02
            - if missed > 0 { 2.0 } else { 0.0 }
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn singing(&self, choice: &Choice) -> f32 {
        let Request {
            from,
            to,
            from_sung,
            to_sung,
            ..
        } = self.request;
        let out = time(from, choice.out);
        let interrupted =
            lines(from_sung).any(|(start, end)| start + LINE_EDGE < out && out < end - LINE_EDGE);
        if !choice.look.style.overlaps() {
            return if interrupted { -2.5 } else { 0.0 };
        }
        let before =
            beats_before_handover(choice.look.style, choice.beats) as f64 * from.interval();
        let length = choice.beats as f64 * from.interval();
        let begins = out - before;
        let entry = time(to, choice.entry);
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
        style if style.overlaps() => beats / 2,
        _ => beats,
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
