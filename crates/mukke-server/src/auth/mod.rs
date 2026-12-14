use axum::Json;
use axum::extract::Path;
use axum::http::StatusCode;
use mukke_api::auth::{
    CreateGuestPin, CreateUser, CreatedGuestPin, GuestLoginRequest, GuestPin, LoginRequest,
    LoginResponse, MeResponse, PasswordChange, UpdateUser,
};
use mukke_api::entities::{Device, User};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::{AdminAuth, UserAuth, Viewer};
use crate::error::ApiError;
use crate::id::Id;

pub mod extract;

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

#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses((status = 200, body = LoginResponse)),
    tag = "auth"
)]
async fn login(_body: Json<LoginRequest>) -> Result<Json<LoginResponse>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/auth/guest",
    request_body = GuestLoginRequest,
    responses((status = 200, body = LoginResponse)),
    tag = "auth"
)]
async fn guest_login(_body: Json<GuestLoginRequest>) -> Result<Json<LoginResponse>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    responses((status = 204)),
    tag = "auth"
)]
async fn logout(_viewer: Viewer) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/auth/me",
    responses((status = 200, body = MeResponse)),
    tag = "auth"
)]
async fn me(_viewer: Viewer) -> Result<Json<MeResponse>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/auth/devices",
    responses((status = 200, body = Vec<Device>)),
    tag = "auth"
)]
async fn devices(_auth: UserAuth) -> Result<Json<Vec<Device>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/auth/devices/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_device(_auth: UserAuth, _id: Path<Id>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/auth/password",
    request_body = PasswordChange,
    responses((status = 204)),
    tag = "auth"
)]
async fn change_password(
    _auth: UserAuth,
    _body: Json<PasswordChange>,
) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/admin/users",
    responses((status = 200, body = Vec<User>)),
    tag = "auth"
)]
async fn list_users(_admin: AdminAuth) -> Result<Json<Vec<User>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/admin/users",
    request_body = CreateUser,
    responses((status = 200, body = User)),
    tag = "auth"
)]
async fn create_user(_admin: AdminAuth, _body: Json<CreateUser>) -> Result<Json<User>, ApiError> {
    Err(ApiError::NotImplemented)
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
    _admin: AdminAuth,
    _id: Path<Id>,
    _body: Json<UpdateUser>,
) -> Result<Json<User>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/admin/users/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_user(_admin: AdminAuth, _id: Path<Id>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/admin/guest-pins",
    responses((status = 200, body = Vec<GuestPin>)),
    tag = "auth"
)]
async fn list_guest_pins(_admin: AdminAuth) -> Result<Json<Vec<GuestPin>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/admin/guest-pins",
    request_body = CreateGuestPin,
    responses((status = 200, body = CreatedGuestPin)),
    tag = "auth"
)]
async fn create_guest_pin(
    _admin: AdminAuth,
    _body: Json<CreateGuestPin>,
) -> Result<Json<CreatedGuestPin>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/admin/guest-pins/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "auth"
)]
async fn delete_guest_pin(_admin: AdminAuth, _id: Path<Id>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
