use mukke_api::entities::{Device, DeviceClient};
use mukke_api::soundcloud::SoundcloudSync;
use mukke_desktop_core::protocol::{
    MAX_CROSSFADE_SECONDS, Method, ReplayGainMode, Request, Settings, Theme,
};
use rune::{Cursor, Drag, El, Phase, TextEdit, Tx, col, el, row, text};
use serde_json::{Value, json};

use super::Page;
use crate::dialogs::{Dialog, profile_select};
use crate::format::{bytes, count};
use crate::icons::Icon;
use crate::link::Link;
use crate::menu::{Anchor, Entry, Menu};
use crate::shell::{Frame, page_header};
use crate::state::State;
use crate::theme::{self, CONTROL, GUTTER, ICON, Palette, ROW, poster, tabular};
use crate::tracks::date_time;
use crate::widgets::{
    Button, Size, Variant, alert, badge, centered_spinner, field, password_field, select, slider,
    switch,
};

const TWO_COLUMNS: f32 = 896.0;
const SETTING_GAP: f32 = 24.0;
const CACHE_SIZES: [u64; 5] = [512, 1024, 2048, 5120, 10240];

#[derive(Default)]
pub struct SettingsPage {
    threshold: TextEdit,
    device_name: TextEdit,
    soundcloud_profile: TextEdit,
    soundcloud: Option<SoundcloudSync>,
    soundcloud_error: Option<String>,
    show_failures: bool,
    current_password: TextEdit,
    new_password: TextEdit,
    password_error: Option<String>,
    devices: Option<Vec<Device>>,
}

impl SettingsPage {
    pub fn is_importing(&self) -> bool {
        self.soundcloud
            .as_ref()
            .is_some_and(|sync| sync.waiting > 0)
    }
}

pub fn load(s: &mut State) {
    let threshold = s
        .settings
        .eternal_threshold
        .map_or_else(String::new, |value| value.to_string());
    s.pages.settings.threshold = TextEdit::new(threshold);
    s.pages.settings.device_name = TextEdit::new(s.settings.device_name.clone());
    if !s.is_guest() {
        fetch_soundcloud(s.link());
        load_devices(s);
    }
}

pub fn fetch_soundcloud(link: &Link) {
    link.call(
        Method::Get,
        "soundcloud",
        None,
        |s: &mut State, sync: Result<SoundcloudSync, String>, _| {
            if let Ok(sync) = sync {
                s.pages.settings.soundcloud = Some(sync);
            }
        },
    );
}

fn load_devices(s: &State) {
    s.link().call(
        Method::Get,
        "auth/devices",
        None,
        |s: &mut State, devices: Result<Vec<Device>, String>, _| {
            if let Ok(devices) = devices {
                s.pages.settings.devices = Some(devices);
            }
        },
    );
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let wide = frame.width >= TWO_COLUMNS;
    let mut sections = col().px(GUTTER).gap(48.0).w_full().max_w(1080.0);
    sections = sections.child(section(
        p,
        wide,
        "Appearance",
        "Choose how mukke looks on this computer.",
        theme_setting(s, p),
    ));
    sections = sections.child(section(
        p,
        wide,
        "Playback",
        "Audio settings are stored on this computer.",
        playback(s, p),
    ));
    sections = sections.child(section(
        p,
        wide,
        "Keyboard",
        "Every command can have its own keys.",
        keyboard(s, p),
    ));
    sections = sections.child(section(
        p,
        wide,
        "Storage",
        "Downloads play without a connection. The cache keeps the songs you played last.",
        storage(s, p),
    ));
    if !s.is_guest() {
        sections = sections.child(section(
            p,
            wide,
            "SoundCloud",
            "Copies the songs you like on SoundCloud to your library and keeps them in sync.",
            soundcloud(s, p),
        ));
    }
    sections = sections.child(section(
        p,
        wide,
        "This computer",
        "Used the next time this computer logs in to a server.",
        setting(
            p,
            "Device name",
            "Shown in the device list and the Connect picker.",
            field(p, &s.pages.settings.device_name, "device-name", "Desktop")
                .on_edit(|s: &mut State| &mut s.pages.settings.device_name)
                .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
                .on_focus_change(|s: &mut State, focused, _: &mut Tx| {
                    let name = s.pages.settings.device_name.text.trim().to_owned();
                    if !focused && !name.is_empty() && name != s.settings.device_name {
                        s.save_settings(|settings| settings.device_name = name);
                    }
                }),
        ),
    ));
    if !s.is_guest() {
        sections = sections
            .child(section(
                p,
                wide,
                "Account",
                "Change the password for your account.",
                password(s, p),
            ))
            .child(section(
                p,
                wide,
                "Devices",
                "Every device signed in to your account.",
                devices(s, p),
            ));
    }
    Page::plain(
        p,
        "Settings",
        vec![page_header(p, "Settings", None, Vec::new()), sections],
    )
}

