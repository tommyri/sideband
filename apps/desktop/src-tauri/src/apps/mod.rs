//! Runs apps that anyone can write, away from everything else (#239).
//!
//! The main window asks, and gets text back. The code runs in workers on a
//! hidden page of its own, so it shares no process with Sideband: one that is
//! stuck or greedy goes away with that page, and can't take Sideband along.
//! `runner.rs` decides who works and when it has been enough.
//! `docs/plan/07-sideband-apps.md` has the reasons.

mod page;
mod process;
mod runner;
mod system;

use std::{num::NonZero, thread};

use serde_json::Value;
use tauri::{Manager, State};
use tokio::sync::{mpsc, oneshot};

pub use page::close;
use runner::{AppFailure, Event};

pub struct Apps {
    events: mpsc::UnboundedSender<Event>,
    ready: mpsc::UnboundedSender<u32>,
    /// Why no app may run on this computer.
    refusal: Option<&'static str>,
}

impl Apps {
    async fn ask(&self, event: impl FnOnce(runner::Tell) -> Event) -> Result<String, AppFailure> {
        let (tell, told) = oneshot::channel();
        let _ = self.events.send(event(tell));
        told.await.unwrap_or_else(|_| Err(AppFailure::stopped()))
    }
}

/// The hidden page only opens when the first app starts.
pub fn init(app: &tauri::AppHandle) {
    let (events, asked) = mpsc::unbounded_channel();
    let (ready, opened) = mpsc::unbounded_channel();
    app.manage(Apps {
        events,
        ready,
        refusal: system::refusal(),
    });
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let page = page::HiddenPage::new(app.clone(), opened);
    tauri::async_runtime::spawn(runner::run(page, runner::most_working(cores), asked));
}

/// The page with the apps may answer, and nothing else. Only it may do that.
pub fn may_use(window: &str, command: &str) -> bool {
    window.starts_with(page::LABEL) == command.starts_with("app_page_")
}

/// Settles when the app's code has run.
#[tauri::command]
pub async fn start_app(apps: State<'_, Apps>, app: String, code: String) -> Result<(), AppFailure> {
    if let Some(why) = apps.refusal {
        return Err(AppFailure::unavailable(why));
    }
    apps.ask(|tell| Event::Start { app, code, tell })
        .await
        .map(|_| ())
}

/// The answer is JSON.
#[tauri::command]
pub async fn ask_app(
    apps: State<'_, Apps>,
    app: String,
    question: Value,
) -> Result<String, AppFailure> {
    apps.ask(|tell| Event::Ask {
        app,
        question,
        tell,
    })
    .await
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri injects owned values")]
pub fn stop_app(apps: State<'_, Apps>, app: String) {
    let _ = apps.events.send(Event::Stop { app });
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri injects owned values")]
pub fn app_page_ready(apps: State<'_, Apps>, page: u32) {
    let _ = apps.ready.send(page);
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri injects owned values")]
pub fn app_page_answered(apps: State<'_, Apps>, n: u64, ok: Option<String>, error: Option<String>) {
    let answer = ok.ok_or_else(|| error.unwrap_or_default());
    let _ = apps.events.send(Event::Answered { n, answer });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_with_the_apps_can_only_answer() {
        assert!(may_use("apps-1", "app_page_answered"));
        assert!(may_use("main", "ask_app"));
        for command in ["ask_app", "start_app", "servers", "plugin:event|listen"] {
            assert!(!may_use("apps-1", command), "{command}");
        }
        assert!(!may_use("main", "app_page_answered"));
        assert!(!may_use("viewer-1", "app_page_ready"));
    }
}
