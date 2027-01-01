use std::rc::Rc;

use mukke_api::auth::{CreateGuestPin, CreateUser, CreatedGuestPin, GuestPin};
use mukke_api::entities::{User, UserRole};
use mukke_desktop_core::protocol::Method;
use qrcodegen::{QrCode, QrCodeEcc};
use rune::tok::TextStyle;
use rune::{Align, Color, El, Shape, TextEdit, Tx, col, el, text};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::role_name;
use crate::dialogs::{Dialog, buttons, description, title};
use crate::format::now_ms;
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu};
use crate::state::State;
use crate::theme::{self, Palette, RADIUS_SMALL};
use crate::widgets::{Button, Variant, alert, field, password_field, select};

const DAY_MS: i64 = 86_400_000;
const A_WEEK: Expiry = ("7 days", Some(7));
const EXPIRIES: [Expiry; 4] = [
    ("1 day", Some(1)),
    A_WEEK,
    ("30 days", Some(30)),
    ("Never", None),
];
const NAME: &str = "admin-dialog-name";
const PASSWORD: &str = "admin-dialog-password";
const QR_MODULE: f32 = 5.0;
const QR_BORDER: f32 = 2.0;

type Expiry = (&'static str, Option<i64>);

pub enum Form {
    NewUser(UserRole),
    ResetPassword(User),
    DeleteUser(User),
    NewPin {
        expiry: Expiry,
    },
    PinCreated {
        pin: CreatedGuestPin,
        url: String,
        code: Option<Rc<QrCode>>,
    },
    RevokePin(GuestPin),
}

impl Form {
    pub fn new_pin() -> Self {
        Self::NewPin { expiry: A_WEEK }
    }

    fn pin_created(pin: CreatedGuestPin, server: &str) -> Self {
        let url = format!("{server}guest?pin={}", pin.pin);
        let code = QrCode::encode_text(&url, QrCodeEcc::Medium).ok();
        Self::PinCreated {
            pin,
            url,
            code: code.map(Rc::new),
        }
    }
}

pub struct AdminDialog {
    form: Form,
    name: TextEdit,
    password: TextEdit,
    busy: bool,
    error: Option<String>,
}

pub fn open_dialog(s: &mut State, form: Form, tx: &mut Tx) {
    match form {
        Form::NewUser(_) | Form::NewPin { .. } => tx.focus_when_shown(NAME, false),
        Form::ResetPassword(_) => tx.focus_when_shown(PASSWORD, false),
        _ => {}
    }
    s.revealed = None;
    s.dialog = Some(Dialog::Admin(Box::new(AdminDialog {
        form,
        name: TextEdit::default(),
        password: TextEdit::default(),
        busy: false,
        error: None,
    })));
}

fn opened(s: &mut State) -> Option<&mut AdminDialog> {
    match &mut s.dialog {
        Some(Dialog::Admin(dialog)) => Some(dialog),
        _ => None,
    }
}

fn labelled(p: &Palette, label: &str, input: El) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(text(label).font(theme::SMALL_MEDIUM).color(p.foreground))
        .child(input)
}

fn role_select(p: &Palette, chosen: UserRole) -> El {
    const KEY: &str = "new-user-role";
    let input = select(p, KEY, "Role", role_name(chosen)).on_press(move |s: &mut State| {
        let entries = [UserRole::User, UserRole::Admin].map(|value| {
            Entry::choice(role_name(value), value == chosen, move |s, _| {
                if let Some(dialog) = opened(s) {
                    dialog.form = Form::NewUser(value);
                }
            })
        });
        s.menu = Some(Menu::new(Anchor::Below(KEY.to_owned()), entries.into()));
    });
    labelled(p, "Role", input)
}

fn expiry_select(p: &Palette, chosen: Expiry) -> El {
    const KEY: &str = "new-pin-expiry";
    let input = select(p, KEY, "Expiry", chosen.0).on_press(move |s: &mut State| {
        let entries = EXPIRIES.into_iter().map(|expiry| {
            Entry::choice(expiry.0, expiry == chosen, move |s, _| {
                if let Some(dialog) = opened(s) {
                    dialog.form = Form::NewPin { expiry };
                }
            })
        });
        s.menu = Some(Menu::new(Anchor::Below(KEY.to_owned()), entries.collect()));
    });
    labelled(p, "Expiry", input)
}

