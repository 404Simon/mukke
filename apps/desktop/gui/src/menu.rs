use std::rc::Rc;

use rune::{Align, Cursor, El, KeyEvent, PointerEvent, ScrollSpec, Side, Tx, col, el, row, text};

use crate::icons::Icon;
use crate::state::State;
use crate::theme::{self, CONTROL, ICON, Palette, RADIUS};
use crate::widgets::popover;

type Run = Rc<dyn Fn(&mut State, &mut Tx)>;
pub type Entries = Box<dyn Fn(&State) -> Vec<Entry>>;

#[derive(Clone)]
pub enum Entry {
    Item {
        icon: Option<Icon>,
        label: String,
        checked: bool,
        danger: bool,
        enabled: bool,
        run: Run,
    },
    Submenu {
        icon: Icon,
        label: String,
        entries: Vec<Entry>,
    },
    Label(String),
    Separator,
}

impl Entry {
    pub fn new(
        icon: impl Into<Option<Icon>>,
        label: impl Into<String>,
        run: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> Self {
        Self::Item {
            icon: icon.into(),
            label: label.into(),
            checked: false,
            danger: false,
            enabled: true,
            run: Rc::new(run),
        }
    }

    pub fn choice(
        label: impl Into<String>,
        chosen: bool,
        run: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> Self {
        Self::new(None, label, run).checked(chosen)
    }

    pub fn checked(mut self, on: bool) -> Self {
        if let Self::Item { checked, .. } = &mut self {
            *checked = on;
        }
        self
    }

    pub fn danger(mut self) -> Self {
        if let Self::Item { danger, .. } = &mut self {
            *danger = true;
        }
        self
    }

    fn named(self, wanted: &[&str]) -> Option<Run> {
        match self {
            Self::Item {
                label,
                enabled: true,
                run,
                ..
            } if wanted.contains(&label.as_str()) => Some(run),
            _ => None,
        }
    }

    pub fn enabled(mut self, on: bool) -> Self {
        if let Self::Item { enabled, .. } = &mut self {
            *enabled = on;
        }
        self
    }
}

pub enum Anchor {
    Point(f32, f32),
    Below(String),
    Above(String),
}

pub struct Menu {
    anchor: Anchor,
    entries: Vec<Entry>,
    open_submenu: Option<usize>,
}

impl Menu {
    pub fn new(anchor: Anchor, entries: Vec<Entry>) -> Self {
        Self {
            anchor,
            entries,
            open_submenu: None,
        }
    }

    pub fn view(&self, p: &Palette) -> El {
        let mut list = entries(p, &self.entries, "menu", self.open_submenu)
            .modal(true, |s: &mut State| s.menu = None);
        if let Some(index) = self.open_submenu
            && let Some(Entry::Submenu { entries: inner, .. }) = self.entries.get(index)
        {
            list = list.child(entries(p, inner, "submenu", None).anchored_fit(
                format!("menu-{index}"),
                Side::Right,
                Align::Start,
                2.0,
            ));
        }
        match &self.anchor {
            Anchor::Point(x, y) => {
                list.anchored_rect_fit([*x, *y, 0.0, 0.0], Side::Bottom, Align::Start, 2.0)
            }
            Anchor::Below(key) => list.anchored_fit(key, Side::Bottom, Align::End, 4.0),
            Anchor::Above(key) => list.anchored_fit(key, Side::Top, Align::End, 8.0),
        }
    }
}

pub fn with_menu(element: El, entries: impl Fn(&State) -> Vec<Entry> + 'static) -> El {
    let entries = Rc::new(entries);
    let for_keys = Rc::clone(&entries);
    element
        .on_secondary_press_local(move |s: &mut State, at: PointerEvent, _: &mut Tx| {
            let entries = entries(s);
            s.menu = Some(Menu::new(Anchor::Point(at.window_x, at.window_y), entries));
        })
        .on_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            let Some(wanted) = s.keymap.entries(event) else {
                return false;
            };
            let found = for_keys(s)
                .into_iter()
                .find_map(|entry| entry.named(wanted));
            if let Some(run) = &found {
                run(s, tx);
            }
            found.is_some()
        })
}

fn entries(p: &Palette, list: &[Entry], prefix: &str, open: Option<usize>) -> El {
    let rows = list.iter().enumerate().map(|(index, entry)| {
        let key = format!("{prefix}-{index}");
        match entry {
            Entry::Separator => el()
                .w_full()
                .py(6.0)
                .px(4.0)
                .child(el().h(1.0).w_full().fill(p.wash(0.1))),
            Entry::Label(label) => el().px(8.0).py(6.0).child(
                text(label.clone())
                    .font(theme::TINY)
                    .color(p.muted_foreground),
            ),
            Entry::Submenu { icon, label, .. } => line(p, &key, Some(*icon), label, p.foreground)
                .fill(if open == Some(index) {
                    p.accent
                } else {
                    p.accent.alpha(0.0)
                })
                .child(Icon::ChevronRight.draw(16.0).color(p.muted_foreground))
                .on_hover(move |s: &mut State| open_submenu(s, Some(index)))
                .on_press(move |s: &mut State| open_submenu(s, Some(index))),
            Entry::Item {
                icon,
                label,
                checked,
                danger,
                enabled,
                run,
            } => {
                let ink = if *danger { p.danger } else { p.foreground };
                let mut item = line(p, &key, *icon, label, ink);
                if *checked {
                    item = item.child(Icon::Check.draw(16.0).color(p.foreground));
                }
                if !enabled {
                    return item.disabled(true).opacity(0.64);
                }
                if prefix == "menu" && open.is_some() {
                    item = item.on_hover(|s: &mut State| open_submenu(s, None));
                }
                let run = Rc::clone(run);
                item.on_press(move |s: &mut State, tx: &mut Tx| {
                    s.menu = None;
                    run(s, tx);
                })
            }
        }
    });
    popover(p)
        .key(prefix)
        .role("menu")
        .directional_focus()
        .min_w(208.0)
        .max_w(320.0)
        .child(
            col()
                .key(format!("{prefix}-scroll"))
                .w_full()
                .max_h(420.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        )
}

fn open_submenu(s: &mut State, index: Option<usize>) {
    if let Some(menu) = &mut s.menu {
        menu.open_submenu = index;
    }
}

fn line(p: &Palette, key: &str, icon: Option<Icon>, label: &str, ink: rune::Color) -> El {
    let mut element = row()
        .key(key)
        .role("menuitem")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(CONTROL)
        .w_full()
        .px(10.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS)
        .hover_fill(p.accent)
        .focus_fill(p.accent);
    if let Some(icon) = icon {
        element = element.child(icon.draw(ICON).color(ink));
    }
    element.child(
        text(label)
            .font(theme::SMALL)
            .color(ink)
            .truncate()
            .grow(1.0),
    )
}