fn section(p: &Palette, wide: bool, title: &str, description: &str, content: El) -> El {
    let heading = col()
        .child(
            text(title)
                .role("heading")
                .font(poster(30.0))
                .color(p.foreground)
                .pt(4.0),
        )
        .child(
            text(description)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .wrap()
                .mt(4.0),
        );
    if wide {
        row()
            .w_full()
            .gap(40.0)
            .child(heading.w(256.0))
            .child(content.grow(1.0).shrink())
    } else {
        col()
            .w_full()
            .gap(12.0)
            .child(heading)
            .child(content.w_full())
    }
}

fn setting(p: &Palette, label: &str, description: &str, control: El) -> El {
    row()
        .w_full()
        .gap(24.0)
        .items_center()
        .justify_between()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(text(label).font(theme::BODY_MEDIUM).color(p.foreground))
                .child(
                    text(description)
                        .font(theme::SMALL)
                        .color(p.muted_foreground)
                        .wrap()
                        .mt(2.0),
                ),
        )
        .child(row().w(240.0).items_center().child(control.grow(1.0)))
}

fn choice<T: Copy + PartialEq + 'static>(
    p: &Palette,
    key: &'static str,
    label: &str,
    options: Vec<(T, String)>,
    chosen: T,
    apply: fn(&mut Settings, T),
) -> El {
    let value = options
        .iter()
        .find(|(option, _)| *option == chosen)
        .map_or_else(String::new, |(_, label)| label.clone());
    select(p, key, label, &value).on_press(move |s: &mut State| {
        let entries = options
            .iter()
            .map(|(option, label)| {
                let option = *option;
                Entry::choice(label.clone(), option == chosen, move |s, _| {
                    s.save_settings(|settings| apply(settings, option));
                })
            })
            .collect();
        s.menu = Some(Menu::new(Anchor::Below(key.to_owned()), entries));
    })
}

fn labels<T: Copy>(options: &[(T, &str)]) -> Vec<(T, String)> {
    options
        .iter()
        .map(|(option, label)| (*option, (*label).to_owned()))
        .collect()
}

fn theme_setting(s: &State, p: &Palette) -> El {
    let options = labels(&[
        (Theme::System, "System"),
        (Theme::Light, "Light"),
        (Theme::Dark, "Dark"),
    ]);
    setting(
        p,
        "Theme",
        "Follow the system or pick a fixed mode.",
        choice(
            p,
            "theme",
            "Theme",
            options,
            s.settings.theme,
            |settings, theme| settings.theme = theme,
        ),
    )
}

