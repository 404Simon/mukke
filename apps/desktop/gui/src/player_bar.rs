use mukke_api::entities::{DeviceClient, LikeKind};
use mukke_api::realtime::RepeatMode;
use mukke_desktop_core::protocol::{Control, EternalStatus};
use rune::{
    Align, Cursor, Drag, El, Key, KeyEvent, Link, LinkPaint, Phase, Shape, Tx, col, el, row, text,
};

use crate::format::time;
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu, with_menu};
use crate::state::{Panel, Route, State};
use crate::theme::{self, CONTROL, ICON, Palette, RADIUS, RADIUS_PAGE, tabular};
use crate::tracks::{current_entries, like_button};
use crate::widgets::{
    Variant, cover, hover_wash, icon_button, pressable, slider, spinner, text_link, toggle_button,
};

pub const HEIGHT: f32 = 84.0;
const MIN_LEVEL: f32 = 0.08;
const SEEK_STEP_MS: i64 = 5000;
const FINE_SEEK_STEP_MS: i64 = 1000;
const SEEK_PAGE_MS: i64 = 10_000;
const VOLUME_STEP: f64 = 0.05;
const LOUD: f64 = 0.5;
const ETERNAL_NOTE: &str = "Eternal mode restarts on the new device";

pub fn view(s: &State, dark: bool, width: f32) -> El {
    let p = s.track_palette(dark);
    let mut tools = row().gap(2.0).items_center();
    if width >= 896.0 {
        tools = tools.child(panel_toggle(
            s,
            &p,
            Panel::Lyrics,
            "Lyrics panel",
            Icon::Mic,
        ));
    }
    tools = tools.child(panel_toggle(
        s,
        &p,
        Panel::Queue,
        "Queue panel",
        Icon::ListMusic,
    ));
    if width >= 896.0 {
        tools = tools.child(eternal_button(s, &p, "bar-eternal"));
    }
    tools = tools.children(device_button(s, &p, "bar-devices"));
    if width >= 1152.0 {
        tools = tools.child(volume(s, &p, "bar", 96.0).ml(4.0));
    }
    let roomy = width >= 720.0;
    let gap = if width >= 1024.0 { 32.0 } else { 16.0 };
    row()
        .key("player-bar")
        .w(width)
        .h(HEIGHT)
        .px(16.0)
        .gap(gap)
        .items_center()
        .radius(RADIUS_PAGE)
        .fill(p.deck)
        .child(track_info(s, &p, width >= 896.0).grow(1.0).shrink())
        .child(
            row()
                .grow(2.0)
                .shrink()
                .gap(16.0)
                .items_center()
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .children(roomy.then(|| shuffle_button(s, &p, "bar-shuffle")))
                        .child(transport(s, &p, "bar", false))
                        .children(roomy.then(|| repeat_button(s, &p, "bar-repeat"))),
                )
                .child(seek_inline(s, &p, roomy)),
        )
        .child(tools)
}

fn track_info(s: &State, p: &Palette, with_like: bool) -> El {
    let Some(track) = s.track() else {
        return col()
            .child(
                text("Nothing playing")
                    .font(theme::BODY_STRONG)
                    .color(p.foreground),
            )
            .child(
                text("Pick something to play")
                    .font(theme::SMALL)
                    .color(p.wash(0.75)),
            );
    };
    let id = track.id;
    let artwork = s.library.track_artwork(track);
    let open = |s: &mut State| s.open_now_playing();
    let mut info = row()
        .gap(12.0)
        .items_center()
        .child(
            el().key("bar-cover")
                .role("button")
                .label("Open now playing")
                .hover_group()
                .cursor(Cursor::Pointer)
                .child(cover(s, p, artwork, &track.title, 56.0).radius(RADIUS))
                .child(hover_wash(p, RADIUS))
                .on_press(open),
        )
        .child(
            col()
                .shrink()
                .child(
                    text_link(p, track.title.clone())
                        .key("bar-title")
                        .min_h(24.0)
                        .font(theme::BODY_STRONG)
                        .truncate()
                        .on_link(move |s: &mut State, _: &str, _: &mut Tx| open(s)),
                )
                .child(credits(s, p, "bar-credits", theme::SMALL, 0.75, false)),
        );
    if with_like && !s.is_guest() {
        let liked = s.library.is_liked(LikeKind::Track, id);
        info = info.child(like_button(p, "bar-like", LikeKind::Track, id, liked));
    }
    with_menu(info, current_entries)
}

