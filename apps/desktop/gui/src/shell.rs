use mukke_desktop_core::protocol::Theme;
use rune::{
    Color, Cursor, Cx, Drag, El, PayloadHover, Phase, PointerButton, ScrollSpec, Tx, col, el, row,
    text,
};

use crate::cards::{Item, playlist_artwork};
use crate::commands::{COMMANDS, SEARCH};
use crate::dialogs::Dialog;
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu, with_menu};
use crate::pages::{AdminTab, playlist};
use crate::state::{Daemon, Panel, Route, State};
use crate::theme::{
    self, CONTROL, GUTTER, ICON, Palette, RADIUS, RADIUS_PAGE, TOPBAR, poster, tabular,
};
use crate::tracks::DraggedTracks;
use crate::widgets::{Button, Variant, cover, icon_button, keycap, pill, pressable, spinner};
use crate::{login, now_playing, pages, player_bar};

pub const SEARCH_TRIGGER: &str = "search-trigger";
const GAP: f32 = 8.0;
const RAIL_BELOW: f32 = 1024.0;
const RAIL: f32 = 80.0;
const PANEL_WIDTH: f32 = 384.0;
const SIDEBAR_MIN: f32 = 200.0;
const SIDEBAR_MAX: f32 = 420.0;
const TOAST_WIDTH: f32 = 384.0;
const NARROWEST_PAGE: f32 = 420.0;

#[derive(Clone, Copy)]
pub struct Frame {
    pub width: f32,
    pub height: f32,
}

struct Destination {
    label: &'static str,
    icon: Icon,
    route: Route,
}

const fn destination(label: &'static str, icon: Icon, route: Route) -> Destination {
    Destination { label, icon, route }
}

const MAIN: [Destination; 2] = [
    destination("Home", Icon::Home, Route::Home),
    destination("Add music", Icon::CirclePlus, Route::AddMusic),
];

const LIBRARY: [Destination; 7] = [
    destination("Albums", Icon::Albums, Route::Albums),
    destination("Discover", Icon::Discover, Route::Discover),
    destination("Artists", Icon::Mic, Route::Artists),
    destination("Tracks", Icon::Music, Route::Tracks),
    destination("Playlists", Icon::ListMusic, Route::Playlists),
    destination("Liked", Icon::Heart, Route::Liked),
    destination("History", Icon::History, Route::History),
];

