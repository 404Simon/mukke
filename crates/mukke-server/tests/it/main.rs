#![expect(
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a failing test helper should panic"
)]

mod auth;
mod budgets;
mod catalog;
mod common;
mod discover;
mod ingest;
mod library;
mod media;
mod mock;
mod openapi;
mod ops;
mod playlists;
mod realtime;
mod similar;
mod sync;
