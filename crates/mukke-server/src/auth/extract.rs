use axum::extract::FromRequestParts;
use axum::http::{Method, header, request::Parts};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mukke_api::entities::UserRole;
use sha2::{Digest, Sha256};

use crate::app::AppState;
use crate::error::ApiError;
use crate::id::Id;
use crate::time::now_ms;

pub const MAX_IDLE_MS: i64 = 90 * 24 * 60 * 60 * 1000;
const COOKIE: &str = "mukke_session";
const SAFE_METHODS: [Method; 3] = [Method::GET, Method::HEAD, Method::OPTIONS];

pub fn issue_token() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("system randomness");
    let token = format!("mk_{}", URL_SAFE_NO_PAD.encode(bytes));
    let hash = token_hash(&token);
    (token, hash)
}

pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

#[derive(Clone, Debug)]
pub struct Viewer {
    pub device_id: Id,
    pub user_id: Option<Id>,
    pub role: UserRole,
}

#[derive(Clone, Debug)]
pub struct UserAuth(pub Viewer);

#[derive(Clone, Debug)]
pub struct AdminAuth(pub Viewer);

impl FromRequestParts<AppState> for Viewer {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let (token, from_cookie) = credentials(parts)?;
        if from_cookie && !SAFE_METHODS.contains(&parts.method) {
            let confirmed = parts
                .headers
                .get("x-mukke")
                .is_some_and(|value| value.as_bytes() == b"1");
            if !confirmed {
                return Err(ApiError::forbidden("Missing X-Mukke header"));
            }
        }
        let hash = token_hash(&token);
        let row = sqlx::query!(
            r#"SELECT d.id AS "id!: Id",
                      d.user_id AS "user_id: Id",
                      d.guest_pin_id AS "guest_pin_id: Id",
                      d.expires_at AS "expires_at: i64",
                      d.last_seen_at AS "last_seen_at!: i64",
                      u.role AS "role?: UserRole",
                      g.expires_at AS "guest_expires_at: i64",
                      g.revoked_at AS "guest_revoked_at: i64"
               FROM devices d
               LEFT JOIN users u ON u.id = d.user_id
               LEFT JOIN guest_pins g ON g.id = d.guest_pin_id
               WHERE d.token_hash = ?"#,
            hash
        )
        .fetch_optional(&state.db.reader)
        .await?;
        let Some(row) = row else {
            return Err(ApiError::Unauthorized);
        };
        let now = now_ms();
        if row.expires_at.is_some_and(|at| at <= now) || now - row.last_seen_at >= MAX_IDLE_MS {
            return Err(ApiError::Unauthorized);
        }
        let role = if row.guest_pin_id.is_some() {
            if row.guest_expires_at.is_some_and(|at| at <= now) || row.guest_revoked_at.is_some() {
                return Err(ApiError::Unauthorized);
            }
            UserRole::Guest
        } else {
            row.role.ok_or(ApiError::Unauthorized)?
        };
        if now - row.last_seen_at >= 60_000 {
            let mut writer = state.db.writer.lock().await;
            sqlx::query!(
                "UPDATE devices SET last_seen_at = ? WHERE id = ?",
                now,
                row.id
            )
            .execute(&mut *writer)
            .await?;
        }
        Ok(Self {
            device_id: row.id,
            user_id: row.user_id,
            role,
        })
    }
}

impl FromRequestParts<AppState> for UserAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let viewer = Viewer::from_request_parts(parts, state).await?;
        match viewer.role {
            UserRole::User | UserRole::Admin => Ok(Self(viewer)),
            UserRole::Guest => Err(ApiError::forbidden("Guests cannot change anything")),
        }
    }
}

impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let viewer = Viewer::from_request_parts(parts, state).await?;
        match viewer.role {
            UserRole::Admin => Ok(Self(viewer)),
            UserRole::User => Err(ApiError::forbidden("Admins only")),
            UserRole::Guest => Err(ApiError::forbidden("Guests cannot change anything")),
        }
    }
}

fn credentials(parts: &Parts) -> Result<(String, bool), ApiError> {
    if let Some(token) = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
    {
        return Ok((token.to_owned(), false));
    }
    let cookie = parts
        .headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == COOKIE).then(|| value.to_owned())
        });
    cookie
        .map(|token| (token, true))
        .ok_or(ApiError::Unauthorized)
}