fn playback(s: &State, p: &Palette) -> El {
    let gains = labels(&[
        (ReplayGainMode::Auto, "Auto"),
        (ReplayGainMode::Track, "Track"),
        (ReplayGainMode::Album, "Album"),
        (ReplayGainMode::Off, "Off"),
    ]);
    let seconds = s.settings.crossfade_seconds;
    let fade_label = if seconds == 0.0 {
        "Off".to_owned()
    } else {
        format!("{seconds:.1} s")
    };
    let fade = row()
        .gap(12.0)
        .items_center()
        .child(
            slider(
                p,
                "crossfade",
                "Crossfade length",
                seconds / MAX_CROSSFADE_SECONDS,
            )
            .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| {
                tx.instant();
                let at = ((drag.x - 7.0) / (drag.w - 14.0).max(1.0)).clamp(0.0, 1.0);
                let seconds = (at * MAX_CROSSFADE_SECONDS * 2.0).round() / 2.0;
                s.settings.crossfade_seconds = seconds;
                if drag.phase == Phase::Up {
                    s.save_settings(|settings| settings.crossfade_seconds = seconds);
                }
            }),
        )
        .child(
            row().w(48.0).justify_end().child(
                text(fade_label)
                    .font(tabular(theme::SMALL))
                    .color(p.muted_foreground),
            ),
        );
    let mut element = col()
        .gap(SETTING_GAP)
        .child(setting(
            p,
            "ReplayGain",
            "Track or album gain. Auto uses album gain for album queues.",
            choice(
                p,
                "replay-gain",
                "ReplayGain",
                gains,
                s.settings.replay_gain,
                |settings, mode| settings.replay_gain = mode,
            ),
        ))
        .child(setting(
            p,
            "Crossfade",
            "Overlap between tracks. Off plays gaplessly.",
            fade,
        ));
    if s.connection.similar {
        let toggle =
            switch(p, "autoplay", "Autoplay", s.settings.autoplay).on_press(|s: &mut State| {
                s.save_settings(|settings| settings.autoplay = !settings.autoplay);
            });
        element = element.child(setting(
            p,
            "Autoplay",
            "Keep playing similar songs when the queue ends.",
            row().child(toggle),
        ));
    }
    element.child(setting(
        p,
        "Eternal threshold",
        "Branch distance threshold between 0 and 1. Leave empty for auto.",
        field(p, &s.pages.settings.threshold, "eternal-threshold", "Auto")
            .on_edit(|s: &mut State| &mut s.pages.settings.threshold)
            .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
            .on_focus_change(|s: &mut State, focused, _: &mut Tx| {
                if !focused {
                    save_threshold(s);
                }
            }),
    ))
}

fn keyboard(s: &State, p: &Palette) -> El {
    let customize = Button::new("Customize keys")
        .icon(Icon::Command)
        .variant(Variant::Outline)
        .build(p, "customize-keys")
        .on_press(|s: &mut State| s.dialog = Some(Dialog::Shortcuts(Box::default())));
    col()
        .gap(SETTING_GAP)
        .child(setting(
            p,
            "Key profile",
            "Standard uses arrow keys and letters. Vim moves with H, J, K and L.",
            profile_select(s, p),
        ))
        .child(setting(
            p,
            "Shortcuts",
            "Add, remove or reset the keys of a command.",
            customize,
        ))
}

fn save_threshold(s: &mut State) {
    let typed = s.pages.settings.threshold.text.trim();
    let threshold = match typed.parse::<f32>() {
        Ok(value) if (0.0..=1.0).contains(&value) => Some(value),
        _ if typed.is_empty() => None,
        _ => s.settings.eternal_threshold,
    };
    if threshold != s.settings.eternal_threshold {
        s.save_settings(|settings| settings.eternal_threshold = threshold);
    }
    let shown = threshold.map_or_else(String::new, |value| value.to_string());
    s.pages.settings.threshold = TextEdit::new(shown);
}

fn storage(s: &State, p: &Palette) -> El {
    let downloads = &s.downloads;
    let mut description = if downloads.wanted == 0 {
        "Nothing is downloaded. Use Download on a song, an album or a playlist.".to_owned()
    } else {
        format!(
            "{} of {}, {}",
            downloads.ready.len(),
            count(downloads.wanted, "song"),
            bytes(downloads.bytes)
        )
    };
    if let Some(problem) = &downloads.problem {
        description = format!("{description}. {problem}");
    }
    let remove = Button::new("Remove all")
        .icon(Icon::Trash)
        .variant(Variant::Outline)
        .enabled(!downloads.pins.is_empty())
        .build(p, "remove-downloads")
        .on_press(|s: &mut State| s.link().tell(Request::ClearDownloads));
    let sizes = CACHE_SIZES
        .iter()
        .map(|megabytes| (*megabytes, bytes(megabytes * 1024 * 1024)))
        .collect();
    col()
        .gap(SETTING_GAP)
        .child(setting(p, "Downloads", &description, remove))
        .child(setting(
            p,
            "Cache size",
            "The oldest songs are removed when the cache is full.",
            choice(
                p,
                "cache-size",
                "Cache size",
                sizes,
                s.settings.cache_megabytes,
                |settings, megabytes| settings.cache_megabytes = megabytes,
            ),
        ))
}

