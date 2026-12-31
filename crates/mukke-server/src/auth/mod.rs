use std::net::SocketAddr;
use std::time::Duration;

use axum::Json;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use mukke_api::auth::{
    CreateGuestPin, CreateUser, CreatedGuestPin, GuestLoginRequest, GuestPin, LoginRequest,
    LoginResponse, MeResponse, PasswordChange, UpdateUser,
};
use mukke_api::entities::{Device, DeviceClient, User, UserRole};
use sqlx::{Connection, SqliteConnection};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::{AdminAuth, MAX_IDLE_MS, UserAuth, Viewer, issue_token};
use crate::bus::Event;
use crate::config::Config;
use crate::error::ApiError;
use crate::id::Id;
use crate::time::now_ms;

pub mod extract;
mod password;
mod pins;
mod rate_limit;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login))
        .routes(routes!(guest_login))
        .routes(routes!(logout))
        .routes(routes!(me))
        .routes(routes!(devices))
        .routes(routes!(delete_device))
        .routes(routes!(change_password))
        .routes(routes!(list_users, create_user))
        .routes(routes!(update_user, delete_user))
        .routes(routes!(list_guest_pins, create_guest_pin))
        .routes(routes!(delete_guest_pin))
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    bootstrap_admin(state).await?;
    let _ = password::dummy_hash().await?;
    let cleanup_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            interval.tick().await;
            if let Err(error) = cleanup_expired_devices(&cleanup_state).await {
                tracing::warn!(%error, "failed to delete expired devices");
            }
        }
    });
    Ok(())
}

async fn bootstrap_admin(state: &AppState) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!: i64" FROM users"#)
        .fetch_one(&state.db.reader)
        .await?;
    if count > 0 {
        return Ok(());
    }
    match (&state.config.admin_username, &state.config.admin_password) {
        (Some(username), Some(password)) => {
            if username.trim().is_empty() {
                anyhow::bail!("MUKKE_ADMIN_USERNAME is empty");
            }
            password::check_password_policy(password).map_err(|error| anyhow::anyhow!(error))?;
            let hash = password::hash_password(password).await?;
            let now = now_ms();
            let id = Id::new();
            let mut writer = state.db.writer.lock().await;
            let count: i64 = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!: i64" FROM users"#)
                .fetch_one(&mut *writer)
                .await?;
            if count == 0 {
                sqlx::query!(
                    "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?)",
                    id,
                    username,
                    hash,
                    UserRole::Admin,
                    now,
                    now
                )
                .execute(&mut *writer)
                .await?;
            }
        }
        _ => {
            tracing::warn!(
                "users table is empty and MUKKE_ADMIN_USERNAME/MUKKE_ADMIN_PASSWORD are not set"
            );
        }
    }
    Ok(())
}

pub async fn cleanup_expired_devices(state: &AppState) -> anyhow::Result<()> {
    let now = now_ms();
    let idle_since = now - MAX_IDLE_MS;
    let mut writer = state.db.writer.lock().await;
    let device_ids = sqlx::query_scalar!(
        r#"DELETE FROM devices WHERE expires_at <= ? OR last_seen_at <= ?
           RETURNING id AS "id!: Id""#,
        now,
        idle_since
    )
    .fetch_all(&mut *writer)
    .await?;
    drop(writer);
    publish_revoked(state, device_ids);
    Ok(())
}

#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses((status = 200, body = LoginResponse)),
    tag = "auth"
)]
async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    if let Err(retry_after) = rate_limit::check(&state, peer, &headers) {
        return Ok(rate_limited(retry_after));
    }
    let row = sqlx::query!(
        r#"SELECT id AS "id!: Id", username AS "username!", password_hash AS "password_hash!",
                  role AS "role!: UserRole"
           FROM users WHERE username = ?"#,
        body.username
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let Some(row) = row else {
        password::verify_missing(&body.password).await?;
        return Err(ApiError::Unauthorized);
    };
    if !password::verify_password(&body.password, &row.password_hash).await? {
        return Err(ApiError::Unauthorized);
    }
    let now = now_ms();
    let device_id = Id::new();
    let (token, token_hash) = issue_token();
    let device = Device {
        id: device_id,
        name: body.device_name,
        client: body.client,
        created_at: now,
        last_seen_at: now,
        current: true,
    };
    let device_name = device.name.clone();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO devices (id, user_id, name, client, token_hash, created_at, last_seen_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        device_id,
        row.id,
        device_name,
        device.client,
        token_hash,
        now,
        now
    )
    .execute(&mut *writer)
    .await?;
    drop(writer);
    let user = User {
        id: row.id,
        username: row.username,
        role: row.role,
    };
    Ok(login_response(
        &state.config,
        user,
        device,
        token,
        body.client,
    ))
}