impl AdminDialog {
    fn is_ready(&self) -> bool {
        let has_name = !self.name.text.trim().is_empty();
        let has_password = !self.password.text.is_empty();
        match self.form {
            Form::NewUser(_) => has_name && has_password,
            Form::ResetPassword(_) => has_password,
            Form::NewPin { .. } => has_name,
            Form::DeleteUser(_) | Form::PinCreated { .. } | Form::RevokePin(_) => true,
        }
    }

    fn name_input(&self, p: &Palette, label: &str, placeholder: &str) -> El {
        let input = field(p, &self.name, NAME, placeholder)
            .label(label)
            .on_edit_opt(|s: &mut State| Some(&mut opened(s)?.name))
            .on_submit(|s: &mut State, _: &mut Tx| submit(s));
        labelled(p, label, input)
    }

    fn password_input(&self, s: &State, p: &Palette, label: &str) -> El {
        let input = password_field(
            s,
            p,
            label,
            &self.password,
            PASSWORD,
            |s| Some(&mut opened(s)?.password),
            submit,
        );
        labelled(p, label, input).child(
            text("At least 10 characters.")
                .font(theme::TINY)
                .color(p.muted_foreground),
        )
    }

    pub fn view(&self, s: &State, p: &Palette) -> El {
        let (heading, details, fields, confirm) = match &self.form {
            Form::PinCreated { pin, url, code } => return pin_created(p, pin, url, code.as_ref()),
            Form::NewUser(role) => (
                "New user",
                "Create an account that can sign in to mukke.".to_owned(),
                vec![
                    self.name_input(p, "Username", ""),
                    self.password_input(s, p, "Password"),
                    role_select(p, *role),
                ],
                Button::new("Create user"),
            ),
            Form::ResetPassword(user) => (
                "Reset password",
                format!("Set a new password for {}.", user.username),
                vec![self.password_input(s, p, "New password")],
                Button::new("Reset password"),
            ),
            Form::DeleteUser(user) => (
                "Delete user?",
                format!(
                    "The playlists, likes and history of {} will be removed.",
                    user.username
                ),
                Vec::new(),
                Button::new("Delete").variant(Variant::Danger),
            ),
            Form::NewPin { expiry } => (
                "New guest PIN",
                "Guests can browse and play without changing anything.".to_owned(),
                vec![
                    self.name_input(p, "Label", "Kitchen tablet"),
                    expiry_select(p, *expiry),
                ],
                Button::new("Create PIN"),
            ),
            Form::RevokePin(pin) => (
                "Revoke guest PIN?",
                format!("Every guest device using {} is logged out.", pin.label),
                Vec::new(),
                Button::new("Revoke PIN").variant(Variant::Danger),
            ),
        };
        let confirm = confirm
            .busy(self.busy)
            .enabled(self.is_ready())
            .build(p, "admin-confirm")
            .on_press(|s: &mut State| submit(s));
        let error = self.error.as_ref().map(|error| alert(p, error));
        col()
            .w_full()
            .child(title(p, heading))
            .child(description(p, details).mt(8.0))
            .child(
                col()
                    .w_full()
                    .gap(12.0)
                    .mt(12.0)
                    .children(fields)
                    .children(error),
            )
            .child(buttons(p, confirm))
    }
}

fn pin_created(p: &Palette, pin: &CreatedGuestPin, url: &str, code: Option<&Rc<QrCode>>) -> El {
    let digits = pin.pin.clone();
    let copy = Button::new("Copy PIN")
        .icon(Icon::Copy)
        .variant(Variant::Outline)
        .build(p, "copy-pin")
        .on_press(move |_: &mut State, tx: &mut Tx| {
            tx.copy_then(digits.clone(), |s: &mut State, copied, tx| {
                let message = match copied {
                    Ok(()) => "PIN copied",
                    Err(_) => "Couldn't copy the PIN",
                };
                s.toast(message, tx);
            });
        });
    let done = Button::new("Done")
        .build(p, "pin-done")
        .on_press(|s: &mut State| s.dialog = None);
    let style = TextStyle {
        size: 28.0,
        line_height: 36.0,
        tracking: 6.0,
        ..theme::BODY_STRONG
    };
    col()
        .w_full()
        .child(title(p, "Guest PIN created"))
        .child(
            description(
                p,
                "Copy the PIN or share the QR code now. It will not be shown again.".to_owned(),
            )
            .mt(8.0),
        )
        .child(
            col()
                .w_full()
                .mt(16.0)
                .gap(12.0)
                .items_center()
                .child(description(p, pin.guest_pin.label.clone()))
                .child(
                    text(pin.pin.clone())
                        .font(theme::tabular(style))
                        .color(p.foreground),
                )
                .child(copy)
                .children(code.map(qr_code))
                .child(description(p, url.to_owned()).align(Align::Center))
                .child(done),
        )
}

