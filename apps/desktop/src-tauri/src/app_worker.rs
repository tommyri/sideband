//! The protection around apps that anyone can write (#239).
//!
//! App code runs in a worker in the main window. A worker has no policy unless
//! its own file comes with one, and Tauri only adds one to pages. The policy
//! lets the worker load nothing at all. Vite sends the same one in development.
//! `public/app-worker.js` refuses to run an app without it.

use tauri::{
    WebviewWindowBuilder,
    http::{HeaderValue, Request, Response, header::CONTENT_SECURITY_POLICY},
};

const WORKER: &str = "/app-worker.js";
const POLICY: &str = include_str!("../../app-worker-policy.txt");

/// Open the main window as `tauri.conf.json` describes it. Tauri would do that
/// itself, but then nothing could add the policy.
pub fn open_main_window(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let windows = &app.config().app.windows;
    let main = windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or("tauri.conf.json has no main window")?;
    WebviewWindowBuilder::from_config(app, main)?
        .on_web_resource_request(|request, response| protect(&request, response))
        .build()?;
    Ok(())
}

fn protect<Q, A>(request: &Request<Q>, response: &mut Response<A>) {
    if request.uri().path() == WORKER {
        response.headers_mut().insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(POLICY.trim_ascii_end()),
        );
    }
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
    fn only_the_worker_gets_the_policy_and_it_can_load_nothing() {
        for origin in ["tauri://localhost", "http://tauri.localhost"] {
            assert_eq!(
                policy(&format!("{origin}/app-worker.js")).as_deref(),
                Some("default-src 'none'; script-src 'unsafe-eval'; worker-src 'none'")
            );
            assert_eq!(policy(&format!("{origin}/index.html")), None);
        }
    }
}
