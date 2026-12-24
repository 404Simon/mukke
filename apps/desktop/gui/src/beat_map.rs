use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};

use mukke_api::media::EternalTrack;
use mukke_desktop_core::protocol::EternalStatus;
use rune::{Color, El, LineCap, Shape, canvas_with, col, el, row, text};

use crate::icons::Icon;
use crate::now_playing::{Load, panel_title};
use crate::state::State;
use crate::theme::{self, Palette, tabular};
use crate::widgets::{Button, Size, Variant, empty_state, spinner};

const PADDING: f32 = 18.0;
const MAX_TICKS: usize = 720;
const MAX_CONNECTIONS: usize = 1500;
const CURVE_POINTS: u8 = 14;
const JUMP_SECONDS: f64 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ring,
    Timeline,
}

pub struct Map {
    tempo: f32,
    beats: usize,
    ends: Vec<f64>,
    transitions: usize,
    branches: Vec<Vec<usize>>,
}

impl Map {
    pub fn new(track: EternalTrack) -> Self {
        let branches: Vec<Vec<usize>> = track
            .graph
            .branches
            .into_iter()
            .map(|branches| {
                branches
                    .into_iter()
                    .map(|branch| branch.destination)
                    .collect()
            })
            .collect();
        Self {
            tempo: track.analysis.tempo,
            beats: track.analysis.beats.len(),
            ends: track
                .analysis
                .beats
                .iter()
                .map(|beat| beat.start + beat.duration)
                .collect(),
            transitions: branches.iter().map(Vec::len).sum(),
            branches,
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn beat_at(&self, position_ms: i64) -> usize {
        let seconds = position_ms as f64 / 1000.0;
        let beat = self.ends.partition_point(|end| *end <= seconds);
        beat.min(self.beats.saturating_sub(1))
    }
}

#[derive(Clone, Copy)]
struct Plane {
    mode: Mode,
    count: usize,
    width: f32,
    height: f32,
}

#[allow(clippy::cast_precision_loss)]
impl Plane {
    fn radius(self) -> f32 {
        (self.width.min(self.height) / 2.0 - PADDING).max(8.0)
    }

    fn center(self) -> [f32; 2] {
        [self.width / 2.0, self.height / 2.0]
    }

    fn beat(self, index: usize) -> [f32; 2] {
        let last = self.count.saturating_sub(1).max(1);
        let ratio = index.min(last) as f32 / last as f32;
        match self.mode {
            Mode::Ring => {
                let (sin, cos) = (ratio * TAU - FRAC_PI_2).sin_cos();
                let [x, y] = self.center();
                [x + cos * self.radius(), y + sin * self.radius()]
            }
            Mode::Timeline => [
                PADDING + ratio * (self.width - PADDING * 2.0).max(1.0),
                self.height - PADDING,
            ],
        }
    }

    fn curve(self, from: usize, to: usize) -> Vec<[f32; 2]> {
        let (a, b) = (self.beat(from), self.beat(to));
        let middle = [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])];
        let control = match self.mode {
            Mode::Ring => {
                let center = self.center();
                [
                    middle[0] * 0.35 + center[0] * 0.65,
                    middle[1] * 0.35 + center[1] * 0.65,
                ]
            }
            Mode::Timeline => {
                let span = (b[0] - a[0]).abs() / self.width.max(1.0);
                let lift = (0.18 + 0.72 * span.sqrt()) * (self.height - PADDING * 2.0);
                [middle[0], self.height - PADDING - lift]
            }
        };
        (0..=CURVE_POINTS)
            .map(|step| {
                let t = f32::from(step) / f32::from(CURVE_POINTS);
                let mix = |axis: usize| {
                    (1.0 - t).powi(2) * a[axis]
                        + 2.0 * (1.0 - t) * t * control[axis]
                        + t.powi(2) * b[axis]
                };
                [mix(0), mix(1)]
            })
            .collect()
    }
}

