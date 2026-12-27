pub mod dialogs;

use mukke_api::Id;
use mukke_api::auth::GuestPin;
use mukke_api::entities::{User, UserRole};
use mukke_api::library::{ScanError, ScanRequest, ScanStatus, StorageUsage, UserStorage};
use mukke_desktop_core::protocol::Method;
use rune::{El, Tx, col, row, text};
use serde::de::DeserializeOwned;
use serde_json::json;

use super::{AdminTab, Page};
use crate::activity::activity_table;
use crate::format::{bytes, count, now_ms};
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu};
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, ICON, Palette, RADIUS_LARGE, TOPBAR, poster, tabular};
use crate::tracks::date_time;
use crate::widgets::{
    Button, Size, Variant, badge, centered_spinner, empty_state, icon_button, pill, select, spinner,
};
use dialogs::{Form, open_dialog};

const TABS: [(AdminTab, &str, Icon); 3] = [
    (AdminTab::Users, "Users", Icon::Users),
    (AdminTab::GuestPins, "Guest PINs", Icon::Key),
    (AdminTab::LibraryScan, "Library scan", Icon::Library),
];
const LINE: f32 = 72.0;
const FOUR_STATS: f32 = 1024.0;
const STAT_GAP: f32 = 12.0;

type Loaded<T> = Option<Result<T, String>>;

#[derive(Default)]
pub struct Admin {
    users: Loaded<Vec<User>>,
    pins: Loaded<Vec<GuestPin>>,
    pub scan: Loaded<ScanStatus>,
    storage: Option<StorageUsage>,
}

impl Admin {
    fn keep_users(&mut self, change: impl FnOnce(&mut Vec<User>)) {
        if let Some(Ok(users)) = &mut self.users {
            change(users);
            users.sort_by_key(|user| user.username.to_lowercase());
        }
    }

    fn keep_user(&mut self, user: User) {
        self.keep_users(|users| {
            users.retain(|known| known.id != user.id);
            users.push(user);
        });
    }

    fn storage_of(&self, user: Id) -> Option<&UserStorage> {
        let mut users = self.storage.as_ref()?.users.iter();
        users.find(|usage| usage.user_id == user)
    }

    fn forget_user(&mut self, id: Id) {
        self.keep_users(|users| users.retain(|user| user.id != id));
    }
}

pub fn role_name(role: UserRole) -> &'static str {
    match role {
        UserRole::Admin => "Admin",
        UserRole::User => "User",
        UserRole::Guest => "Guest",
    }
}

fn is_last_admin(users: &[User], user: &User) -> bool {
    let admins = users.iter().filter(|user| user.role == UserRole::Admin);
    user.role == UserRole::Admin && admins.count() == 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinStatus {
    Active,
    Expired,
    Revoked,
}

fn pin_status(pin: &GuestPin, now: i64) -> PinStatus {
    if pin.revoked_at.is_some() {
        PinStatus::Revoked
    } else if pin.expires_at.is_some_and(|at| at <= now) {
        PinStatus::Expired
    } else {
        PinStatus::Active
    }
}

fn fetch<T: DeserializeOwned + Send + 'static>(
    s: &State,
    path: &str,
    keep: fn(&mut Admin, Result<T, String>),
) {
    s.link()
        .call(Method::Get, path, None, move |s: &mut State, result, _| {
            keep(&mut s.pages.admin, result);
        });
}

pub fn load(s: &State, tab: AdminTab) {
    if !s.is_admin() {
        return;
    }
    match tab {
        AdminTab::Users => {
            fetch(s, "admin/users", |admin, users| {
                admin.users = Some(users);
                admin.keep_users(|_| {});
            });
            fetch(s, "admin/storage", |admin, storage| {
                admin.storage = storage.ok();
            });
        }
        AdminTab::GuestPins => fetch(s, "admin/guest-pins", |admin, pins| {
            admin.pins = Some(pins);
        }),
        AdminTab::LibraryScan => fetch(s, "admin/scan", |admin, scan| admin.scan = Some(scan)),
    }
}