pub fn credits(
    s: &State,
    p: &Palette,
    key: &'static str,
    font: rune::tok::TextStyle,
    strength: f32,
    with_album: bool,
) -> El {
    let Some(track) = s.track() else {
        return el();
    };
    let artists = track
        .artist_ids
        .iter()
        .map(|id| (s.library.artist_name(*id), Route::Artist(*id)));
    let album = with_album.then(|| (s.library.album_title(track), Route::Album(track.album_id)));
    let mut line = String::new();
    let mut links = Vec::new();
    let mut routes = Vec::new();
    for (name, route) in artists.chain(album) {
        if !line.is_empty() {
            line.push_str(match route {
                Route::Album(_) => " · ",
                _ => ", ",
            });
        }
        let start = line.len();
        line.push_str(name);
        let paint = LinkPaint::default()
            .color(p.foreground)
            .underline(p.foreground);
        links.push(Link::new(start..line.len(), routes.len().to_string()).hover(paint));
        routes.push(route);
    }
    let line = text(line)
        .key(key)
        .font(font)
        .color(p.wash(strength))
        .truncate()
        .on_link(move |s: &mut State, index: &str, tx: &mut Tx| {
            let index = index.parse::<usize>().ok();
            if let Some(route) = index.and_then(|index| routes.get(index)) {
                s.open(*route, tx);
            }
        });
    links.into_iter().fold(line, El::link)
}

fn panel_toggle(s: &State, p: &Palette, panel: Panel, label: &str, icon: Icon) -> El {
    toggle_button(
        p,
        format!("toggle-{label}"),
        icon,
        label,
        s.panel == Some(panel),
    )
    .on_press(move |s: &mut State| s.toggle_panel(panel))
}

pub fn shuffle_button(s: &State, p: &Palette, key: &str) -> El {
    let on = s.playback.as_ref().is_some_and(|playback| playback.shuffle);
    toggle_button(p, key, Icon::Shuffle, "Shuffle", on).on_press(|s: &mut State| s.toggle_shuffle())
}

pub fn repeat_button(s: &State, p: &Palette, key: &str) -> El {
    let mode = s
        .playback
        .as_ref()
        .map_or(RepeatMode::Off, |playback| playback.repeat);
    let (icon, label) = match mode {
        RepeatMode::Off => (Icon::Repeat, "Repeat: off"),
        RepeatMode::All => (Icon::Repeat, "Repeat: all"),
        RepeatMode::One => (Icon::RepeatOne, "Repeat: one"),
    };
    toggle_button(p, key, icon, label, mode != RepeatMode::Off)
        .on_press(|s: &mut State| s.cycle_repeat())
}

pub fn eternal_button(s: &State, p: &Palette, key: &str) -> El {
    let status = s.eternal();
    if status == EternalStatus::Loading {
        return icon_button(
            p,
            key,
            spinner(ICON, p.foreground),
            "Eternal mode",
            Variant::Outline,
        )
        .on_press(|s: &mut State| s.toggle_eternal());
    }
    toggle_button(
        p,
        key,
        Icon::Infinity,
        "Eternal mode",
        status != EternalStatus::Off,
    )
    .on_press(|s: &mut State| s.toggle_eternal())
}

pub fn device_button(s: &State, p: &Palette, key: &'static str) -> Option<El> {
    let playback = s.playback.as_ref()?;
    if playback.devices.is_empty() {
        return None;
    }
    let remote = playback.remote_device();
    let label = match remote {
        Some(device) => format!("Playing on {}", device.name),
        None => "Devices".to_owned(),
    };
    let button = toggle_button(p, key, Icon::Speaker, label, remote.is_some());
    Some(button.on_press(move |s: &mut State| {
        let entries = device_entries(s);
        s.menu = Some(Menu::new(Anchor::Above(key.to_owned()), entries));
    }))
}