#[utoipa::path(
    post,
    path = "/auth/guest",
    request_body = GuestLoginRequest,
    responses((status = 200, body = LoginResponse)),
    tag = "auth"
)]
async fn guest_login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<GuestLoginRequest>,
) -> Result<Response, ApiError> {
    if let Err(retry_after) = rate_limit::check(&state, peer, &headers) {
        return Ok(rate_limited(retry_after));
    }
    let secret = pins::pin_secret(&state).await?;
    let lookup = pins::pin_lookup(&secret, &body.pin);
    let row = sqlx::query!(
        r#"SELECT id AS "id!: Id", label AS "label!", pin_hash AS "pin_hash!",
                  expires_at AS "expires_at: i64", revoked_at AS "revoked_at: i64"
           FROM guest_pins WHERE pin_lookup = ?"#,
        lookup
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let Some(row) = row else {
        password::verify_missing(&body.pin).await?;
        return Err(ApiError::Unauthorized);
    };
    let valid = password::verify_password(&body.pin, &row.pin_hash).await?;
    let now = now_ms();
    if !valid || row.revoked_at.is_some() || row.expires_at.is_some_and(|at| at <= now) {
        return Err(ApiError::Unauthorized);
    }
    let device_id = Id::new();
    let (token, token_hash) = issue_token();
    let device = Device {
        id: device_id,
        name: body.device_name,
        client: body.client,
        created_at: now,
        last_seen_at: now,
        current: true,
    };
    let device_name = device.name.clone();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO devices (id, guest_pin_id, name, client, token_hash, created_at, last_seen_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        device_id,
        row.id,
        device_name,
        device.client,
        token_hash,
        now,
        now,
        row.expires_at
    )
    .execute(&mut *writer)
    .await?;
    drop(writer);
    let user = User {
        id: row.id,
        username: row.label,
        role: UserRole::Guest,
    };
    Ok(login_response(
        &state.config,
        user,
        device,
        token,
        body.client,
    ))
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    responses((status = 204)),
    tag = "auth"
)]
async fn logout(State(state): State<AppState>, viewer: Viewer) -> Result<Response, ApiError> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!("DELETE FROM devices WHERE id = ?", viewer.device_id)
        .execute(&mut *writer)
        .await?;
    drop(writer);
    state.bus.publish(Event::DeviceRevoked {
        device_id: viewer.device_id,
    });
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie(&state.config, "", 0)) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    Ok(response)
}

