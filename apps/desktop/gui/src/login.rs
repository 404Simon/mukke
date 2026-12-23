use mukke_desktop_core::protocol::{Credentials, Request};
use rune::{El, TextEdit, Tx, col, el, row, text};

use crate::icons::Icon;
use crate::state::State;
use crate::theme::{self, CONTROL, ICON, Palette, poster};
use crate::widgets::{Button, Size, Variant, alert, field, icon_button};

const FORM_WIDTH: f32 = 384.0;
const TWO_COLUMNS: f32 = 1024.0;
const PIN_LENGTH: usize = 8;

#[derive(Default)]
pub struct Login {
    server: TextEdit,
    username: TextEdit,
    password: TextEdit,
    pin: TextEdit,
    guest: bool,
    reveal: bool,
    busy: bool,
    error: Option<String>,
}

impl Login {
    pub fn stop(&mut self) {
        self.busy = false;
    }
}

pub fn view(s: &State, p: &Palette, width: f32, height: f32) -> El {
    let form = el().center().child(form(&s.login, p));
    if width < TWO_COLUMNS {
        return col()
            .size(width, height)
            .fill(p.background)
            .child(
                el().w(width)
                    .px(20.0)
                    .pt(24.0)
                    .pb(16.0)
                    .fill(p.primary)
                    .child(
                        text("mukke")
                            .font(poster((width * 0.3).clamp(80.0, 300.0)))
                            .color(p.primary_foreground),
                    ),
            )
            .child(form.w(width).grow(1.0));
    }
    let left = width * 1.2 / 2.2;
    row()
        .size(width, height)
        .fill(p.background)
        .child(
            col()
                .size(left, height)
                .padding(40.0)
                .justify_between()
                .fill(p.primary)
                .child(
                    text("mukke")
                        .font(poster((width * 0.24).clamp(192.0, 544.0)))
                        .color(p.primary_foreground)
                        .mt(-24.0),
                )
                .child(
                    text("Play your own records.")
                        .font(poster(48.0))
                        .color(p.primary_foreground),
                ),
        )
        .child(form.size(width - left, height))
}

fn labelled(p: &Palette, label: &str, input: El) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(text(label).font(theme::SMALL_MEDIUM).color(p.foreground))
        .child(input)
}

fn form(login: &Login, p: &Palette) -> El {
    let (title, subtitle) = if login.guest {
        ("Guest access", "Enter the 8-digit PIN you were given.")
    } else {
        ("Sign in", "Use your mukke account to continue.")
    };
    let server = field(p, &login.server, "login-server", "music.example.org")
        .label("Server")
        .on_edit(|s: &mut State| &mut s.login.server)
        .on_submit(|s: &mut State, _: &mut Tx| submit(s));
    let mut element = col()
        .w(FORM_WIDTH)
        .gap(16.0)
        .child(
            col()
                .mb(8.0)
                .child(
                    text(title)
                        .role("heading")
                        .font(poster(60.0))
                        .color(p.foreground),
                )
                .child(
                    text(subtitle)
                        .font(theme::BODY)
                        .color(p.muted_foreground)
                        .mt(8.0),
                ),
        )
        .child(labelled(p, "Server", server));
    element = if login.guest {
        element.child(labelled(
            p,
            "PIN",
            field(p, &login.pin, "login-pin", "")
                .label("PIN")
                .max_len(PIN_LENGTH)
                .on_edit(|s: &mut State| &mut s.login.pin)
                .on_submit(|s: &mut State, _: &mut Tx| submit(s)),
        ))
    } else {
        element
            .child(labelled(
                p,
                "Username",
                field(p, &login.username, "login-username", "")
                    .label("Username")
                    .on_edit(|s: &mut State| &mut s.login.username)
                    .on_submit(|s: &mut State, _: &mut Tx| submit(s)),
            ))
            .child(labelled(p, "Password", password(login, p)))
    };
    if let Some(error) = &login.error {
        element = element.child(alert(p, error));
    }
    let (action, other) = if login.guest {
        ("Continue", "Sign in with an account")
    } else {
        ("Sign in", "Continue as guest")
    };
    element
        .child(
            Button::new(action)
                .size(Size::Large)
                .busy(login.busy)
                .build(p, "login-submit")
                .w_full()
                .on_press(|s: &mut State| submit(s)),
        )
        .child(
            Button::new(other)
                .size(Size::Large)
                .variant(Variant::Outline)
                .build(p, "login-switch")
                .w_full()
                .on_press(|s: &mut State| {
                    s.login.guest = !s.login.guest;
                    s.login.error = None;
                }),
        )
}

fn password(login: &Login, p: &Palette) -> El {
    let mut input = field(p, &login.password, "login-password", "")
        .label("Password")
        .pr(CONTROL + 8.0)
        .on_edit(|s: &mut State| &mut s.login.password)
        .on_submit(|s: &mut State, _: &mut Tx| submit(s));
    if !login.reveal {
        input = input.secure();
    }
    let (icon, label) = if login.reveal {
        (Icon::EyeOff, "Hide password")
    } else {
        (Icon::Eye, "Show password")
    };
    el().w_full().h(CONTROL).child(input).child(
        icon_button(
            p,
            "reveal-password",
            icon.draw(ICON).color(p.muted_foreground),
            label,
            Variant::Ghost,
        )
        .pin(None, Some(0.0), Some(4.0), None)
        .on_press(|s: &mut State| s.login.reveal = !s.login.reveal),
    )
}

fn submit(s: &mut State) {
    let login = &mut s.login;
    if login.busy {
        return;
    }
    let server = login.server.text.trim().to_owned();
    if server.is_empty() {
        login.error = Some("Enter the address of your server".to_owned());
        return;
    }
    let credentials = if login.guest {
        Credentials::Guest {
            pin: login.pin.text.trim().to_owned(),
        }
    } else {
        Credentials::Password {
            username: login.username.text.trim().to_owned(),
            password: login.password.text.clone(),
        }
    };
    login.busy = true;
    login.error = None;
    let request = Request::Login {
        server,
        credentials,
    };
    s.link()
        .send(request, |s: &mut State, answer, _| match answer {
            Ok(_) => s.login = Login::default(),
            Err(message) => {
                s.login.busy = false;
                s.login.error = Some(message);
            }
        });
}