fn device_entries(s: &State) -> Vec<Entry> {
    let Some(playback) = &s.playback else {
        return Vec::new();
    };
    let devices = playback.devices.iter().map(|device| {
        let id = device.id;
        let icon = match device.client {
            DeviceClient::Android => Icon::Phone,
            DeviceClient::Desktop => Icon::Laptop,
            DeviceClient::Web => Icon::Monitor,
        };
        let name = if id == playback.own_device {
            format!("{} (this device)", device.name)
        } else {
            device.name.clone()
        };
        Entry::new(icon, name, move |s, _| s.control(Control::Transfer(id)))
            .checked(playback.active_device == Some(id))
            .enabled(device.can_play)
    });
    let is_eternal = playback.eternal != EternalStatus::Off;
    let note = is_eternal.then(|| Entry::Label(ETERNAL_NOTE.to_owned()));
    std::iter::once(Entry::Label("Devices".to_owned()))
        .chain(devices)
        .chain(note)
        .collect()
}

pub fn transport(s: &State, p: &Palette, scope: &str, large: bool) -> El {
    let enabled = s.track().is_some();
    let (skip, glyph, play) = if large {
        (56.0, 28.0, 72.0)
    } else {
        (CONTROL, ICON, 44.0)
    };
    let skip_button = |key: &str, icon: Icon, label: &str, control: fn() -> Control| {
        let button = icon_button(
            p,
            format!("{scope}-{key}"),
            icon.filled(glyph).color(p.foreground),
            label,
            Variant::Ghost,
        )
        .size(skip, skip)
        .radius(skip / 2.0);
        pressable(button, enabled).on_press(move |s: &mut State| s.control(control()))
    };
    let buffering = s
        .playback
        .as_ref()
        .is_some_and(|playback| playback.buffering);
    let inner = if large { 32.0 } else { 20.0 };
    let symbol = if buffering {
        spinner(inner, p.primary_foreground)
    } else if s.is_playing() {
        Icon::Pause
            .filled(inner)
            .key("pause")
            .icon_stroke_scale(0.0)
            .color(p.primary_foreground)
    } else {
        Icon::Play
            .filled(inner)
            .key("play")
            .color(p.primary_foreground)
            .ml(inner * 0.08)
    };
    let label = if s.is_playing() { "Pause" } else { "Play" };
    let toggle = icon_button(
        p,
        format!("{scope}-toggle"),
        symbol,
        label,
        Variant::Primary,
    )
    .size(play, play)
    .radius(play / 2.0);
    row()
        .gap(if large { 12.0 } else { 4.0 })
        .items_center()
        .child(skip_button(
            "previous",
            Icon::SkipBack,
            "Previous track",
            || Control::Previous,
        ))
        .child(pressable(toggle, enabled).on_press(|s: &mut State| s.control(Control::Toggle)))
        .child(skip_button("next", Icon::SkipForward, "Next track", || {
            Control::Next
        }))
}