#[utoipa::path(
    get,
    path = "/auth/me",
    responses((status = 200, body = MeResponse)),
    tag = "auth"
)]
async fn me(State(state): State<AppState>, viewer: Viewer) -> Result<Json<MeResponse>, ApiError> {
    let row = sqlx::query!(
        r#"SELECT d.id AS "id!: Id", d.name AS "name!", d.client AS "client!: DeviceClient",
                  d.created_at AS "created_at!: i64", d.last_seen_at AS "last_seen_at!: i64",
                  d.user_id AS "user_id: Id", d.guest_pin_id AS "guest_pin_id: Id",
                  u.username AS "username?: String", u.role AS "role?: UserRole",
                  g.label AS "guest_label?: String"
           FROM devices d
           LEFT JOIN users u ON u.id = d.user_id
           LEFT JOIN guest_pins g ON g.id = d.guest_pin_id
           WHERE d.id = ?"#,
        viewer.device_id
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let row = row.ok_or_else(|| ApiError::not_found("Device not found"))?;
    let user = if let Some(user_id) = row.user_id {
        User {
            id: user_id,
            username: row.username.unwrap_or_default(),
            role: row.role.unwrap_or(UserRole::User),
        }
    } else if let Some(pin_id) = row.guest_pin_id {
        User {
            id: pin_id,
            username: row.guest_label.unwrap_or_default(),
            role: UserRole::Guest,
        }
    } else {
        return Err(ApiError::Unauthorized);
    };
    let device = Device {
        id: row.id,
        name: row.name,
        client: row.client,
        created_at: row.created_at,
        last_seen_at: row.last_seen_at,
        current: true,
    };
    Ok(Json(MeResponse { user, device }))
}

#[utoipa::path(
    get,
    path = "/auth/devices",
    responses((status = 200, body = Vec<Device>)),
    tag = "auth"
)]
async fn devices(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<Json<Vec<Device>>, ApiError> {
    let user_id = auth.0.user_id.ok_or(ApiError::Unauthorized)?;
    let current_device = auth.0.device_id;
    let rows = sqlx::query!(
        r#"SELECT id AS "id!: Id", name AS "name!", client AS "client!: DeviceClient",
                  created_at AS "created_at!: i64", last_seen_at AS "last_seen_at!: i64"
           FROM devices WHERE user_id = ? ORDER BY created_at ASC"#,
        user_id
    )
    .fetch_all(&state.db.reader)
    .await?;
    let devices = rows
        .into_iter()
        .map(|row| Device {
            id: row.id,
            name: row.name,
            client: row.client,
            created_at: row.created_at,
            last_seen_at: row.last_seen_at,
            current: row.id == current_device,
        })
        .collect();
    Ok(Json(devices))
}

#[utoipa::path(
    delete,
    path = "/auth/devices/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_device(
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
) -> Result<StatusCode, ApiError> {
    let user_id = auth.0.user_id.ok_or(ApiError::Unauthorized)?;
    let mut writer = state.db.writer.lock().await;
    let result = sqlx::query!(
        "DELETE FROM devices WHERE id = ? AND user_id = ?",
        id,
        user_id
    )
    .execute(&mut *writer)
    .await?;
    drop(writer);
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Device not found"));
    }
    state.bus.publish(Event::DeviceRevoked { device_id: id });
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/auth/password",
    request_body = PasswordChange,
    responses((status = 204)),
    tag = "auth"
)]
async fn change_password(
    State(state): State<AppState>,
    auth: UserAuth,
    Json(body): Json<PasswordChange>,
) -> Result<Response, ApiError> {
    let user_id = auth.0.user_id.ok_or(ApiError::Unauthorized)?;
    if let Err(retry_after) = rate_limit::check_user(&state, user_id) {
        return Ok(rate_limited(retry_after));
    }
    let hash = sqlx::query_scalar!("SELECT password_hash FROM users WHERE id = ?", user_id)
        .fetch_optional(&state.db.reader)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    if !password::verify_password(&body.current_password, &hash).await? {
        return Err(ApiError::bad_request("Current password is incorrect"));
    }
    password::check_password_policy(&body.new_password).map_err(ApiError::BadRequest)?;
    let new_hash = password::hash_password(&body.new_password).await?;
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE users SET password_hash = ?, updated_at = ? WHERE id = ?",
        new_hash,
        now,
        user_id
    )
    .execute(&mut *writer)
    .await?;
    let revoked = delete_other_devices(&mut writer, user_id, auth.0.device_id).await?;
    drop(writer);
    publish_revoked(&state, revoked);
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[utoipa::path(
    get,
    path = "/admin/users",
    responses((status = 200, body = Vec<User>)),
    tag = "auth"
)]
async fn list_users(
    State(state): State<AppState>,
    _admin: AdminAuth,
) -> Result<Json<Vec<User>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!: Id", username AS "username!", role AS "role!: UserRole"
           FROM users ORDER BY username COLLATE NOCASE"#
    )
    .fetch_all(&state.db.reader)
    .await?;
    let users = rows
        .into_iter()
        .map(|row| User {
            id: row.id,
            username: row.username,
            role: row.role,
        })
        .collect();
    Ok(Json(users))
}

#[utoipa::path(
    post,
    path = "/admin/users",
    request_body = CreateUser,
    responses((status = 200, body = User)),
    tag = "auth"
)]
async fn create_user(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Json(body): Json<CreateUser>,
) -> Result<Json<User>, ApiError> {
    let username = body.username.trim().to_owned();
    if username.is_empty() {
        return Err(ApiError::bad_request("Username is required"));
    }
    if body.role == UserRole::Guest {
        return Err(ApiError::bad_request("Invalid role"));
    }
    password::check_password_policy(&body.password).map_err(ApiError::BadRequest)?;
    let hash = password::hash_password(&body.password).await?;
    let now = now_ms();
    let id = Id::new();
    let mut writer = state.db.writer.lock().await;
    let result = sqlx::query!(
        "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        username,
        hash,
        body.role,
        now,
        now
    )
    .execute(&mut *writer)
    .await;
    match result {
        Ok(_) => Ok(Json(User {
            id,
            username,
            role: body.role,
        })),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(ApiError::conflict("Username already exists"))
        }
        Err(error) => Err(error.into()),
    }
}