pub fn view(s: &State, p: &Palette, tab: AdminTab, frame: Frame) -> Page {
    if !s.is_admin() {
        let refusal = empty_state(
            p,
            Some(Icon::Shield),
            "Admins only",
            "This page is only available to administrators.",
            None,
        );
        return Page::plain(p, "Admin", vec![refusal.pt(TOPBAR * 3.0)]);
    }
    let tabs = TABS
        .iter()
        .map(|(value, label, icon)| {
            pill(
                p,
                format!("admin-{label}"),
                label,
                Some(*icon),
                *value == tab,
            )
            .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Admin(*value), tx))
        })
        .collect();
    let content = match tab {
        AdminTab::Users => users(s, p),
        AdminTab::GuestPins => pins(s, p),
        AdminTab::LibraryScan => scan(s, p, frame.width),
    };
    Page::plain(
        p,
        "Admin",
        vec![
            page_header(p, "Admin", None, tabs),
            col().w_full().px(GUTTER).gap(20.0).children(content),
        ],
    )
}

fn heading(p: &Palette, tab: AdminTab, title: El, description: &str, tools: Vec<El>) -> El {
    let refresh = icon_button(
        p,
        "admin-refresh",
        Icon::Refresh.draw(ICON).color(p.foreground),
        "Refresh",
        Variant::Outline,
    )
    .on_press(move |s: &mut State| load(s, tab));
    row()
        .w_full()
        .gap(16.0)
        .items_center()
        .child(
            col().grow(1.0).shrink().child(title).child(
                text(description)
                    .font(theme::SMALL)
                    .color(p.muted_foreground)
                    .wrap(),
            ),
        )
        .child(row().gap(8.0).child(refresh).children(tools))
}

fn heading_text(p: &Palette, title: &str) -> El {
    text(title)
        .role("heading")
        .font(poster(30.0))
        .color(p.foreground)
        .pt(4.0)
}

fn failed(p: &Palette, tab: AdminTab, title: &str, error: &str) -> El {
    let retry = Button::new("Retry")
        .variant(Variant::Outline)
        .build(p, "admin-retry")
        .on_press(move |s: &mut State| load(s, tab));
    empty_state(p, None, title, error, Some(retry))
}

fn line(p: &Palette, name: El, details: Vec<String>, tools: Vec<El>) -> El {
    let details = details.into_iter().map(|detail| {
        text(detail)
            .font(tabular(theme::SMALL))
            .color(p.muted_foreground)
            .truncate()
    });
    row()
        .w_full()
        .min_h(LINE)
        .gap(12.0)
        .items_center()
        .child(col().grow(1.0).shrink().child(name).children(details))
        .children(tools)
}

fn name(p: &Palette, content: &str, mark: Option<El>) -> El {
    row()
        .gap(8.0)
        .items_center()
        .child(
            text(content)
                .font(theme::BODY_STRONG)
                .color(p.foreground)
                .truncate(),
        )
        .children(mark)
}

fn users(s: &State, p: &Palette) -> Vec<El> {
    let (description, content) = match &s.pages.admin.users {
        None => ("Loading accounts".to_owned(), centered_spinner(p)),
        Some(Err(error)) => (
            String::new(),
            failed(p, AdminTab::Users, "Couldn't load users", error),
        ),
        Some(Ok(users)) => (
            users_summary(s, users.len()),
            col()
                .w_full()
                .gap(24.0)
                .children(users.iter().map(|user| user_line(s, p, users, user))),
        ),
    };
    let create = Button::new("New user")
        .icon(Icon::Plus)
        .build(p, "new-user")
        .on_press(|s: &mut State, tx: &mut Tx| open_dialog(s, Form::NewUser(UserRole::User), tx));
    let title = heading_text(p, "Users");
    vec![
        heading(p, AdminTab::Users, title, &description, vec![create]),
        content,
    ]
}