#[allow(clippy::cast_precision_loss)]
fn progress(s: &State) -> (f32, i64, i64) {
    let duration = s.track().map_or(0, |track| track.duration_ms);
    let position = match s.seek_preview {
        #[allow(clippy::cast_possible_truncation)]
        Some(preview) => (f64::from(preview) * duration as f64) as i64,
        None => s.position_ms(),
    };
    let ratio = if duration > 0 {
        (position as f32 / duration as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (ratio, position, duration)
}

fn clock(p: &Palette, milliseconds: i64) -> El {
    text(time(milliseconds))
        .font(tabular(theme::SMALL))
        .color(p.wash(0.8))
}

fn seek_inline(s: &State, p: &Palette, with_clocks: bool) -> El {
    let (ratio, position, duration) = progress(s);
    row()
        .grow(1.0)
        .shrink()
        .gap(12.0)
        .items_center()
        .children(with_clocks.then(|| clock(p, position).w(40.0).align(Align::End)))
        .child(waveform(s, p, "bar-seek", ratio, 40.0, 2.0).grow(1.0))
        .children(with_clocks.then(|| clock(p, duration).w(40.0)))
}

pub fn seek_stacked(s: &State, p: &Palette) -> El {
    let (ratio, position, duration) = progress(s);
    col()
        .w_full()
        .gap(4.0)
        .child(waveform(s, p, "stage-seek", ratio, 64.0, 3.0).w_full())
        .child(
            row()
                .w_full()
                .justify_between()
                .child(clock(p, position))
                .child(clock(p, duration)),
        )
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn levels(peaks: &[u8], bars: usize) -> Vec<f32> {
    (0..bars)
        .map(|bar| {
            let start = bar * peaks.len() / bars;
            let end = ((bar + 1) * peaks.len() / bars).max(start + 1);
            let peak = peaks
                .get(start..end.min(peaks.len()))
                .and_then(|range| range.iter().max())
                .copied()
                .unwrap_or(0);
            (f32::from(peak) / 255.0).powf(1.4).max(MIN_LEVEL)
        })
        .collect()
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn waveform(s: &State, p: &Palette, key: &str, ratio: f32, height: f32, bar: f32) -> El {
    let peaks = s.now_playing.peaks();
    let (played, rest) = (p.primary, p.wash(0.3));
    let enabled = s.track().is_some();
    let element = el()
        .key(key)
        .role("slider")
        .label("Seek")
        .range_value(ratio.into(), 0.0, 1.0)
        .h(height)
        .shape_with(move |[width, height], _| {
            let gap = bar - 0.5;
            let count = (((width + gap) / (bar + gap)).floor() as usize).max(1);
            let step = (width + gap) / count as f32;
            let head = ratio * width;
            let levels = levels(peaks.as_deref().map_or(&[], Vec::as_slice), count);
            levels
                .into_iter()
                .enumerate()
                .fold(Shape::new(), |shape, (index, level)| {
                    let x = index as f32 * step;
                    let size = (level * height).max(bar);
                    let y = (height - size) / 2.0;
                    let filled = (head - x).clamp(0.0, bar);
                    let shape = if filled < bar {
                        shape.rect([x + filled, y, bar - filled, size], rest)
                    } else {
                        shape
                    };
                    if filled > 0.0 {
                        shape.rect([x, y, filled, size], played)
                    } else {
                        shape
                    }
                })
        });
    if !enabled {
        return element.opacity(0.5);
    }
    element
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            tx.instant();
            let at = (drag.x / drag.w.max(1.0)).clamp(0.0, 1.0);
            s.seek_preview = Some(at);
            if drag.phase == Phase::Up {
                s.seek_preview = None;
                if !drag.cancelled() {
                    s.seek_to_ratio(at);
                }
            }
        })
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| {
            let step = if event.mods.shift {
                FINE_SEEK_STEP_MS
            } else {
                SEEK_STEP_MS
            };
            let duration = s.track().map_or(0, |track| track.duration_ms);
            s.control(match event.key {
                Key::Left | Key::Down => Control::SeekBy(-step),
                Key::Right | Key::Up => Control::SeekBy(step),
                Key::PageDown => Control::SeekBy(-SEEK_PAGE_MS),
                Key::PageUp => Control::SeekBy(SEEK_PAGE_MS),
                Key::Home => Control::SeekTo(0),
                Key::End => Control::SeekTo(duration),
                _ => return false,
            });
            true
        })
}

pub fn volume(s: &State, p: &Palette, scope: &str, width: f32) -> El {
    let level = s.playback.as_ref().map_or(1.0, |playback| playback.volume);
    let (icon, label) = if level == 0.0 {
        (Icon::VolumeOff, "Unmute")
    } else if level < LOUD {
        (Icon::VolumeLow, "Mute")
    } else {
        (Icon::VolumeHigh, "Mute")
    };
    #[allow(clippy::cast_possible_truncation)]
    let track = slider(p, &format!("{scope}-volume"), "Volume", level as f32)
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            tx.instant();
            let value = ((drag.x - 7.0) / (drag.w - 14.0).max(1.0)).clamp(0.0, 1.0);
            s.set_volume(value.into());
        })
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| {
            let step = match event.key {
                Key::Left | Key::Down => -VOLUME_STEP,
                Key::Right | Key::Up => VOLUME_STEP,
                _ => return false,
            };
            s.control(Control::ChangeVolume(step));
            true
        });
    row()
        .items_center()
        .child(
            icon_button(
                p,
                format!("{scope}-mute"),
                icon.draw(ICON).color(p.wash(0.75)),
                label,
                Variant::Ghost,
            )
            .on_press(|s: &mut State| s.toggle_mute()),
        )
        .child(row().w(width).child(track))
}