#[utoipa::path(
    patch,
    path = "/admin/users/{id}",
    params(("id" = Id, Path)),
    request_body = UpdateUser,
    responses((status = 200, body = User)),
    tag = "auth"
)]
async fn update_user(
    State(state): State<AppState>,
    admin: AdminAuth,
    Path(id): Path<Id>,
    Json(body): Json<UpdateUser>,
) -> Result<Json<User>, ApiError> {
    let existing = sqlx::query!(
        r#"SELECT id AS "id!: Id", username AS "username!", role AS "role!: UserRole"
           FROM users WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("User not found"))?;
    let new_role = match body.role {
        Some(UserRole::Guest) => return Err(ApiError::bad_request("Invalid role")),
        Some(role) => role,
        None => existing.role,
    };
    let password_hash = match &body.password {
        Some(password) => {
            password::check_password_policy(password).map_err(ApiError::BadRequest)?;
            Some(password::hash_password(password).await?)
        }
        None => None,
    };
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    if existing.role == UserRole::Admin && new_role != UserRole::Admin {
        let admins: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!: i64" FROM users WHERE role = 'admin'"#
        )
        .fetch_one(&mut *writer)
        .await?;
        if admins <= 1 {
            return Err(ApiError::conflict("Cannot remove the last admin"));
        }
    }
    let mut revoked = Vec::new();
    if let Some(hash) = password_hash {
        sqlx::query!(
            "UPDATE users SET password_hash = ?, role = ?, updated_at = ? WHERE id = ?",
            hash,
            new_role,
            now,
            id
        )
        .execute(&mut *writer)
        .await?;
        revoked = delete_other_devices(&mut writer, id, admin.0.device_id).await?;
    } else {
        sqlx::query!(
            "UPDATE users SET role = ?, updated_at = ? WHERE id = ?",
            new_role,
            now,
            id
        )
        .execute(&mut *writer)
        .await?;
    }
    drop(writer);
    publish_revoked(&state, revoked);
    if new_role != existing.role {
        state.bus.publish(Event::RoleChanged {
            user_id: id,
            role: new_role,
        });
    }
    Ok(Json(User {
        id: existing.id,
        username: existing.username,
        role: new_role,
    }))
}

#[utoipa::path(
    delete,
    path = "/admin/users/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_user(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<Id>,
) -> Result<StatusCode, ApiError> {
    let existing = sqlx::query!(
        r#"SELECT role AS "role!: UserRole" FROM users WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("User not found"))?;
    let mut writer = state.db.writer.lock().await;
    if existing.role == UserRole::Admin {
        let admins: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!: i64" FROM users WHERE role = 'admin'"#
        )
        .fetch_one(&mut *writer)
        .await?;
        if admins <= 1 {
            return Err(ApiError::conflict("Cannot delete the last admin"));
        }
    }
    let pin_ids = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM guest_pins WHERE created_by = ?"#,
        id
    )
    .fetch_all(&mut *writer)
    .await?;
    let mut device_ids = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM devices WHERE user_id = ?"#,
        id
    )
    .fetch_all(&mut *writer)
    .await?;
    let guest_device_ids = sqlx::query_scalar!(
        r#"SELECT d.id AS "id!: Id" FROM devices d
           JOIN guest_pins g ON g.id = d.guest_pin_id WHERE g.created_by = ?"#,
        id
    )
    .fetch_all(&mut *writer)
    .await?;
    device_ids.extend(guest_device_ids);
    sqlx::query!("DELETE FROM users WHERE id = ?", id)
        .execute(&mut *writer)
        .await?;
    drop(writer);
    for pin_id in pin_ids {
        state.bus.publish(Event::GuestPinRevoked { pin_id });
    }
    publish_revoked(&state, device_ids);
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/admin/guest-pins",
    responses((status = 200, body = Vec<GuestPin>)),
    tag = "auth"
)]
async fn list_guest_pins(
    State(state): State<AppState>,
    _admin: AdminAuth,
) -> Result<Json<Vec<GuestPin>>, ApiError> {
    let now = now_ms();
    let rows = sqlx::query!(
        r#"SELECT g.id AS "id!: Id", g.label AS "label!", g.created_at AS "created_at!: i64",
                  g.expires_at AS "expires_at: i64", g.revoked_at AS "revoked_at: i64",
                  (SELECT COUNT(*) FROM devices d
                   WHERE d.guest_pin_id = g.id
                     AND (d.expires_at IS NULL OR d.expires_at > ?)) AS "active_devices!: i64"
           FROM guest_pins g ORDER BY g.created_at DESC"#,
        now
    )
    .fetch_all(&state.db.reader)
    .await?;
    let pins = rows
        .into_iter()
        .map(|row| GuestPin {
            id: row.id,
            label: row.label,
            created_at: row.created_at,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            active_devices: row.active_devices,
        })
        .collect();
    Ok(Json(pins))
}