fn users_summary(s: &State, users: usize) -> String {
    let accounts = count(users, "account");
    match &s.pages.admin.storage {
        Some(storage) => format!("{accounts} · {} in the library", size(storage.bytes)),
        None => accounts,
    }
}

fn size(length: i64) -> String {
    bytes(length.try_into().unwrap_or(0))
}

fn user_line(s: &State, p: &Palette, users: &[User], user: &User) -> El {
    let is_own = s
        .account
        .as_ref()
        .is_some_and(|account| account.user.id == user.id);
    let is_last = is_last_admin(users, user);
    let role = role_name(user.role);
    let usage = s.pages.admin.storage_of(user.id);
    let mut details = vec![match usage {
        Some(usage) => format!("{role} · {} used", size(usage.bytes)),
        None => role.to_owned(),
    }];
    if is_last {
        details.push("Last admin. Promote another admin first.".to_owned());
    }
    let key = format!("role-{}", user.id);
    let label = format!("Role for {}", user.username);
    let role = select(p, &key, &label, role_name(user.role)).w(112.0);
    let trash = icon_button(
        p,
        format!("delete-{}", user.id),
        Icon::Trash.draw(ICON).color(p.foreground),
        format!("Delete {}", user.username),
        Variant::Ghost,
    );
    let (role, trash) = if is_last {
        (
            role.disabled(true).opacity(0.64),
            trash.disabled(true).opacity(0.64),
        )
    } else {
        let (changed, deleted) = (user.clone(), user.clone());
        (
            role.on_press(move |s: &mut State| {
                let entries = [UserRole::User, UserRole::Admin].map(|role| {
                    let user = changed.clone();
                    Entry::choice(role_name(role), role == user.role, move |s, _| {
                        change_role(s, &user, role);
                    })
                });
                s.menu = Some(Menu::new(Anchor::Below(key.clone()), entries.into()));
            }),
            trash.on_press(move |s: &mut State, tx: &mut Tx| {
                open_dialog(s, Form::DeleteUser(deleted.clone()), tx);
            }),
        )
    };
    let reset = user.clone();
    let password = Button::new("Reset password")
        .icon(Icon::Key)
        .variant(Variant::Outline)
        .size(Size::Small)
        .build(p, format!("reset-{}", user.id))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            open_dialog(s, Form::ResetPassword(reset.clone()), tx);
        });
    let mark = is_own.then(|| badge(p, "You"));
    let activity = usage.filter(|usage| !usage.activity.is_empty());
    col()
        .w_full()
        .child(line(
            p,
            name(p, &user.username, mark),
            details,
            vec![role, password, trash],
        ))
        .children(activity.map(|usage| activity_table(p, &usage.activity)))
}

fn change_role(s: &State, user: &User, role: UserRole) {
    if user.role == role {
        return;
    }
    s.link().call(
        Method::Patch,
        format!("admin/users/{}", user.id),
        Some(json!({ "role": role })),
        |s: &mut State, saved: Result<User, String>, tx| match saved {
            Ok(user) => {
                let role = role_name(user.role).to_lowercase();
                s.toast(format!("{} is now {role}", user.username), tx);
                s.pages.admin.keep_user(user);
            }
            Err(message) => s.toast(message, tx),
        },
    );
}

fn pins(s: &State, p: &Palette) -> Vec<El> {
    let create = Button::new("New PIN")
        .icon(Icon::Plus)
        .build(p, "new-pin")
        .on_press(|s: &mut State, tx: &mut Tx| open_dialog(s, Form::new_pin(), tx));
    let content = match &s.pages.admin.pins {
        None => centered_spinner(p),
        Some(Err(error)) => failed(p, AdminTab::GuestPins, "Couldn't load guest PINs", error),
        Some(Ok(pins)) if pins.is_empty() => empty_state(
            p,
            Some(Icon::Key),
            "No guest PINs yet",
            "Create a PIN to let a guest listen without an account.",
            None,
        ),
        Some(Ok(pins)) => {
            let now = now_ms();
            col()
                .w_full()
                .children(pins.iter().map(|pin| pin_line(p, pin, now)))
        }
    };
    let title = heading_text(p, "Guest PINs");
    let description = "Temporary access for guests. Revoking a PIN logs out all of its devices.";
    vec![
        heading(p, AdminTab::GuestPins, title, description, vec![create]),
        content,
    ]
}

