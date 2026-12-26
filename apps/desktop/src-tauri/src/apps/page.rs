//! The hidden page that apps run on: `public/app-host.html`.

use std::time::Duration;

use tauri::{
    AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    http::{HeaderValue, Request, Response, header::CONTENT_SECURITY_POLICY},
    utils::config::BackgroundThrottlingPolicy,
};
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};

use super::{
    process::{self, Process},
    runner::{Message, Page},
};

pub const LABEL: &str = "apps-";
const HOST: &str = "/app-host.html";
const WORKER: &str = "/app-worker.js";
/// The page may load its own script and the worker, and answer Sideband.
const HOST_POLICY: &str = include_str!("../../../app-host-policy.txt");
/// A worker has no policy unless its own file comes with one. This one lets it
/// load nothing at all. `public/app-worker.js` runs no app without it. Vite
/// sends the same policies in development.
const WORKER_POLICY: &str = include_str!("../../../app-worker-policy.txt");

/// A page needs about 50 ms.
const PATIENCE: Duration = Duration::from_secs(4);

pub struct HiddenPage {
    app: AppHandle,
    window: Option<WebviewWindow>,
    address: Option<Url>,
    process: Option<Process>,
    /// Pages that can be told something, by number.
    ready: mpsc::UnboundedReceiver<u32>,
    count: u32,
}

impl HiddenPage {
    pub fn new(app: AppHandle, ready: mpsc::UnboundedReceiver<u32>) -> Self {
        Self {
            app,
            window: None,
            address: None,
            process: None,
            ready,
            count: 0,
        }
    }

    async fn try_to_open(&mut self) -> Option<Process> {
        let before = process::before().await;
        self.count += 1;
        let window = match (&self.window, &self.address) {
            (Some(window), Some(address)) => {
                let mut address = address.clone();
                address.set_query(Some(&self.count.to_string()));
                window.navigate(address).ok()?;
                window.clone()
            }
            _ => self.window.insert(self.new_window().ok()?).clone(),
        };
        let ready = async {
            while let Some(page) = self.ready.recv().await {
                if page == self.count {
                    return true;
                }
            }
            false
        };
        if !timeout(PATIENCE, ready).await.unwrap_or(false) {
            return None;
        }
        self.address = window.url().ok();
        Process::find(&window, &before).await
    }

    fn drop_window(&mut self) {
        if let Some(window) = self.window.take() {
            let _ = window.destroy();
        }
    }

    fn new_window(&self) -> tauri::Result<WebviewWindow> {
        let label = format!("{LABEL}{}", self.count);
        let address = WebviewUrl::App(format!("{}?{}", &HOST[1..], self.count).into());
        let window = WebviewWindowBuilder::new(&self.app, label, address)
            .title("Sideband Apps")
            .visible(false)
            .focused(false)
            .skip_taskbar(true)
            .background_throttling(BackgroundThrottlingPolicy::Disabled)
            .on_navigation(|address| address.path() == HOST)
            .on_web_resource_request(|request, response| protect(&request, response));
        // Keeps nothing, and never shares a process with the main window.
        #[cfg(not(target_os = "linux"))]
        let window = window.incognito(true);
        // On Linux every page has its own process. Windows with the same folder
        // get their files from the first one, which knows nothing of the
        // policies, and a private window doesn't change that.
        #[cfg(target_os = "linux")]
        let window = window.data_directory(self.app.path().app_cache_dir()?.join("apps"));
        window.build()
    }
}

impl Page for HiddenPage {
    async fn open(&mut self) -> bool {
        self.end();
        for _ in 0..100 {
            if self
                .process
                .as_ref()
                .is_none_or(|old| old.memory().is_none())
            {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
        // WebKit on Linux needs a while to see that a window's process has ended,
        // and until then it can't load anything there. A new one is as fast.
        if cfg!(target_os = "linux") {
            self.drop_window();
        }
        for _ in 0..3 {
            self.process = self.try_to_open().await;
            if self.process.is_some() {
                return true;
            }
            // Something is wrong with this window, so try another one.
            self.drop_window();
        }
        false
    }

    fn tell(&self, message: Message<'_>) {
        // If it doesn't arrive, the app's time runs out.
        if let (Some(window), Ok(message)) = (&self.window, serde_json::to_string(&message)) {
            let _ = window.eval(format!("tellApps({message})"));
        }
    }

    fn memory(&self) -> Option<Vec<u64>> {
        self.process.as_ref()?.memory()
    }

    fn end(&mut self) {
        if let Some(process) = &self.process {
            process.end();
        }
    }
}

/// Sideband quits when its last window closes, and this one is a window too.
pub fn close(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(LABEL) {
            let _ = window.destroy();
        }
    }
}

fn protect<Q, A>(request: &Request<Q>, response: &mut Response<A>) {
    let policy = match request.uri().path() {
        HOST => HOST_POLICY,
        WORKER => WORKER_POLICY,
        _ => return,
    };
    let policy = HeaderValue::from_static(policy.trim_ascii_end());
    response
        .headers_mut()
        .insert(CONTENT_SECURITY_POLICY, policy);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(address: &str) -> Option<String> {
        let mut response = Response::new(());
        protect(&Request::get(address).body(()).unwrap(), &mut response);
        let policy = response.headers().get(CONTENT_SECURITY_POLICY)?;
        Some(policy.to_str().unwrap().to_owned())
    }

    #[test]
    fn the_worker_can_load_nothing_and_the_page_only_what_it_needs() {
        for origin in ["tauri://localhost", "http://tauri.localhost"] {
            assert_eq!(
                policy(&format!("{origin}/app-worker.js")).as_deref(),
                Some("default-src 'none'; script-src 'unsafe-eval'; worker-src 'none'")
            );
            assert_eq!(
                policy(&format!("{origin}/app-host.html?2")).as_deref(),
                Some(
                    "default-src 'none'; script-src 'self'; worker-src 'self'; \
                     connect-src ipc: http://ipc.localhost"
                )
            );
            assert_eq!(policy(&format!("{origin}/index.html")), None);
        }
    }
}