#[expect(clippy::cast_precision_loss)]
fn qr_code(code: &Rc<QrCode>) -> El {
    let code = Rc::clone(code);
    let side = (code.size() as f32 + QR_BORDER * 2.0) * QR_MODULE;
    let at = |module: i32| (module as f32 + QR_BORDER) * QR_MODULE;
    el().role("img")
        .label("Guest login QR code")
        .size(side, side)
        .radius(RADIUS_SMALL)
        .fill(Color::WHITE)
        .shape_with(move |_, _| {
            (0..code.size())
                .flat_map(|y| (0..code.size()).map(move |x| (x, y)))
                .filter(|(x, y)| code.get_module(*x, *y))
                .fold(Shape::new(), |shape, (x, y)| {
                    shape.rect([at(x), at(y), QR_MODULE, QR_MODULE], Color::BLACK)
                })
        })
}

fn submit(s: &mut State) {
    let Some(dialog) = opened(s).filter(|dialog| !dialog.busy && dialog.is_ready()) else {
        return;
    };
    dialog.busy = true;
    dialog.error = None;
    let name = dialog.name.text.trim().to_owned();
    let password = dialog.password.text.clone();
    match &dialog.form {
        Form::NewUser(role) => {
            let body = json!(CreateUser {
                username: name,
                password,
                role: *role,
            });
            let path = "admin/users".to_owned();
            send(s, Method::Post, path, Some(body), |s, user: User, tx| {
                s.toast(format!("Created {}", user.username), tx);
                s.pages.admin.keep_user(user);
            });
        }
        Form::ResetPassword(user) => {
            let body = json!({ "password": password });
            let path = format!("admin/users/{}", user.id);
            send(s, Method::Patch, path, Some(body), |s, user: User, tx| {
                s.toast(format!("Password reset for {}", user.username), tx);
            });
        }
        Form::DeleteUser(user) => {
            let user = user.clone();
            let path = format!("admin/users/{}", user.id);
            send(s, Method::Delete, path, None, move |s, _: Value, tx| {
                s.pages.admin.forget_user(user.id);
                s.toast(format!("Deleted {}", user.username), tx);
            });
        }
        Form::NewPin { expiry: (_, days) } => {
            let body = json!(CreateGuestPin {
                label: name,
                expires_at: days.map(|days| now_ms() + days * DAY_MS),
            });
            let path = "admin/guest-pins".to_owned();
            send(
                s,
                Method::Post,
                path,
                Some(body),
                |s, pin: CreatedGuestPin, tx| {
                    if let Some(Ok(pins)) = &mut s.pages.admin.pins {
                        pins.insert(0, pin.guest_pin.clone());
                    }
                    if let Some(account) = &s.account {
                        let form = Form::pin_created(pin, &account.server);
                        open_dialog(s, form, tx);
                    }
                },
            );
        }
        Form::RevokePin(pin) => {
            let label = pin.label.clone();
            let path = format!("admin/guest-pins/{}", pin.id);
            send(s, Method::Delete, path, None, move |s, _: Value, tx| {
                s.toast(format!("Revoked {label}"), tx);
                super::load(s, super::AdminTab::GuestPins);
            });
        }
        Form::PinCreated { .. } => {}
    }
}

fn send<T: DeserializeOwned + Send + 'static>(
    s: &State,
    method: Method,
    path: String,
    body: Option<Value>,
    done: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
) {
    s.link().call(
        method,
        path,
        body,
        move |s: &mut State, result, tx| match (result, opened(s)) {
            (Ok(value), dialog) => {
                if dialog.is_some() {
                    s.dialog = None;
                }
                done(s, value, tx);
            }
            (Err(message), Some(dialog)) => {
                dialog.busy = false;
                dialog.error = Some(message);
            }
            (Err(message), None) => s.toast(message, tx),
        },
    );
}