#[utoipa::path(
    post,
    path = "/admin/guest-pins",
    request_body = CreateGuestPin,
    responses((status = 200, body = CreatedGuestPin)),
    tag = "auth"
)]
async fn create_guest_pin(
    State(state): State<AppState>,
    admin: AdminAuth,
    Json(body): Json<CreateGuestPin>,
) -> Result<Json<CreatedGuestPin>, ApiError> {
    let label = body.label.trim().to_owned();
    if label.is_empty() {
        return Err(ApiError::bad_request("Label is required"));
    }
    let created_by = admin.0.user_id.ok_or(ApiError::Unauthorized)?;
    let secret = pins::pin_secret(&state).await?;
    let pin = pins::generate_pin()?;
    let pin_lookup = pins::pin_lookup(&secret, &pin);
    let pin_hash = password::hash_password(&pin).await?;
    let now = now_ms();
    let id = Id::new();
    let mut writer = state.db.writer.lock().await;
    let result = sqlx::query!(
        "INSERT INTO guest_pins (id, label, pin_hash, pin_lookup, created_by, expires_at, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        label,
        pin_hash,
        pin_lookup,
        created_by,
        body.expires_at,
        now
    )
    .execute(&mut *writer)
    .await;
    match result {
        Ok(_) => {}
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(ApiError::conflict("PIN collision"));
        }
        Err(error) => return Err(error.into()),
    }
    drop(writer);
    let guest_pin = GuestPin {
        id,
        label,
        created_at: now,
        expires_at: body.expires_at,
        revoked_at: None,
        active_devices: 0,
    };
    Ok(Json(CreatedGuestPin { guest_pin, pin }))
}

#[utoipa::path(
    delete,
    path = "/admin/guest-pins/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_guest_pin(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<Id>,
) -> Result<StatusCode, ApiError> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let exists = sqlx::query_scalar!(r#"SELECT id AS "id!: Id" FROM guest_pins WHERE id = ?"#, id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Guest PIN not found"));
    }
    sqlx::query!(
        "UPDATE guest_pins SET revoked_at = COALESCE(revoked_at, ?) WHERE id = ?",
        now,
        id
    )
    .execute(&mut *tx)
    .await?;
    let device_ids = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM devices WHERE guest_pin_id = ?"#,
        id
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM devices WHERE guest_pin_id = ?", id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    drop(writer);
    state.bus.publish(Event::GuestPinRevoked { pin_id: id });
    publish_revoked(&state, device_ids);
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_other_devices(
    writer: &mut SqliteConnection,
    user_id: Id,
    current_device: Id,
) -> sqlx::Result<Vec<Id>> {
    sqlx::query_scalar!(
        r#"DELETE FROM devices WHERE user_id = ? AND id != ? RETURNING id AS "id!: Id""#,
        user_id,
        current_device
    )
    .fetch_all(writer)
    .await
}

fn publish_revoked(state: &AppState, device_ids: Vec<Id>) {
    for device_id in device_ids {
        state.bus.publish(Event::DeviceRevoked { device_id });
    }
}

fn login_response(
    config: &Config,
    user: User,
    device: Device,
    token: String,
    client: DeviceClient,
) -> Response {
    let (set_cookie, body_token) = if client == DeviceClient::Web {
        (Some(cookie(config, &token, 400 * 24 * 60 * 60)), None)
    } else {
        (None, Some(token))
    };
    let mut response = Json(LoginResponse {
        user,
        device,
        token: body_token,
    })
    .into_response();
    if let Some(value) = set_cookie
        && let Ok(header_value) = HeaderValue::from_str(&value)
    {
        response
            .headers_mut()
            .insert(header::SET_COOKIE, header_value);
    }
    response
}

fn cookie(config: &Config, token: &str, max_age: i64) -> String {
    let mut value =
        format!("mukke_session={token}; Max-Age={max_age}; Path=/; HttpOnly; SameSite=Lax");
    if config.cookie_secure {
        value.push_str("; Secure");
    }
    value
}

fn rate_limited(retry_after: u64) -> Response {
    let mut response = ApiError::RateLimited.into_response();
    if let Ok(value) = HeaderValue::from_str(&retry_after.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}