fn soundcloud(s: &State, p: &Palette) -> El {
    let page = &s.pages.settings;
    let Some(sync) = &page.soundcloud else {
        return centered_spinner(p);
    };
    let Some(profile) = &sync.profile else {
        let mut form = col()
            .max_w(448.0)
            .gap(12.0)
            .child(
                text("Your profile link")
                    .font(theme::BODY_MEDIUM)
                    .color(p.foreground),
            )
            .child(
                field(
                    p,
                    &page.soundcloud_profile,
                    "soundcloud-profile",
                    "soundcloud.com/your-name",
                )
                .on_edit(|s: &mut State| &mut s.pages.settings.soundcloud_profile)
                .on_submit(|s: &mut State, _: &mut Tx| connect_soundcloud(s)),
            );
        if let Some(error) = &page.soundcloud_error {
            form = form.child(alert(p, error));
        }
        return form.child(
            row().child(
                Button::new("Import likes")
                    .enabled(!page.soundcloud_profile.text.trim().is_empty())
                    .build(p, "soundcloud-import")
                    .on_press(|s: &mut State| connect_soundcloud(s)),
            ),
        );
    };
    let imported = usize::try_from(sync.imported).unwrap_or(0);
    let done = format!("{} imported", count(imported, "liked song"));
    let summary = match &sync.error {
        Some(error) => error.clone(),
        None if sync.waiting > 0 => format!("{done}, {} to go", sync.waiting),
        None => format!("{done}. New likes arrive within the hour."),
    };
    let act = |label: &str, icon: Option<Icon>, variant, method, path: &'static str| {
        let mut button = Button::new(label).variant(variant).size(Size::Small);
        if let Some(icon) = icon {
            button = button.icon(icon);
        }
        button
            .build(p, format!("soundcloud-{label}"))
            .on_press(move |s: &mut State| {
                s.link().call(
                    method,
                    path,
                    None,
                    |s: &mut State, result: Result<Value, String>, tx| {
                        if let Err(message) = result {
                            s.toast(message, tx);
                        }
                        fetch_soundcloud(s.link());
                    },
                );
            })
    };
    let head = row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(
                    text(profile.clone())
                        .font(theme::BODY_MEDIUM)
                        .color(p.foreground)
                        .truncate(),
                )
                .child(
                    text(summary)
                        .font(tabular(theme::SMALL))
                        .color(p.muted_foreground)
                        .wrap(),
                ),
        )
        .child(act(
            "Sync now",
            Some(Icon::Refresh),
            Variant::Outline,
            Method::Post,
            "soundcloud/sync",
        ))
        .child(act(
            "Disconnect",
            None,
            Variant::Ghost,
            Method::Delete,
            "soundcloud",
        ));
    let mut element = col().w_full().gap(16.0).child(head);
    if !sync.failed.is_empty() {
        let label = format!("{} couldn't be imported", count(sync.failed.len(), "song"));
        element = element.child(
            row().child(
                Button::new(label)
                    .icon(if page.show_failures {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    })
                    .variant(Variant::Ghost)
                    .size(Size::Small)
                    .build(p, "soundcloud-failures")
                    .on_press(|s: &mut State| {
                        s.pages.settings.show_failures = !s.pages.settings.show_failures;
                    }),
            ),
        );
        if page.show_failures {
            let songs = sync.failed.iter().enumerate().map(|(index, song)| {
                let url = song.url.clone();
                col()
                    .child(
                        row()
                            .key(format!("failure-{index}"))
                            .role("link")
                            .hover_group()
                            .gap(6.0)
                            .items_center()
                            .cursor(Cursor::Pointer)
                            .child(
                                text(song.title.clone())
                                    .font(theme::SMALL)
                                    .color(p.muted_foreground)
                                    .group_color(p.foreground)
                                    .truncate(),
                            )
                            .child(
                                Icon::External
                                    .draw(14.0)
                                    .color(p.muted_foreground)
                                    .group_color(p.foreground),
                            )
                            .on_press(move |s: &mut State, tx: &mut Tx| s.open_link(&url, tx)),
                    )
                    .child(
                        text(song.error.clone())
                            .font(theme::SMALL)
                            .color(p.muted_foreground)
                            .wrap()
                            .max_lines(2),
                    )
            });
            element = element.child(col().w_full().gap(8.0).children(songs));
        }
    }
    element
}

fn connect_soundcloud(s: &mut State) {
    let profile = s.pages.settings.soundcloud_profile.text.trim().to_owned();
    if profile.is_empty() {
        return;
    }
    s.pages.settings.soundcloud_error = None;
    s.link().call(
        Method::Put,
        "soundcloud",
        Some(json!({ "profile": profile })),
        |s: &mut State, result: Result<SoundcloudSync, String>, tx| match result {
            Ok(sync) => {
                s.pages.settings.soundcloud = Some(sync);
                tx.wake_after(std::time::Duration::from_secs(1));
            }
            Err(message) => s.pages.settings.soundcloud_error = Some(message),
        },
    );
}