fn circle(center: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    let points = if radius > 40.0 { 180_u8 } else { 24 };
    (0..=points)
        .map(|step| {
            let (sin, cos) = (f32::from(step) / f32::from(points) * TAU).sin_cos();
            [center[0] + cos * radius, center[1] + sin * radius]
        })
        .collect()
}

pub fn view(s: &State, p: &Palette, width: f32, height: f32) -> El {
    let centered = |child: El| el().size(width, height).center().child(child);
    let message = |title: &str, description: &str, action: Option<El>| {
        centered(empty_state(
            p,
            Some(Icon::Infinity),
            title,
            description,
            action,
        ))
    };
    if s.track().is_none() {
        return message(
            "Eternal mode",
            "Play a track to start the endless mix.",
            None,
        );
    }
    match s.eternal() {
        EternalStatus::Off => {
            return message(
                "Eternal mode is off",
                "Turn it on to loop this track with seamless jumps between similar passages.",
                Some(
                    Button::new("Turn on eternal mode")
                        .build(p, "eternal-on")
                        .on_press(|s: &mut State| s.toggle_eternal()),
                ),
            );
        }
        EternalStatus::Unavailable => {
            return message(
                "Eternal mode is unavailable",
                "Tracks over 15 minutes and some files cannot be looped endlessly.",
                None,
            );
        }
        EternalStatus::Loading | EternalStatus::Ready => {}
    }
    if matches!(s.now_playing.map.load(), Some(Load::Failed)) {
        return message(
            "Couldn't load the beat map",
            "Try again when the connection is back.",
            None,
        );
    }
    let Some(map) = s.now_playing.map.ready() else {
        return centered(
            col()
                .gap(12.0)
                .items_center()
                .child(spinner(20.0, p.muted_foreground))
                .child(
                    text("Finding jumps")
                        .font(theme::BODY_STRONG)
                        .color(p.foreground),
                ),
        );
    };
    let mode = s.now_playing.mode;
    let current = match s.beat {
        Some(beat) if !s.is_remote() => beat.index,
        _ => map.beat_at(s.position_ms()),
    };
    let choice = |label: &str, value: Mode| {
        Button::new(label)
            .variant(if mode == value {
                Variant::Outline
            } else {
                Variant::Ghost
            })
            .size(Size::Small)
            .build(p, format!("map-{label}"))
            .on_press(move |s: &mut State| s.now_playing.mode = value)
    };
    let detail = format!(
        "{:.1} BPM · {} beats · {} transitions",
        map.tempo, map.beats, map.transitions
    );
    let header = row()
        .w_full()
        .px(16.0)
        .pt(4.0)
        .pb(12.0)
        .gap(8.0)
        .items_center()
        .child(panel_title(p, "Beat map", detail))
        .child(choice("Ring", Mode::Ring))
        .child(choice("Timeline", Mode::Timeline));
    let canvas_height = height - 72.0;
    let plane = Plane {
        mode,
        count: map.beats,
        width,
        height: canvas_height,
    };
    let now = s.clock;
    let jumps: Vec<(usize, usize, f64)> = s
        .now_playing
        .jumps
        .iter()
        .map(|jump| (jump.from, jump.to, (now - jump.at) / JUMP_SECONDS))
        .collect();
    let (border, muted, tint, ink) = (p.border, p.muted_foreground, p.tint, p.foreground);
    let (still, moving) = (map.clone(), map.clone());
    col().size(width, height).child(header).child(
        el().size(width, canvas_height)
            .child(
                canvas_with(move |_, _| backdrop(&still, plane, border, muted))
                    .key(format!("map-still-{mode:?}"))
                    .size(width, canvas_height)
                    .absolute(0.0, 0.0),
            )
            .child(
                canvas_with(move |_, _| overlay(&moving, plane, current, &jumps, tint, ink))
                    .size(width, canvas_height)
                    .absolute(0.0, 0.0),
            )
            .child(
                text(format!("Beat {} / {}", current + 1, map.beats))
                    .font(tabular(theme::SMALL))
                    .color(p.muted_foreground)
                    .absolute(12.0, canvas_height - 28.0),
            ),
    )
}