fn pin_line(p: &Palette, pin: &GuestPin, now: i64) -> El {
    let status = pin_status(pin, now);
    let label = match status {
        PinStatus::Active => "Active",
        PinStatus::Expired => "Expired",
        PinStatus::Revoked => "Revoked",
    };
    let expiry = pin.expires_at.map_or_else(
        || "Never expires".to_owned(),
        |at| format!("Expires {}", date_time(at)),
    );
    let detail = format!("Created {} · {expiry}", date_time(pin.created_at));
    let devices = usize::try_from(pin.active_devices).unwrap_or(0);
    let mut tools = vec![
        row()
            .gap(6.0)
            .items_center()
            .child(Icon::Phone.draw(16.0).color(p.muted_foreground))
            .child(
                text(count(devices, "active device"))
                    .font(tabular(theme::SMALL))
                    .color(p.muted_foreground),
            ),
    ];
    if status != PinStatus::Revoked {
        let revoked = pin.clone();
        tools.push(
            Button::new("Revoke")
                .variant(Variant::Outline)
                .size(Size::Small)
                .build(p, format!("revoke-{}", pin.id))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    open_dialog(s, Form::RevokePin(revoked.clone()), tx);
                }),
        );
    }
    let mark = badge(p, label);
    line(p, name(p, &pin.label, Some(mark)), vec![detail], tools)
}

fn scan(s: &State, p: &Palette, width: f32) -> Vec<El> {
    let status = match &s.pages.admin.scan {
        None => return vec![centered_spinner(p)],
        Some(Err(error)) => {
            let title = "Couldn't load scan status";
            return vec![failed(p, AdminTab::LibraryScan, title, error)];
        }
        Some(Ok(status)) => status,
    };
    let mark = if status.running {
        row()
            .gap(8.0)
            .items_center()
            .child(spinner(16.0, p.tint))
            .child(badge(p, "Running"))
    } else {
        badge(p, "Idle")
    };
    let title = row()
        .gap(8.0)
        .items_center()
        .child(heading_text(p, "Library scan"))
        .child(mark);
    let rescan = Button::new("Rescan")
        .icon(Icon::Play)
        .variant(Variant::Outline)
        .build(p, "rescan")
        .on_press(|s: &mut State| start_scan(s, false));
    let full = Button::new("Full rescan")
        .icon(Icon::Retry)
        .build(p, "full-rescan")
        .on_press(|s: &mut State| start_scan(s, true));
    let at = |time: Option<i64>| time.map_or_else(|| "—".to_owned(), date_time);
    let finished = if status.running {
        "In progress".to_owned()
    } else {
        at(status.finished_at)
    };
    let facts = [
        ("Files seen", status.files_seen.to_string()),
        ("Files changed", status.files_changed.to_string()),
        ("Started", at(status.started_at)),
        ("Finished", finished),
    ];
    let columns = if width >= FOUR_STATS { 4 } else { 2 };
    let rows = facts.chunks(columns).map(|chunk| {
        let cards = chunk.iter().map(|(label, value)| stat(p, label, value));
        row().w_full().gap(STAT_GAP).children(cards)
    });
    let description = "Scan the music folder for new or changed files.";
    vec![
        heading(
            p,
            AdminTab::LibraryScan,
            title,
            description,
            vec![rescan, full],
        ),
        col().w_full().gap(STAT_GAP).children(rows),
        scan_errors(p, &status.errors),
    ]
}