fn is_offered(s: &State, route: Route) -> bool {
    match route {
        Route::Discover => s.connection.similar && !s.is_guest(),
        Route::AddMusic | Route::Playlists | Route::Liked | Route::History => !s.is_guest(),
        _ => true,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = match s.settings.theme {
        Theme::System => cx.system_dark(),
        Theme::Light => false,
        Theme::Dark => true,
    };
    let p = Palette::base(dark);
    cx.focus_ring(2.0, -2.0, p.tint);
    let (width, height) = cx.window_size();
    let root = el()
        .size(width, height)
        .fill(p.sidebar)
        .directional_focus()
        .on_button(|s: &mut State, button: PointerButton, tx: &mut Tx| {
            let goes_back = button == PointerButton::Back;
            if goes_back {
                s.go_back(tx);
            }
            goes_back
        });
    let content = match (&s.daemon, &s.account) {
        (Daemon::Lost(message), _) => lost(&p, message),
        (Daemon::Connecting, _) => el()
            .size(width, height)
            .center()
            .child(spinner(24.0, p.muted_foreground)),
        (Daemon::Ready, None) => login::view(s, &p, width, height),
        (Daemon::Ready, Some(_)) => signed_in(s, &p, width, height),
    };
    let mut root = root.child(content);
    if let Some(percent) = s.connection.first_sync {
        root = root.child(
            el().role("progressbar")
                .label("Syncing library")
                .absolute(0.0, 0.0)
                .h(4.0)
                .w_frac(f32::from(percent.max(5)) / 100.0)
                .fill(p.primary),
        );
    }
    if let Some(palette) = &s.palette {
        root = root.child(palette.view(s, &p, width, height));
    }
    if let Some(dialog) = &s.dialog {
        root = root.child(dialog.view(s, &p, height));
    }
    if let Some(menu) = &s.menu {
        root = root.child(menu.view(&p));
    }
    root.child(toasts(s, &p))
}

fn lost(p: &Palette, message: &str) -> El {
    col()
        .w_full()
        .h_full()
        .center()
        .gap(12.0)
        .child(
            text("The player isn't running")
                .font(poster(30.0))
                .color(p.foreground),
        )
        .child(text(message).font(theme::SMALL).color(p.muted_foreground))
}

fn signed_in(s: &State, p: &Palette, width: f32, height: f32) -> El {
    if s.now_playing_open {
        return now_playing::view(s, p.dark, width, height);
    }
    let bar_height = player_bar::HEIGHT;
    let rail = width < RAIL_BELOW;
    let navigation = if rail {
        RAIL
    } else if s.settings.sidebar_collapsed {
        0.0
    } else {
        s.settings.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
    };
    let lead = if navigation > 0.0 {
        navigation + GAP
    } else {
        GAP
    };
    let free = width - lead - GAP;
    let panel = s.panel.map(|panel| {
        let beside = PANEL_WIDTH.min(width * 0.42);
        let fits = free - beside - GAP >= NARROWEST_PAGE;
        (panel, if fits { beside } else { free })
    });
    let covers_page = panel.is_some_and(|(_, width)| width >= free);
    let trail = panel.map_or(0.0, |(_, width)| width + GAP);
    let frame = Frame {
        width: width - lead - trail - GAP,
        height: height - bar_height - GAP * 3.0,
    };
    let mut body = row().w_full().h(frame.height).mt(GAP);
    if rail {
        body = body.child(navigation_rail(s, p));
        body = body.child(el().w(GAP));
    } else if navigation > 0.0 {
        body = body.child(sidebar(s, p, navigation));
        body = body.child(resize_handle(p, navigation));
    } else {
        body = body.child(el().w(GAP));
    }
    if !covers_page {
        body = body.child(
            el().key("page-frame")
                .size(frame.width, frame.height)
                .clip_rounded(RADIUS_PAGE)
                .fill(p.background)
                .child(pages::view(s, p, frame))
                .child(topbar(s, p, frame.width, rail)),
        );
    }
    if let Some((panel, width)) = panel {
        if !covers_page {
            body = body.child(el().w(GAP));
        }
        body = body.child(side_panel(s, p, panel, width, frame.height));
    }
    col().size(width, height).child(body).child(
        player_bar::view(s, p.dark, width - GAP * 2.0)
            .mx(GAP)
            .mt(GAP),
    )
}

fn logo(p: &Palette) -> El {
    el().px(8.0)
        .pt(6.0)
        .pb(4.0)
        .fill(p.primary)
        .child(text("mukke").font(poster(24.0)).color(p.primary_foreground))
}

fn sidebar(s: &State, p: &Palette, width: f32) -> El {
    let links = |list: &'static [Destination]| {
        col().w_full().gap(2.0).children(
            list.iter()
                .filter(|item| is_offered(s, item.route))
                .map(|item| sidebar_link(s, p, item)),
        )
    };
    let mut content = col()
        .w_full()
        .gap(24.0)
        .px(8.0)
        .pt(8.0)
        .pb(16.0)
        .child(links(&MAIN))
        .child(links(&LIBRARY));
    if !s.is_guest() {
        content = content.child(sidebar_playlists(s, p));
    }
    col()
        .key("sidebar")
        .w(width)
        .h_full()
        .child(
            row()
                .h(TOPBAR)
                .px(16.0)
                .pt(4.0)
                .items_center()
                .child(logo(p)),
        )
        .child(
            col()
                .key("sidebar-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        )
        .child(account_row(s, p, true))
}

fn is_open(s: &State, route: Route) -> bool {
    s.route == route
        || matches!(
            (s.route, route),
            (Route::Album(_), Route::Albums)
                | (Route::Artist(_), Route::Artists)
                | (Route::Playlist(_), Route::Playlists)
        )
}

fn destination_icon(s: &State, p: &Palette, item: &Destination, ink: Color) -> El {
    let icon = item.icon.draw(ICON).color(ink).group_color(p.foreground);
    let active = match item.route {
        Route::AddMusic => s.ingest.active_jobs(),
        _ => 0,
    };
    let count = (active > 0).then(|| {
        row()
            .h(16.0)
            .min_w(16.0)
            .px(4.0)
            .center()
            .radius(8.0)
            .fill(p.like)
            .absolute(ICON - 8.0, -6.0)
            .child(
                text(active.min(99).to_string())
                    .font(tabular(theme::BADGE))
                    .color(p.background),
            )
    });
    el().size(ICON, ICON).child(icon).children(count)
}

fn highlight(link: El, p: &Palette, current: bool) -> El {
    let (rest, hovered) = if current { (0.1, 0.1) } else { (0.0, 0.07) };
    link.fill(p.wash(rest)).hover_fill(p.wash(hovered))
}

fn sidebar_link(s: &State, p: &Palette, item: &'static Destination) -> El {
    let current = is_open(s, item.route);
    let ink = if current {
        p.foreground
    } else {
        p.muted_foreground
    };
    let element = row()
        .key(format!("nav-{}", item.label))
        .role("link")
        .label(item.label)
        .a11y_selected(current)
        .hover_group()
        .h(CONTROL)
        .w_full()
        .px(12.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS);
    pressable(highlight(element, p, current), true)
        .child(destination_icon(s, p, item, ink))
        .child(
            text(item.label)
                .font(theme::SMALL_STRONG)
                .color(ink)
                .group_color(p.foreground)
                .truncate(),
        )
        .on_press(|s: &mut State, tx: &mut Tx| s.open(item.route, tx))
}

fn sidebar_playlists(s: &State, p: &Palette) -> El {
    let header = row()
        .h(CONTROL)
        .pl(12.0)
        .items_center()
        .justify_between()
        .child(
            text("Playlists")
                .font(theme::SMALL_STRONG)
                .color(p.foreground),
        )
        .child(
            icon_button(
                p,
                "sidebar-new-playlist",
                Icon::Plus.draw(ICON).color(p.muted_foreground),
                "New playlist",
                Variant::Ghost,
            )
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.dialog = Some(Dialog::new_playlist(Vec::new(), tx));
            }),
        );
    let rows = s.library.playlists().into_iter().map(|item| {
        let id = item.id;
        let current = s.route == Route::Playlist(id);
        let over = s.pages.drop_target == Some(id);
        let ink = match (over, current) {
            (true, _) => p.primary_foreground,
            (_, true) => p.foreground,
            _ => p.muted_foreground,
        };
        let element = row()
            .key(format!("sidebar-playlist-{id}"))
            .role("link")
            .label(item.name.clone())
            .hover_group()
            .h(48.0)
            .w_full()
            .px(12.0)
            .gap(12.0)
            .items_center()
            .radius(RADIUS);
        let element = if over {
            element.fill(p.primary)
        } else {
            highlight(element, p, current)
        };
        let element = pressable(element, true)
            .child(cover(s, p, playlist_artwork(s, id), &item.name, 36.0))
            .child(
                text(item.name.clone())
                    .font(theme::SMALL_MEDIUM)
                    .color(ink)
                    .group_color(if over { ink } else { p.foreground })
                    .truncate()
                    .grow(1.0),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Playlist(id), tx))
            .on_payload_hover(move |s: &mut State, hover: &PayloadHover, _: &mut Tx| {
                s.pages.hover_playlist(id, hover);
            })
            .on_payload_drop_as(move |s: &mut State, dragged: &DraggedTracks, _, _| {
                s.pages.drop_target = None;
                playlist::add_tracks(s, id, dragged.0.clone());
            });
        with_menu(element, move |s| Item::Playlist(id).entries(s))
    });
    col().w_full().child(header).children(rows)
}

