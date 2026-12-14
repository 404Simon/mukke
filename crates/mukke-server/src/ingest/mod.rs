use axum::Json;
use axum::extract::{Multipart, Path};
use axum::http::StatusCode;
use mukke_api::ingest::{
    CreateIngestJob, IngestJob, IngestJobsPage, IngestSearchResult, RetryIngestJob,
};
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouterExt};
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::error::ApiError;
use crate::id::Id;

pub const UPLOAD_LIMIT: usize = 2 * 1024 * 1024 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search))
        .routes(routes!(create_job))
        .routes(
            routes!(upload).map(|m| m.layer(axum::extract::DefaultBodyLimit::max(UPLOAD_LIMIT))),
        )
        .routes(routes!(list_jobs))
        .routes(routes!(get_job))
        .routes(routes!(retry_job))
        .routes(routes!(cancel_job))
}

#[utoipa::path(
    get,
    path = "/ingest/search",
    params(("q" = String, Query), ("kind" = Option<mukke_api::ingest::IngestKind>, Query)),
    responses((status = 200, body = Vec<IngestSearchResult>)),
    tag = "ingest"
)]
async fn search(_auth: UserAuth) -> Result<Json<Vec<IngestSearchResult>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/ingest/jobs",
    request_body = CreateIngestJob,
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn create_job(
    _auth: UserAuth,
    _body: Json<CreateIngestJob>,
) -> Result<Json<IngestJob>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/ingest/uploads",
    request_body(content = String, content_type = "multipart/form-data"),
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn upload(_auth: UserAuth, _form: Multipart) -> Result<Json<IngestJob>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/ingest/jobs",
    params(
        ("status" = Option<mukke_api::ingest::IngestStatus>, Query),
        ("limit" = Option<u32>, Query),
        ("cursor" = Option<String>, Query)
    ),
    responses((status = 200, body = IngestJobsPage)),
    tag = "ingest"
)]
async fn list_jobs(_auth: UserAuth) -> Result<Json<IngestJobsPage>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/ingest/jobs/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn get_job(_auth: UserAuth, _id: Path<Id>) -> Result<Json<IngestJob>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/ingest/jobs/{id}/retry",
    params(("id" = Id, Path)),
    request_body = RetryIngestJob,
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn retry_job(
    _auth: UserAuth,
    _id: Path<Id>,
    _body: Json<RetryIngestJob>,
) -> Result<Json<IngestJob>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/ingest/jobs/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "ingest"
)]
async fn cancel_job(_auth: UserAuth, _id: Path<Id>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