fn stat(p: &Palette, label: &str, value: &str) -> El {
    col()
        .grow(1.0)
        .flex_basis(0.0)
        .padding(16.0)
        .radius(RADIUS_LARGE)
        .fill(p.wash(0.06))
        .child(text(label).font(theme::SMALL).color(p.muted_foreground))
        .child(
            text(value)
                .font(tabular(poster(30.0)))
                .color(p.foreground)
                .truncate()
                .pt(8.0),
        )
}

fn scan_errors(p: &Palette, errors: &[ScanError]) -> El {
    if errors.is_empty() {
        return empty_state(
            p,
            Some(Icon::Scan),
            "No scan errors",
            "Problems found while scanning files appear here.",
            None,
        );
    }
    let rows = errors.iter().map(|error| {
        let path = if error.path.is_empty() {
            "(scan)"
        } else {
            &error.path
        };
        col()
            .w_full()
            .child(
                text(path)
                    .font(theme::SMALL_MEDIUM)
                    .color(p.foreground)
                    .wrap(),
            )
            .child(
                text(error.message.clone())
                    .font(theme::SMALL)
                    .color(p.danger)
                    .wrap(),
            )
    });
    col()
        .w_full()
        .gap(12.0)
        .child(heading_text(p, &count(errors.len(), "scan error")))
        .children(rows)
}

fn start_scan(s: &State, full: bool) {
    s.link().call(
        Method::Post,
        "admin/scan",
        Some(json!(ScanRequest { full: Some(full) })),
        move |s: &mut State, status: Result<ScanStatus, String>, tx| match status {
            Ok(status) => {
                s.pages.admin.scan = Some(Ok(status));
                let started = if full {
                    "Full rescan started"
                } else {
                    "Rescan started"
                };
                s.toast(started, tx);
            }
            Err(message) => s.toast(message, tx),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000_000;

    fn pin(expires_at: Option<i64>, revoked_at: Option<i64>) -> GuestPin {
        GuestPin {
            id: Id::new(),
            label: "Kitchen".to_owned(),
            created_at: NOW,
            expires_at,
            revoked_at,
            active_devices: 0,
        }
    }

    fn user(username: &str, role: UserRole) -> User {
        User {
            id: Id::new(),
            username: username.to_owned(),
            role,
        }
    }

    #[test]
    fn pins_are_active_until_they_expire_or_are_revoked() {
        assert_eq!(pin_status(&pin(None, None), NOW), PinStatus::Active);
        assert_eq!(
            pin_status(&pin(Some(NOW + 1), None), NOW),
            PinStatus::Active
        );
        assert_eq!(pin_status(&pin(Some(NOW), None), NOW), PinStatus::Expired);
        assert_eq!(
            pin_status(&pin(Some(NOW), Some(NOW)), NOW),
            PinStatus::Revoked
        );
    }

    #[test]
    fn only_the_last_admin_is_protected() {
        let (dev, alice) = (user("dev", UserRole::Admin), user("alice", UserRole::User));
        assert!(is_last_admin(&[dev.clone(), alice.clone()], &dev));
        assert!(!is_last_admin(&[dev.clone(), alice.clone()], &alice));
        let bob = user("bob", UserRole::Admin);
        assert!(!is_last_admin(&[dev.clone(), bob], &dev));
    }

    #[test]
    fn changed_users_stay_sorted_and_unique() {
        let zoe = user("Zoe", UserRole::User);
        let mut admin = Admin {
            users: Some(Ok(vec![zoe.clone()])),
            ..Admin::default()
        };
        admin.keep_user(user("alice", UserRole::User));
        admin.keep_user(User {
            role: UserRole::Admin,
            ..zoe
        });
        let users = admin.users.unwrap().unwrap();
        let shown: Vec<_> = users
            .iter()
            .map(|user| (user.username.as_str(), user.role))
            .collect();
        assert_eq!(shown, [("alice", UserRole::User), ("Zoe", UserRole::Admin)]);
    }
}