fn account_row(s: &State, p: &Palette, wide: bool) -> El {
    let name = s
        .account
        .as_ref()
        .map_or("", |account| account.user.name.as_str());
    let avatar = el()
        .size(32.0, 32.0)
        .center()
        .radius(16.0)
        .fill(p.primary)
        .child(
            text(name.chars().take(1).collect::<String>().to_uppercase())
                .font(poster(18.0))
                .color(p.primary_foreground)
                .pt(2.0),
        );
    let mut element = row()
        .key("account")
        .role("button")
        .label("Account")
        .h(48.0)
        .px(14.0)
        .gap(10.0)
        .items_center()
        .radius(RADIUS)
        .hover_fill(p.wash(0.07))
        .child(avatar);
    if wide {
        element = element.child(
            text(name)
                .font(theme::SMALL_STRONG)
                .color(p.foreground)
                .truncate()
                .grow(1.0),
        );
        if !s.connection.online {
            element = element.child(text("Offline").font(theme::TINY).color(p.muted_foreground));
        }
    }
    pressable(element, true).on_press(|s: &mut State| {
        let theme = |label: &str, value: Theme, now: Theme| {
            Entry::choice(label, value == now, move |s, _| {
                s.save_settings(|settings| settings.theme = value);
            })
        };
        let now = s.settings.theme;
        let mut entries = vec![Entry::new(Icon::Settings, "Settings", |s, tx| {
            s.open(Route::Settings, tx);
        })];
        if s.is_admin() {
            entries.push(Entry::new(Icon::Shield, "Admin", |s, tx| {
                s.open(Route::Admin(AdminTab::Users), tx);
            }));
        }
        entries.extend([
            Entry::new(Icon::Command, "Keyboard shortcuts", |s, _| {
                s.dialog = Some(Dialog::Shortcuts(Box::default()));
            }),
            Entry::Separator,
            Entry::Label("Theme".to_owned()),
            theme("System", Theme::System, now),
            theme("Light", Theme::Light, now),
            theme("Dark", Theme::Dark, now),
            Entry::Separator,
            Entry::new(Icon::LogOut, "Log out", |s, _| {
                s.dialog = Some(Dialog::Logout);
            }),
        ]);
        s.menu = Some(Menu::new(Anchor::Above("account".to_owned()), entries));
    })
}

