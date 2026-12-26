use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue};
use axum::{Router, middleware};
use mukke_api::Id;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::trace::TraceLayer;
use utoipa::openapi::{Info, OpenApi};
use utoipa::{PartialSchema, ToSchema};
use utoipa_axum::router::OpenApiRouter;

use crate::bus::Bus;
use crate::config::Config;
use crate::db::Db;
use crate::{
    auth, catalog, discover, ingest, library, media, ops, playlists, realtime, similar, sync,
};

pub const BODY_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Paths {
    pub data: PathBuf,
    pub music: PathBuf,
}

impl Paths {
    pub fn new(config: &Config) -> Self {
        Self {
            data: config.data_dir.clone(),
            music: config.music_dir.clone(),
        }
    }

    pub fn db(&self) -> PathBuf {
        self.data.join("mukke.db")
    }

    pub fn artwork(&self) -> PathBuf {
        self.data.join("artwork")
    }

    pub fn artwork_cache(&self) -> PathBuf {
        self.data.join("cache/artwork")
    }

    pub fn transcode_cache(&self) -> PathBuf {
        self.data.join("cache/transcode")
    }

    pub fn waveform_cache(&self) -> PathBuf {
        self.data.join("cache/waveform")
    }

    pub fn eternal_cache(&self) -> PathBuf {
        self.data.join("cache/eternal")
    }

    pub fn mix_cache(&self) -> PathBuf {
        self.data.join("cache/mix")
    }

    pub fn previews(&self) -> PathBuf {
        self.data.join("cache/previews")
    }

    pub fn ingest(&self) -> PathBuf {
        self.data.join("ingest")
    }

    pub fn backup(&self) -> PathBuf {
        self.data.join("backup")
    }
}

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub db: Arc<Db>,
    pub bus: Bus,
    pub paths: Paths,
}

pub fn api() -> OpenApiRouter<AppState> {
    let modules = OpenApiRouter::new()
        .merge(auth::router())
        .merge(library::router())
        .merge(catalog::router())
        .merge(media::router())
        .merge(similar::router())
        .merge(sync::router())
        .merge(playlists::router())
        .merge(realtime::router())
        .merge(ingest::router())
        .merge(discover::router())
        .merge(ops::router());
    let mut router = OpenApiRouter::new().nest("/api/v1", modules);
    let doc = router.get_openapi_mut();
    doc.info = Info::new("mukke", env!("CARGO_PKG_VERSION"));
    let components = doc.components.get_or_insert_with(Default::default);
    for (name, schema) in [
        (
            "TranscodeProfile",
            mukke_api::media::TranscodeProfile::schema(),
        ),
        ("TopKind", mukke_api::playlists::TopKind::schema()),
        ("StatsRange", mukke_api::playlists::StatsRange::schema()),
        ("IngestKind", mukke_api::ingest::IngestKind::schema()),
        ("IngestStatus", mukke_api::ingest::IngestStatus::schema()),
        (
            "ClientMessage",
            mukke_api::realtime::ClientMessage::schema(),
        ),
        (
            "ServerMessage",
            mukke_api::realtime::ServerMessage::schema(),
        ),
    ] {
        components.schemas.insert(name.to_owned(), schema);
    }
    let mut nested = Vec::new();
    mukke_api::realtime::ClientMessage::schemas(&mut nested);
    mukke_api::realtime::ServerMessage::schemas(&mut nested);
    components.schemas.extend(nested);
    router
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    auth::start(state).await?;
    library::start(state).await?;
    catalog::start(state).await?;
    media::start(state).await?;
    similar::start(state).await?;
    sync::start(state).await?;
    playlists::start(state).await?;
    realtime::start(state).await?;
    ingest::start(state).await?;
    discover::start(state).await?;
    ops::start(state).await
}

pub fn openapi() -> OpenApi {
    api().into_openapi()
}

pub fn router(state: AppState, mock: bool) -> Router {
    let (router, _) = api().split_for_parts();
    let router = if mock {
        crate::mock::layer(router)
    } else {
        router
    };
    let router = ops::web::attach(router);
    router
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(
            CompressionLayer::new()
                .zstd(true)
                .gzip(true)
                .compress_when(DefaultPredicate::new().and(NotForContentType::const_new("audio/"))),
        )
        .layer(middleware::from_fn(ops::metrics::track_request))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(x_request_id()))
        .layer(SetRequestIdLayer::new(x_request_id(), MakeRequestIdImpl))
        .with_state(state)
}

fn x_request_id() -> HeaderName {
    HeaderName::from_static("x-request-id")
}

#[derive(Clone, Default)]
struct MakeRequestIdImpl;

impl MakeRequestId for MakeRequestIdImpl {
    fn make_request_id<B>(&mut self, _request: &axum::http::Request<B>) -> Option<RequestId> {
        let id = Id::new().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::new)
    }
}