fn password(s: &State, p: &Palette) -> El {
    let page = &s.pages.settings;
    let label = |content: &str| text(content).font(theme::BODY_MEDIUM).color(p.foreground);
    let ready = !page.current_password.text.is_empty() && !page.new_password.text.is_empty();
    let mut form = col()
        .max_w(448.0)
        .gap(12.0)
        .child(
            col()
                .gap(6.0)
                .child(label("Current password"))
                .child(password_field(
                    s,
                    p,
                    "Current password",
                    &page.current_password,
                    "current-password",
                    |s| Some(&mut s.pages.settings.current_password),
                    change_password,
                )),
        )
        .child(
            col()
                .gap(6.0)
                .child(label("New password"))
                .child(password_field(
                    s,
                    p,
                    "New password",
                    &page.new_password,
                    "new-password",
                    |s| Some(&mut s.pages.settings.new_password),
                    change_password,
                ))
                .child(
                    text("At least 10 characters.")
                        .font(theme::TINY)
                        .color(p.muted_foreground),
                ),
        );
    if let Some(error) = &page.password_error {
        form = form.child(alert(p, error));
    }
    form.child(
        row().child(
            Button::new("Change password")
                .enabled(ready)
                .build(p, "change-password")
                .on_press(|s: &mut State| change_password(s)),
        ),
    )
}

fn change_password(s: &mut State) {
    let page = &mut s.pages.settings;
    page.password_error = None;
    let body = json!({
        "currentPassword": page.current_password.text,
        "newPassword": page.new_password.text,
    });
    s.link().call(
        Method::Post,
        "auth/password",
        Some(body),
        |s: &mut State, result: Result<Value, String>, tx| match result {
            Ok(_) => {
                s.pages.settings.current_password = TextEdit::default();
                s.pages.settings.new_password = TextEdit::default();
                s.toast("Password changed", tx);
            }
            Err(message) => s.pages.settings.password_error = Some(message),
        },
    );
}

fn devices(s: &State, p: &Palette) -> El {
    let Some(devices) = &s.pages.settings.devices else {
        return centered_spinner(p);
    };
    col()
        .w_full()
        .children(devices.iter().map(|device| device_row(p, device)))
}

fn device_row(p: &Palette, device: &Device) -> El {
    let icon = match device.client {
        DeviceClient::Android => Icon::Phone,
        DeviceClient::Desktop => Icon::Laptop,
        DeviceClient::Web => Icon::Monitor,
    };
    let kind = match device.client {
        DeviceClient::Android => "android",
        DeviceClient::Desktop => "desktop",
        DeviceClient::Web => "web",
    };
    let seen = format!("{kind} · Last seen {}", date_time(device.last_seen_at));
    let mut name = row().gap(8.0).items_center().child(
        text(device.name.clone())
            .font(theme::BODY_MEDIUM)
            .color(p.foreground)
            .truncate(),
    );
    if device.current {
        name = name.child(badge(p, "This device"));
    }
    let (id, current) = (device.id, device.current);
    row()
        .w_full()
        .h(ROW)
        .gap(12.0)
        .items_center()
        .child(
            el().size(CONTROL + 4.0, CONTROL + 4.0)
                .center()
                .radius(20.0)
                .fill(p.wash(0.08))
                .child(icon.draw(ICON).color(p.foreground)),
        )
        .child(
            col().grow(1.0).shrink().child(name).child(
                text(seen)
                    .font(theme::SMALL)
                    .color(p.muted_foreground)
                    .truncate(),
            ),
        )
        .child(
            Button::new("Log out")
                .icon(Icon::LogOut)
                .variant(Variant::Outline)
                .size(Size::Small)
                .build(p, format!("log-out-{id}"))
                .on_press(move |s: &mut State| {
                    if current {
                        s.dialog = Some(Dialog::Logout);
                        return;
                    }
                    s.link().call(
                        Method::Delete,
                        format!("auth/devices/{id}"),
                        None,
                        |s: &mut State, result: Result<Value, String>, tx| {
                            s.toast(
                                result.map_or_else(|error| error, |_| "Device logged out".into()),
                                tx,
                            );
                            load_devices(s);
                        },
                    );
                }),
        )
}