fn navigation_rail(s: &State, p: &Palette) -> El {
    let links = MAIN
        .iter()
        .chain(&LIBRARY)
        .filter(|item| is_offered(s, item.route))
        .map(|item| {
            let current = is_open(s, item.route);
            let ink = if current {
                p.foreground
            } else {
                p.muted_foreground
            };
            let element = col()
                .key(format!("rail-{}", item.label))
                .role("link")
                .label(item.label)
                .hover_group()
                .w_full()
                .py(8.0)
                .gap(4.0)
                .items_center()
                .radius(12.0);
            pressable(highlight(element, p, current), true)
                .child(destination_icon(s, p, item, ink))
                .child(
                    text(item.label)
                        .font(rune::tok::TextStyle {
                            size: 11.0,
                            ..theme::TINY_STRONG
                        })
                        .color(ink)
                        .group_color(p.foreground)
                        .truncate(),
                )
                .on_press(|s: &mut State, tx: &mut Tx| s.open(item.route, tx))
        });
    col()
        .key("rail")
        .w(RAIL)
        .h_full()
        .pl(8.0)
        .pr(4.0)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .child(el().w_full().center().child(account_row(s, p, false)))
        .children(links)
}

fn resize_handle(p: &Palette, width: f32) -> El {
    el().key("sidebar-resize")
        .role("separator")
        .label("Resize sidebar")
        .w(GAP)
        .h_full()
        .py(8.0)
        .cursor(Cursor::ResizeColumn)
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            if drag.phase == Phase::Down {
                drag.data = width;
            }
            let width = (drag.data + drag.dx).clamp(SIDEBAR_MIN, SIDEBAR_MAX);
            s.settings.sidebar_width = width;
            tx.instant();
            if drag.phase == Phase::Up {
                s.save_settings(|settings| settings.sidebar_width = width);
            }
        })
        .child(
            el().size(GAP, 0.0)
                .grow(1.0)
                .radius(GAP / 2.0)
                .hover_fill(p.wash(0.15)),
        )
}

fn topbar(s: &State, p: &Palette, width: f32, rail: bool) -> El {
    let mut bar = row()
        .w(width)
        .h(TOPBAR)
        .absolute(0.0, 0.0)
        .px(12.0)
        .gap(8.0)
        .items_center();
    if s.settings.sidebar_collapsed && !rail {
        bar = bar.child(
            icon_button(
                p,
                "show-sidebar",
                Icon::PanelLeft.draw(ICON).color(p.foreground),
                "Show sidebar",
                Variant::Outline,
            )
            .on_press(|s: &mut State| {
                s.save_settings(|settings| settings.sidebar_collapsed = false);
            }),
        );
    }
    if s.can_go_back() {
        bar = bar.child(
            icon_button(
                p,
                "back",
                Icon::ArrowLeft.draw(ICON).color(p.foreground),
                "Back",
                Variant::Outline,
            )
            .on_press(|s: &mut State, tx: &mut Tx| s.go_back(tx)),
        );
    }
    let hint = COMMANDS
        .iter()
        .find(|command| command.title == SEARCH)
        .and_then(|command| s.keymap.label(command));
    let search = row()
        .key(SEARCH_TRIGGER)
        .role("button")
        .label("Open search")
        .h(CONTROL)
        .w(240.0)
        .px(16.0)
        .gap(10.0)
        .items_center()
        .radius(CONTROL / 2.0)
        .fill(p.muted)
        .hover_fill(p.accent);
    bar.child(el().grow(1.0)).child(
        pressable(search, true)
            .child(Icon::Search.draw(16.0).color(p.muted_foreground))
            .child(
                text("Search")
                    .font(theme::SMALL_MEDIUM)
                    .color(p.muted_foreground)
                    .grow(1.0),
            )
            .children(hint.map(|hint| keycap(p, &hint)))
            .on_press(|s: &mut State, tx: &mut Tx| s.open_palette(tx)),
    )
}

