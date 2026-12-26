mod api;
mod audio;
mod cli;
mod connect;
mod daemon;
mod media;
mod mpris;
mod player;
mod server;
mod socket;
mod store;
mod sync;
mod time;
mod timer;

use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

use anyhow::Result;
use clap::Parser;
use mukke_desktop_core::paths;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tokio::task::{LocalSet, spawn_local};
use tracing_subscriber::EnvFilter;

use cli::Cli;
use daemon::{Daemon, Input};

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        cli::Command::Daemon => run_daemon(),
        command => cli::run(command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if reader_is_gone(&error) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mukke: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn reader_is_gone(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == ErrorKind::BrokenPipe)
}

fn run_daemon() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,mukke=info,symphonia=error"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    LocalSet::new().block_on(&runtime, async {
        let listener = server::bind(&paths::socket()?).await?;
        let (daemon, receiver) = Daemon::new(paths::data_dir()?, paths::cache_dir()?)?;
        let inputs = daemon.inputs();
        spawn_local(server::serve(listener, inputs.clone()));
        let (playing, shown) = watch::channel(None);
        let controls = inputs.clone();
        spawn_local(async move {
            if let Err(error) = mpris::run(controls, shown).await {
                tracing::warn!(%error, "media keys are off");
            }
        });
        let mut terminated = signal(SignalKind::terminate())?;
        spawn_local(async move {
            tokio::select! {
                _ = terminated.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            let _ = inputs.send(Input::Quit { successor: None });
        });
        let successor = daemon.run(receiver, playing).await;
        std::fs::remove_file(paths::socket()?)?;
        match successor {
            Some(program) => Err(Command::new(program).arg("daemon").exec().into()),
            None => Ok(()),
        }
    })
}
