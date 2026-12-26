use serde::{Deserialize, Serialize};

use crate::choice::Style;
use crate::profile::Jump;

const CUT: f64 = 0.02;
const WASH_ENTRY: f64 = 0.15;
const ROLL: [f64; 10] = [2.0, 2.0, 1.0, 1.0, 0.5, 0.5, 0.25, 0.25, 0.25, 0.25];
const ROLL_BEATS: f64 = 8.0;
const BRAKE_BEATS: f64 = 2.0;
const ARRIVAL_BEATS: f64 = 4.0;
const CHOPS: [(f64, f64); 5] = [
    (0.25, 0.5),
    (0.625, 0.75),
    (0.8125, 0.875),
    (0.90625, 0.9375),
    (0.96875, 1.0),
];
pub(crate) const LOOP_BEATS: usize = 8;
pub(crate) const TEASE_BEATS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Deck {
    From,
    To,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    Level,
    Low,
    Mid,
    High,
    Filter,
    Echo,
    Reverb,
    Riser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Entrance {
    Airy,
    Muffled,
    Thin,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Exit {
    Echo,
    Thin,
    Sink,
    Fade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Look {
    pub style: Style,
    pub entrance: Entrance,
    pub exit: Exit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Move {
    pub deck: Deck,
    pub control: Control,
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Default)]
pub(crate) struct Recipe {
    pub moves: Vec<Move>,
    pub enters_after: f64,
    pub rolls: Vec<Jump>,
    pub brake_after: Option<f64>,
    pub tail: f64,
}

pub(crate) struct Timing {
    pub length: f64,
    pub handover: f64,
    pub beat: f64,
    pub start: f64,
}

impl Recipe {
    pub(crate) fn new(look: Look, timing: &Timing) -> Self {
        let Timing {
            length,
            handover,
            beat,
            start,
        } = *timing;
        let mut moves = entrance(look, timing);
        moves.extend(exit(look, timing));
        let origin = start + length - ROLL_BEATS * beat;
        let (rolls, brake_after) = match look.style {
            Style::Roll => (rolls(origin, beat), None),
            Style::Brake => (Vec::new(), Some(length - BRAKE_BEATS * beat)),
            _ => (Vec::new(), None),
        };
        Self {
            moves,
            enters_after: match look.style {
                Style::Echo | Style::Roll | Style::Brake | Style::Cut => handover,
                Style::Wash => length * WASH_ENTRY,
                _ => 0.0,
            },
            rolls,
            brake_after,
            tail: 8.0 * beat,
        }
    }
}

fn moves(deck: Deck, tracks: &[(Control, &[(f64, f64)])]) -> Vec<Move> {
    tracks
        .iter()
        .map(|(control, points)| Move {
            deck,
            control: *control,
            points: points.to_vec(),
        })
        .collect()
}

fn entrance(look: Look, timing: &Timing) -> Vec<Move> {
    let Timing {
        length,
        handover,
        beat,
        ..
    } = *timing;
    let swap = handover - beat;
    let low = (Control::Low, [(0.0, -1.0), (swap, -1.0), (handover, 0.0)]);
    let arrived = (ARRIVAL_BEATS * beat).min(handover / 2.0);
    let rising = [(0.0, 0.0), (arrived, 0.75), (handover, 1.0)];
    match (look.style, look.entrance) {
        (Style::Tease, _) => moves(
            Deck::To,
            &[
                (Control::Level, &[(0.0, 0.0), (swap, 0.7), (handover, 1.0)]),
                (
                    Control::Low,
                    &[(0.0, -1.0), (handover - CUT, -1.0), (handover, 0.0)],
                ),
                (
                    Control::Filter,
                    &[(0.0, -0.7), (handover - CUT, -0.35), (handover, 0.0)],
                ),
            ],
        ),
        (Style::Loop, _) => moves(
            Deck::To,
            &[
                (
                    Control::Level,
                    &[(0.0, 0.0), (length / 4.0, 0.85), (length / 2.0, 1.0)],
                ),
                (
                    Control::Low,
                    &[
                        (0.0, -1.0),
                        (length / 2.0 - beat, -1.0),
                        (length / 2.0, 0.0),
                    ],
                ),
            ],
        ),
        (Style::Wash, _) => moves(
            Deck::To,
            &[
                (
                    Control::Level,
                    &[(length * WASH_ENTRY, 0.0), (handover, 0.9), (length, 1.0)],
                ),
                (
                    Control::Filter,
                    &[(length * WASH_ENTRY, -0.4), (handover, 0.0)],
                ),
            ],
        ),
        (Style::Chop, _) => moves(Deck::To, &[(Control::Level, &chops(length, 0.0, 1.0))]),
        (_, Entrance::Full) => Vec::new(),
        (_, Entrance::Airy) => moves(
            Deck::To,
            &[
                (Control::Level, &rising),
                (low.0, &low.1),
                (Control::Mid, &[(0.0, -0.5), (handover, 0.0)]),
            ],
        ),
        (_, Entrance::Muffled) => moves(
            Deck::To,
            &[
                (Control::Level, &rising),
                (low.0, &low.1),
                (
                    Control::Filter,
                    &[(0.0, -0.7), (handover, -0.15), (length, 0.0)],
                ),
            ],
        ),
        (_, Entrance::Thin) => moves(
            Deck::To,
            &[
                (Control::Level, &rising),
                (low.0, &low.1),
                (
                    Control::Filter,
                    &[(0.0, 0.5), (swap, 0.15), (handover, 0.0)],
                ),
            ],
        ),
    }
}

fn exit(look: Look, timing: &Timing) -> Vec<Move> {
    let Timing {
        length,
        handover,
        beat,
        ..
    } = *timing;
    let cut = [(length, 1.0), (length + CUT, 0.0)];
    match look.style {
        Style::Echo | Style::Tease | Style::Cut => {
            let mut leaving = moves(Deck::From, &[(Control::Level, &cut)]);
            leaving.extend(throw(look, (length - 4.0 * beat).max(0.0), length));
            leaving
        }
        Style::Roll => {
            let half = length / 2.0;
            let trail = if look.exit == Exit::Echo {
                Control::Echo
            } else {
                Control::Reverb
            };
            moves(
                Deck::From,
                &[
                    (Control::Level, &cut),
                    (Control::Filter, &[(0.0, 0.0), (length, 0.6)]),
                    (trail, &[(half, 0.0), (length, 0.6), (length + CUT, 0.0)]),
                    (
                        Control::Riser,
                        &[(half, 0.0), (length, 1.0), (length + CUT, 0.0)],
                    ),
                ],
            )
        }
        Style::Brake => {
            let brake = length - BRAKE_BEATS * beat;
            moves(
                Deck::From,
                &[
                    (Control::Level, &cut),
                    (
                        Control::Reverb,
                        &[
                            (brake - beat, 0.0),
                            (brake, 0.6),
                            (length, 0.6),
                            (length + CUT, 0.0),
                        ],
                    ),
                ],
            )
        }
        Style::Wash => moves(
            Deck::From,
            &[
                (Control::Level, &[(length / 2.0, 1.0), (length, 0.0)]),
                (Control::Filter, &[(length * 0.3, 0.0), (length, 0.5)]),
                (
                    Control::Reverb,
                    &[
                        (0.0, 0.0),
                        (length * 0.6, 0.9),
                        (length, 0.9),
                        (length + CUT, 0.0),
                    ],
                ),
            ],
        ),
        Style::Double => {
            let last = length - 4.0 * beat;
            let mut leaving = moves(
                Deck::From,
                &[
                    (Control::Low, &[(handover - beat, 0.0), (handover, -1.0)]),
                    (Control::Level, &[(last, 1.0), (length, 0.0)]),
                ],
            );
            leaving.extend(throw(look, length - 8.0 * beat, length));
            leaving
        }
        Style::Chop => {
            let mut leaving = moves(Deck::From, &[(Control::Level, &chops(length, 1.0, 0.0))]);
            leaving.extend(throw(look, length - 4.0 * beat, length));
            leaving
        }
        Style::Blend | Style::Sweep | Style::Swap | Style::Loop => {
            let swap = if look.style == Style::Loop {
                length / 2.0
            } else {
                handover
            };
            let mut leaving = moves(
                Deck::From,
                &[
                    (Control::Low, &[(swap - beat, 0.0), (swap, -1.0)]),
                    (
                        Control::Level,
                        &[(swap + (length - swap) / 4.0, 1.0), (length, 0.0)],
                    ),
                ],
            );
            leaving.extend(throw(look, swap, length));
            leaving
        }
    }
}

fn chops(length: f64, resting: f64, chopped: f64) -> Vec<(f64, f64)> {
    let mut points: Vec<(f64, f64)> = vec![(0.0, resting)];
    for (start, end) in CHOPS {
        points.extend([
            (start * length, resting),
            (start * length + CUT, chopped),
            (end * length, chopped),
            (end * length + CUT, resting),
        ]);
    }
    points.pop();
    points
}

fn throw(look: Look, start: f64, end: f64) -> Vec<Move> {
    let middle = f64::midpoint(start, end);
    let thinnest = if look.style.overlaps() { 0.8 } else { 0.55 };
    let tail = |peak: f64| [(middle, 0.0), (end - CUT, peak), (end, 0.0)];
    match look.exit {
        Exit::Echo => moves(
            Deck::From,
            &[(Control::Echo, &[(start, 0.0), (end - CUT, 0.8), (end, 0.0)])],
        ),
        Exit::Thin => moves(
            Deck::From,
            &[
                (Control::Filter, &[(start, 0.0), (end, thinnest)]),
                (Control::Echo, &tail(0.4)),
            ],
        ),
        Exit::Sink => moves(
            Deck::From,
            &[
                (Control::Filter, &[(start, 0.0), (end, -0.75)]),
                (Control::Reverb, &tail(0.5)),
            ],
        ),
        Exit::Fade => moves(
            Deck::From,
            &[
                (Control::Mid, &[(start, 0.0), (end, -0.7)]),
                (Control::High, &[(start, 0.0), (end, -0.7)]),
            ],
        ),
    }
}

fn rolls(origin: f64, beat: f64) -> Vec<Jump> {
    ROLL[..ROLL.len() - 1]
        .iter()
        .map(|beats| Jump {
            at: origin + beats * beat,
            to: origin,
        })
        .collect()
}