pub fn page_title_bar(s: &State, p: &Palette, title: &str) -> El {
    row()
        .w_full()
        .h(TOPBAR)
        .absolute(0.0, 0.0)
        .pl(64.0)
        .pr(270.0)
        .items_center()
        .fill(p.background)
        .live_opacity(&s.pages.title_opacity)
        .child(
            text(title)
                .font(poster(24.0))
                .color(p.foreground)
                .truncate()
                .pt(2.0),
        )
}

pub fn page_header(p: &Palette, title: &str, meta: Option<String>, tools: Vec<El>) -> El {
    let mut heading = col().shrink().child(
        text(title)
            .role("heading")
            .font(poster(72.0))
            .color(p.foreground),
    );
    if let Some(meta) = meta {
        heading = heading.child(
            text(meta)
                .font(theme::tabular(theme::SMALL))
                .color(p.muted_foreground)
                .mt(6.0),
        );
    }
    row()
        .w_full()
        .px(GUTTER)
        .pt(TOPBAR + 8.0)
        .pb(20.0)
        .gap(24.0)
        .flex_wrap()
        .items_end()
        .justify_between()
        .child(heading)
        .child(row().gap(8.0).items_center().children(tools))
}

fn side_panel(s: &State, p: &Palette, panel: Panel, width: f32, height: f32) -> El {
    let tabs = [
        (Panel::Queue, "Queue"),
        (Panel::Lyrics, "Lyrics"),
        (Panel::Similar, "Similar"),
        (Panel::BeatMap, "Beat map"),
    ];
    let tabs = tabs
        .into_iter()
        .filter(|(tab, _)| *tab != Panel::Similar || s.connection.similar)
        .map(|(tab, label)| {
            pill(p, format!("panel-{label}"), label, None, tab == panel)
                .on_press(move |s: &mut State| s.show_panel(tab))
        });
    col()
        .key("side-panel")
        .size(width, height)
        .clip_rounded(RADIUS_PAGE)
        .fill(p.background)
        .child(
            row()
                .w_full()
                .padding(12.0)
                .pb(8.0)
                .gap(4.0)
                .items_center()
                .child(
                    row()
                        .key("panel-tabs")
                        .grow(1.0)
                        .shrink()
                        .scroll_x()
                        .child(row().gap(6.0).children(tabs)),
                )
                .child(
                    icon_button(
                        p,
                        "close-panel",
                        Icon::Close.draw(ICON).color(p.foreground),
                        "Close side panel",
                        Variant::Ghost,
                    )
                    .on_press(|s: &mut State| s.panel = None),
                ),
        )
        .child(el().w_full().grow(1.0).min_h(0.0).child(now_playing::panel(
            s,
            p,
            panel,
            width,
            height - 56.0,
        )))
}

fn toasts(s: &State, p: &Palette) -> El {
    col()
        .pin(None, None, Some(16.0), Some(player_bar::HEIGHT + 20.0))
        .gap(8.0)
        .items_end()
        .children(s.toasts.iter().map(|toast| {
            let id = toast.id;
            row()
                .key(format!("toast-{id}"))
                .role("status")
                .w(TOAST_WIDTH)
                .pl(16.0)
                .padding(6.0)
                .pl(16.0)
                .gap(8.0)
                .items_center()
                .radius(RADIUS_PAGE - 4.0)
                .fill(p.foreground)
                .child(
                    text(toast.message.clone())
                        .font(theme::SMALL_STRONG)
                        .color(p.background)
                        .wrap()
                        .grow(1.0)
                        .py(6.0),
                )
                .child(
                    icon_button(
                        p,
                        format!("toast-close-{id}"),
                        Icon::Close.draw(16.0).color(p.background),
                        "Dismiss",
                        Variant::Ghost,
                    )
                    .on_press(move |s: &mut State| s.toasts.retain(|toast| toast.id != id)),
                )
        }))
}

pub fn not_found(p: &Palette, title: &str, back: Route, label: &str) -> El {
    crate::widgets::empty_state(
        p,
        Some(Icon::SearchEmpty),
        title,
        "It may have been removed from the library.",
        Some(
            Button::new(label)
                .build(p, "not-found-back")
                .on_press(move |s: &mut State, tx: &mut Tx| s.open(back, tx)),
        ),
    )
    .pt(TOPBAR * 3.0)
}