#[allow(clippy::cast_possible_truncation)]
fn backdrop(map: &Map, plane: Plane, border: Color, muted: Color) -> Shape {
    let outline = match plane.mode {
        Mode::Ring => circle(plane.center(), plane.radius()),
        Mode::Timeline => vec![plane.beat(0), plane.beat(map.beats)],
    };
    let mut shape = Shape::new().stroke(outline, 1.0, border.alpha(0.75));
    let [center_x, center_y] = plane.center();
    for index in (0..map.beats).step_by(map.beats.div_ceil(MAX_TICKS).max(1)) {
        let at = plane.beat(index);
        let inner = match plane.mode {
            Mode::Ring => [
                center_x + (at[0] - center_x) * 0.94,
                center_y + (at[1] - center_y) * 0.94,
            ],
            Mode::Timeline => [at[0], at[1] - 5.0],
        };
        shape = shape.line(at, inner, 1.0, LineCap::Round, border.alpha(0.45));
    }
    let mut seen = HashSet::new();
    let all = map
        .branches
        .iter()
        .enumerate()
        .flat_map(|(from, targets)| targets.iter().map(move |to| (from, *to)))
        .step_by(map.transitions.div_ceil(MAX_CONNECTIONS).max(1));
    for (from, to) in all {
        let cell = |index: usize| plane.beat(index).map(|axis| (axis / 3.0) as i32);
        if from + 1 != map.beats && seen.insert((cell(from), cell(to))) {
            shape = shape.stroke(plane.curve(from, to), 1.0, muted.alpha(0.28));
        }
    }
    shape
}

#[allow(clippy::cast_possible_truncation)]
fn overlay(
    map: &Map,
    plane: Plane,
    current: usize,
    jumps: &[(usize, usize, f64)],
    tint: Color,
    ink: Color,
) -> Shape {
    let mut shape = Shape::new();
    for target in map.branches.get(current).into_iter().flatten() {
        shape = shape.stroke(plane.curve(current, *target), 1.25, tint.alpha(0.3));
    }
    for (from, to, age) in jumps {
        let fresh = (1.0 - *age as f32).clamp(0.0, 1.0);
        let color = tint.alpha(0.25 + fresh * 0.75);
        shape = shape
            .stroke(plane.curve(*from, *to), 2.0 + fresh * 2.0, color)
            .fill(circle(plane.beat(*to), 3.0), color);
    }
    let at = plane.beat(current);
    if plane.mode == Mode::Timeline {
        shape = shape.line([at[0], PADDING], at, 1.0, LineCap::Round, tint.alpha(0.45));
    }
    shape
        .fill(circle(at, 11.0), tint.alpha(0.18))
        .fill(circle(at, 4.5), tint)
        .stroke(circle(at, 6.5), 1.5, ink.alpha(0.8))
}

#[cfg(test)]
mod tests {
    use mukke_api::media::{EternalAnalysis, EternalBeat, EternalGraph};

    use super::*;

    #[test]
    fn a_position_belongs_to_the_beat_that_plays() {
        let beat = |start: f64| EternalBeat {
            start,
            duration: 0.5,
        };
        let map = Map::new(EternalTrack {
            analysis: EternalAnalysis {
                duration: 2.0,
                tempo: 120.0,
                beats: vec![beat(0.25), beat(0.75), beat(1.25)],
            },
            graph: EternalGraph {
                branches: Vec::new(),
                threshold: 0.0,
                last_branch_point: 0,
            },
        });
        let beats = [0, 749, 750, 1300, 9000].map(|position| map.beat_at(position));
        assert_eq!(beats, [0, 0, 1, 2, 2]);
    }
}
