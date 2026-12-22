//! The only place LocalHeart talks to the internet.
//! Every request goes through one client that refuses any host not on this list,
//! and Offline mode blocks everything except the local engine.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Hosts the app may reach. Suffix matches start with a dot.
const ALLOWED: &[&str] = &[
    "huggingface.co",
    ".huggingface.co",
    ".hf.co",
    "registry.ollama.ai",
    ".r2.cloudflarestorage.com",
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    // Search the web, only when it's on (web.rs).
    "api.tavily.com",
    "api.keenable.ai",
    "api.parallel.ai",
    "en.wikipedia.org",
];

pub static OFFLINE: AtomicBool = AtomicBool::new(false);

pub fn host_allowed(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host == "127.0.0.1" || host == "localhost" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    ALLOWED.iter().any(|a| {
        if let Some(suffix) = a.strip_prefix('.') {
            host.ends_with(a) || host == suffix
        } else {
            host == *a
        }
    })
}

/// Fails when Offline mode is on. Call before any internet request.
pub fn online() -> Result<(), String> {
    if OFFLINE.load(Ordering::Relaxed) {
        Err("Offline mode is on.".into())
    } else {
        Ok(())
    }
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("LocalHeart/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 10 {
                attempt.error("too many redirects")
            } else if host_allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("blocked host")
            }
        }))
        .build()
        .expect("http client")
}

/// Local engine client: no proxy, no redirects.
pub fn local_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("local client")
}

pub async fn get(client: &reqwest::Client, url: &str) -> Result<reqwest::Response, String> {
    online()?;
    let parsed = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    if !host_allowed(&parsed) {
        return Err("Blocked host".into());
    }
    client
        .get(parsed)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Can't reach the internet right now.".to_string())
}

/// Sends a request that needs more than `get`, after the same checks.
/// The answer may still be an error status.
pub async fn send(req: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
    online()?;
    let (client, req) = req.build_split();
    let req = req.map_err(|e| e.to_string())?;
    if !host_allowed(req.url()) {
        return Err("Blocked host".into());
    }
    client
        .execute(req)
        .await
        .map_err(|_| "Can't reach the internet right now.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_list() {
        let ok = |s: &str| host_allowed(&reqwest::Url::parse(s).unwrap());
        assert!(ok("https://huggingface.co/api/models"));
        assert!(ok("https://cas-bridge.xethub.hf.co/x"));
        assert!(ok("https://registry.ollama.ai/v2/library/x"));
        assert!(ok("http://127.0.0.1:8080/health"));
        assert!(ok("https://api.tavily.com/search"));
        assert!(!ok("https://evil.example.com/"));
        assert!(!ok("http://huggingface.co/"));
        assert!(!ok("https://nothuggingface.co/"));
    }
}
