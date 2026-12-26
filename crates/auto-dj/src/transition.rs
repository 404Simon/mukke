use serde::{Deserialize, Serialize};

use crate::choice::{Choice, Judge, Place, Reason, Style, beats_before_handover};
use crate::harmony::Harmony;
use crate::profile::{Jump, Profile};
use crate::recipe::{Entrance, Exit, LOOP_BEATS, Look, Move, Recipe, TEASE_BEATS, Timing};

const SHORTEST_HIGHLIGHTS: f64 = 70.0;
const SHORTEST_PLAY: f64 = 100.0;
const LEAD: f64 = 0.4;
const GLIDE_BEATS: f64 = 32.0;
const PLAIN_WASH: f64 = 8.0;
const WASH_HANDOVER: f64 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Length {
    Short,
    #[default]
    Normal,
    Long,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Play {
    #[default]
    Highlights,
    Most,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub from: Profile,
    pub to: Profile,
    pub position: f64,
    #[serde(default)]
    pub since: f64,
    #[serde(default)]
    pub from_sung: Vec<f64>,
    #[serde(default)]
    pub to_sung: Vec<f64>,
    #[serde(default)]
    pub now: bool,
    #[serde(default)]
    pub style: Option<Style>,
    #[serde(default)]
    pub length: Length,
    #[serde(default)]
    pub play: Play,
    #[serde(default)]
    pub recent: Vec<Look>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub look: Look,
    pub available: Vec<Style>,
    pub reasons: Vec<Reason>,
    pub harmony: Harmony,
    pub beat_matched: bool,
    pub start: f64,
    pub length: f64,
    pub handover: f64,
    pub tail: f64,
    pub beat: f64,
    pub entry: f64,
    pub enters_after: f64,
    pub rate: f64,
    pub glide: f64,
    pub from_jumps: Vec<Jump>,
    pub to_jumps: Vec<Jump>,
    pub brake_after: Option<f64>,
    pub stretch: Option<Jump>,
    pub moves: Vec<Move>,
}

pub fn plan(request: &Request) -> Transition {
    let judge = Judge::new(request);
    let made = judge.best().map_or_else(
        || plain_wash(request, &judge),
        |choice| build(request, &judge, &choice),
    );
    Transition {
        stretch: lengthened(request, made.start),
        ..made
    }
}

pub fn stretch(song: &Profile, position: f64, until: f64, wanted: f64) -> Option<Jump> {
    song.loops
        .iter()
        .filter(|jump| jump.at > position + LEAD && jump.at <= until)
        .min_by(|a, b| {
            let miss = |jump: &Jump| (jump.at - jump.to - wanted).abs();
            miss(a).total_cmp(&miss(b))
        })
        .copied()
}

fn lengthened(request: &Request, start: f64) -> Option<Jump> {
    let shortest = match request.play {
        Play::Highlights => SHORTEST_HIGHLIGHTS,
        Play::Most => SHORTEST_PLAY,
    };
    let missing = shortest - (start - request.since);
    if request.now || missing <= 0.0 {
        return None;
    }
    stretch(&request.from, request.position, start, missing)
}

#[allow(clippy::cast_precision_loss)]
fn build(request: &Request, judge: &Judge, choice: &Choice) -> Transition {
    let Request { from, to, .. } = request;
    let Choice { look, place } = *choice;
    let Place {
        beats, out, entry, ..
    } = place;
    let before = beats_before_handover(look.style, beats);
    let grid = from.grid(out - before, out + beats - before);
    let beat = grid.interval;
    let start = grid.time_of(out - before);
    let length = beats as f64 * beat;
    let handover = match look.style {
        Style::Loop => length / 2.0,
        Style::Wash => length * WASH_HANDOVER,
        _ => before as f64 * beat,
    };
    let fit = judge
        .fit
        .filter(|_| look.style.overlaps() || look.style == Style::Tease);
    let incoming = to.grid(entry, entry + fit.map_or(0, |fit| fit.incoming(beats)));
    let entry_time = incoming.time_of(entry);
    let recipe = Recipe::new(
        look,
        &Timing {
            length,
            handover,
            beat,
            start,
        },
    );
    let to_jumps = match fit {
        Some(fit) if look.style == Style::Tease => {
            let end = incoming.time_of(entry + fit.incoming(TEASE_BEATS));
            vec![
                Jump {
                    at: end,
                    to: entry_time
                };
                beats / TEASE_BEATS
            ]
        }
        _ => Vec::new(),
    };
    let from_jumps = if look.style == Style::Loop {
        vec![
            Jump {
                at: start,
                to: grid.time_of(out - LOOP_BEATS),
            };
            beats / LOOP_BEATS
        ]
    } else {
        recipe.rolls
    };
    let entry = if look.style == Style::Wash {
        (entry_time - (handover - recipe.enters_after)).max(0.0)
    } else {
        entry_time
    };
    Transition {
        look,
        available: judge.available(),
        reasons: judge.reasons(&place),
        harmony: judge.harmony,
        beat_matched: fit.is_some(),
        start,
        length,
        handover,
        tail: recipe.tail,
        beat,
        entry,
        enters_after: recipe.enters_after,
        rate: fit.map_or(1.0, |fit| incoming.interval * fit.beats_per_beat / beat),
        glide: GLIDE_BEATS * beat,
        from_jumps,
        to_jumps,
        brake_after: recipe.brake_after,
        stretch: None,
        moves: recipe.moves,
    }
}

fn plain_wash(request: &Request, judge: &Judge) -> Transition {
    let earliest = request.position + LEAD;
    let end = request.from.duration;
    let start = if request.now {
        earliest.min(end)
    } else {
        (end - PLAIN_WASH).max(earliest).min(end)
    };
    let length = PLAIN_WASH.min(end - start);
    let look = Look {
        style: Style::Wash,
        entrance: Entrance::Muffled,
        exit: Exit::Sink,
    };
    let beat = 0.5;
    let handover = length * WASH_HANDOVER;
    let recipe = Recipe::new(
        look,
        &Timing {
            length,
            handover,
            beat,
            start,
        },
    );
    Transition {
        look,
        available: judge.available(),
        reasons: Vec::new(),
        harmony: judge.harmony,
        beat_matched: false,
        start,
        length,
        handover,
        tail: recipe.tail,
        beat,
        entry: request.to.beats.first().copied().unwrap_or(0.0),
        enters_after: recipe.enters_after,
        rate: 1.0,
        glide: 0.0,
        from_jumps: Vec::new(),
        to_jumps: Vec::new(),
        brake_after: None,
        stretch: None,
        moves: recipe.moves,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harmony::Key;
    use crate::profile::BAR;
    use crate::profile::tests::profile;
    use crate::recipe::{Control, Deck};

    fn request(from: Profile, to: Profile) -> Request {
        Request {
            from,
            to,
            position: 0.0,
            since: 0.0,
            from_sung: Vec::new(),
            to_sung: Vec::new(),
            now: false,
            style: None,
            length: Length::Normal,
            play: Play::Highlights,
            recent: Vec::new(),
        }
    }

    fn dropping(tempo: f64, drops: &[usize]) -> Profile {
        let mut song = profile(tempo, 100);
        song.drops = drops.iter().map(|bar| bar * BAR).collect();
        for drop in drops {
            song.energy[drop - 8..*drop].fill(0.4);
        }
        song
    }

    fn styled(style: Style) -> Transition {
        plan(&Request {
            style: Some(style),
            ..request(dropping(124.0, &[24, 64]), dropping(126.0, &[32]))
        })
    }

    fn value(moves: &[Move], deck: Deck, control: Control, at: f64) -> f64 {
        let resting = if control == Control::Level { 1.0 } else { 0.0 };
        let Some(found) = moves
            .iter()
            .find(|made| made.deck == deck && made.control == control)
        else {
            return resting;
        };
        let next = found.points.iter().position(|(time, _)| *time > at);
        match next {
            Some(0) => found.points[0].1,
            None => found.points.last().map_or(resting, |point| point.1),
            Some(next) => {
                let ((t0, v0), (t1, v1)) = (found.points[next - 1], found.points[next]);
                v0 + (v1 - v0) * (at - t0) / (t1 - t0)
            }
        }
    }

    #[test]
    fn every_style_can_be_asked_for() {
        for style in Style::ALL {
            assert_eq!(styled(style).look.style, style);
        }
    }

    #[test]
    fn moves_run_forward_and_leave_the_new_song_untouched() {
        for style in Style::ALL {
            let made = styled(style);
            for step in &made.moves {
                assert!(
                    step.points.windows(2).all(|pair| pair[0].0 <= pair[1].0),
                    "{style:?} {step:?}"
                );
                assert!(step.points.iter().all(|(time, value)| {
                    (0.0..=made.length + 0.1).contains(time) && (-1.0..=1.0).contains(value)
                }));
                if step.deck == Deck::To {
                    let end = step.points.last().map(|point| point.1);
                    let resting = f64::from(u8::from(step.control == Control::Level));
                    assert_eq!(end, Some(resting), "{style:?} {:?}", step.control);
                }
            }
            let end = made.length + 0.1;
            assert!(value(&made.moves, Deck::From, Control::Level, end).abs() < 1e-9);
        }
    }

    #[test]
    fn two_basslines_never_play_at_full_strength() {
        for style in [
            Style::Blend,
            Style::Sweep,
            Style::Swap,
            Style::Loop,
            Style::Tease,
            Style::Double,
            Style::Chop,
        ] {
            let made = styled(style);
            for step in 0..100 {
                let at = made.length * f64::from(step) / 100.0;
                let bass = |deck| {
                    value(&made.moves, deck, Control::Level, at)
                        * (1.0 + value(&made.moves, deck, Control::Low, at))
                };
                let both = bass(Deck::From) + bass(Deck::To);
                assert!(both <= 1.1, "{style:?} at {at}: {both}");
            }
        }
    }

    #[test]
    fn beats_line_up_even_at_half_the_tempo() {
        for (from, to) in [(124.0, 128.0), (174.0, 87.0), (75.0, 150.0)] {
            let made = plan(&Request {
                style: Some(Style::Blend),
                ..request(profile(from, 100), profile(to, 100))
            });
            assert!(made.beat_matched);
            let ratio = made.rate * to / from;
            assert!([0.5, 1.0, 2.0].iter().any(|fit| (ratio - fit).abs() < 1e-6));
        }
    }

    #[test]
    fn a_cut_never_lands_on_a_silent_intro() {
        let mut quiet = profile(100.0, 100);
        quiet.energy[..8].fill(0.05);
        quiet.sections = vec![0, 8 * BAR, 40 * BAR];
        for style in [Style::Echo, Style::Roll, Style::Brake, Style::Cut] {
            let made = plan(&Request {
                style: Some(style),
                ..request(profile(130.0, 100), quiet.clone())
            });
            assert!(
                (made.entry - quiet.beats[8 * BAR]).abs() < 0.05,
                "{style:?}"
            );
        }
    }

    fn lands(made: &Transition) -> f64 {
        made.entry + (made.handover - made.enters_after) * made.rate
    }

    #[test]
    fn the_drop_of_the_new_song_lands_on_the_handover() {
        for style in Style::ALL {
            if matches!(style, Style::Loop | Style::Tease | Style::Chop) {
                continue;
            }
            let made = styled(style);
            let drop = dropping(126.0, &[32]).beats[32 * BAR];
            assert!((lands(&made) - drop).abs() < 0.05, "{style:?} {made:?}");
        }
    }

    #[test]
    fn a_song_leaves_when_its_drop_is_over() {
        let mut song = dropping(174.0, &[32, 96]);
        song.breaks = vec![64 * BAR];
        let made = plan(&Request {
            style: Some(Style::Blend),
            ..request(song.clone(), dropping(174.0, &[32]))
        });
        assert!((made.start + made.handover - song.beats[64 * BAR]).abs() < 0.05);
        assert_eq!(made.reasons[..2], [Reason::DropOver, Reason::LandsOnDrop]);
    }

    #[test]
    fn a_double_drop_needs_a_drop_in_both_songs() {
        let made = styled(Style::Double);
        let song = dropping(124.0, &[24, 64]);
        assert!((made.start + made.handover - song.beats[64 * BAR]).abs() < 0.05);
        assert_eq!(made.reasons[0], Reason::DropSwap);
        let plain = plan(&request(song, profile(126.0, 100)));
        assert!(!plain.available.contains(&Style::Double));
    }

    #[test]
    fn most_of_a_song_is_kept_when_asked_for() {
        let song = dropping(124.0, &[24, 64]);
        let made = plan(&Request {
            play: Play::Most,
            ..request(song.clone(), dropping(126.0, &[60]))
        });
        assert!(made.start + made.handover >= song.duration * 0.6);
        assert!(made.entry <= song.duration * 0.2);
    }

    #[test]
    fn chopping_never_plays_both_songs_or_none() {
        let made = styled(Style::Chop);
        for step in 0..400 {
            let at = made.length * f64::from(step) / 400.0;
            let level = |deck| value(&made.moves, deck, Control::Level, at);
            let both = level(Deck::From) + level(Deck::To);
            assert!((both - 1.0).abs() < 1e-6, "{at}: {both}");
        }
    }

    #[test]
    fn far_tempos_are_never_blended() {
        let made = plan(&Request {
            style: Some(Style::Blend),
            ..request(profile(100.0, 100), profile(130.0, 100))
        });
        assert!(!made.beat_matched);
        assert!(!made.available.contains(&Style::Blend));
        assert!((made.rate - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn singers_do_not_sing_over_each_other() {
        let mut from = profile(120.0, 100);
        from.sections = (60..96).step_by(4).map(|bar| bar * BAR).collect();
        let busy: Vec<f64> = (0..42).map(|line| f64::from(line) * 4.0).collect();
        let made = plan(&Request {
            from_sung: busy,
            to_sung: (4..40).map(|line| f64::from(line) * 4.0).collect(),
            style: Some(Style::Blend),
            ..request(from, profile(120.0, 100))
        });
        let last_word = 41.0 * 4.0 + 5.0;
        let first_word = made.start + 16.0 - made.entry;
        assert!(first_word >= last_word - 0.5, "{first_word} {made:?}");
    }

    #[test]
    fn a_line_is_not_cut_in_half() {
        let song = profile(120.0, 100);
        let out = song.beats[song.outro_start];
        let made = plan(&Request {
            from_sung: vec![out - 2.0],
            style: Some(Style::Cut),
            ..request(song, profile(100.0, 100))
        });
        assert!((made.start + made.handover - out).abs() > 1.0);
    }

    #[test]
    fn an_hour_of_mixing_stays_varied() {
        let mut recent: Vec<Look> = Vec::new();
        for song in 0..18_u8 {
            let next = |offset: u8| Profile {
                key: Some(Key {
                    pitch: (song + offset) * 7 % 12,
                    minor: false,
                }),
                ..profile(
                    124.0 + f64::from((song + offset) % 3),
                    96 + usize::from(song + offset),
                )
            };
            let made = plan(&Request {
                recent: recent.clone(),
                ..request(next(0), next(1))
            });
            recent.push(made.look);
        }
        for pair in recent.windows(3) {
            assert_ne!(pair[0].style, pair[1].style);
            assert_ne!(pair[0].style, pair[2].style);
        }
        let used = Style::ALL
            .iter()
            .filter(|style| recent.iter().any(|look| look.style == **style))
            .count();
        assert!(used >= 7, "{recent:?}");
        for (index, look) in recent.iter().enumerate() {
            assert!(
                !recent[..index]
                    .iter()
                    .rev()
                    .take(9)
                    .any(|used| used == look)
            );
        }
    }

    #[test]
    fn mixing_now_starts_at_the_next_bar() {
        let song = profile(120.0, 100);
        for style in Style::ALL {
            let made = plan(&Request {
                position: 50.3,
                now: true,
                style: Some(style),
                ..request(song.clone(), profile(120.0, 100))
            });
            assert!((made.start - 52.0).abs() < 0.01, "{style:?} {}", made.start);
        }
    }

    #[test]
    fn mixing_works_until_the_very_end() {
        let song = profile(120.0, 100);
        for tenth in 0..40 {
            let position = song.duration - f64::from(tenth) / 2.0;
            let made = plan(&Request {
                position,
                now: tenth % 2 == 0,
                ..request(song.clone(), profile(120.0, 100))
            });
            assert!(made.start >= position.min(song.duration));
            let end = match made.look.style {
                Style::Loop => made.start,
                _ => made.start + made.length,
            };
            assert!(end <= song.duration + 0.01, "{made:?}");
        }
    }

    #[test]
    fn a_short_song_is_lengthened_on_a_known_loop() {
        let jump = Jump { at: 44.0, to: 12.0 };
        let song = Profile {
            loops: vec![Jump { at: 40.0, to: 32.0 }, jump],
            ..profile(120.0, 40)
        };
        let made = plan(&request(song, profile(120.0, 100)));
        assert_eq!(made.stretch, Some(jump));
        assert_eq!(styled(Style::Blend).stretch, None);
    }

    #[test]
    fn songs_without_beats_still_get_a_transition() {
        let empty = || Profile {
            beats: Vec::new(),
            sections: Vec::new(),
            energy: Vec::new(),
            steady: false,
            intro_end: 0,
            outro_start: 0,
            duration: 30.0,
            ..profile(120.0, 32)
        };
        for (from, to) in [
            (empty(), empty()),
            (profile(120.0, 100), empty()),
            (empty(), profile(120.0, 100)),
        ] {
            let end = from.duration;
            let made = plan(&request(from, to));
            assert!(made.length > 0.0 && made.start + made.length <= end + 0.01);
        }
    }
}
