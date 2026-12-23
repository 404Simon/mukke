use mukke_api::playlists::PlayReport;
use mukke_api::sync::SyncResponse;
use mukke_desktop_core::library::LibraryData;
use mukke_desktop_core::protocol::Method;
use serde_json::json;

use crate::api::{Api, Error, Result};

const PAGE_SIZE: usize = 5000;

pub async fn pull(api: &Api, current: &LibraryData) -> Result<Option<LibraryData>> {
    let mut library = None;
    let mut since = current.since;
    loop {
        let page: SyncResponse = api
            .get(&format!("sync?since={since}&limit={PAGE_SIZE}"))
            .await?;
        if page.reset {
            library = Some(LibraryData::default());
        }
        let advanced = page.next_since != since;
        since = page.next_since;
        if advanced || !page.changes.is_empty() {
            let library = library.get_or_insert_with(|| current.clone());
            library.apply(page.changes);
            library.since = since;
        }
        if !page.has_more && !page.reset {
            return Ok(library);
        }
    }
}

pub async fn push_plays(api: &Api, plays: Vec<PlayReport>) -> Vec<PlayReport> {
    let mut plays = plays.into_iter();
    while let Some(play) = plays.next() {
        match api.call(Method::Post, "plays", Some(&json!(play))).await {
            Ok(_) => {}
            Err(Error::Rejected { status, .. }) if status < 500 => {
                tracing::warn!(status, "the server rejected a play");
            }
            Err(_) => return std::iter::once(play).chain(plays).collect(),
        }
    }
    Vec::new()
}
