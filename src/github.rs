//! Lists installers in a GitHub repository: files in the repo tree, plus the latest release's assets.
//!
//! Layout the app expects in the repo:
//!   Drivers/nvidia.exe      -> category "Drivers"
//!   Apps/Discord.exe        -> category "Apps"
//!   setup.msi               -> category "General"
//!   latest release assets   -> category "Releases" (use this for files over GitHub's 100 MB limit)
use crate::source::{Item, Res};
use std::time::Duration;

/// The repository the app connects to out of the box. Change it to your own installer repo.
pub const DEFAULT_REPO: &str = "LOKPIYT/All_In_One";

const API: &str = "https://api.github.com";
const EXTS: [&str; 4] = [".exe", ".msi", ".msix", ".zip"];

pub struct Repo { pub owner: String, pub name: String, pub branch: Option<String> }

/// Accepts "owner/name", "github.com/owner/name" or "https://github.com/owner/name/tree/branch".
pub fn parse(input: &str) -> Option<Repo> {
    let s = input.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    let s = s.strip_prefix("github.com/").unwrap_or(s);
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 { return None; }
    let name = parts[1].trim_end_matches(".git");
    let ok = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !ok(parts[0]) || !ok(name) || parts[0] == "OWNER" { return None; }
    let branch = (parts.len() >= 4 && parts[2] == "tree").then(|| parts[3..].join("/"));
    Some(Repo { owner: parts[0].into(), name: name.into(), branch })
}

pub fn headers(token: &str, url: &str) -> Vec<(&'static str, String)> {
    let accept = if url.contains("/releases/assets/") { "application/octet-stream" }
        else if url.contains("/contents/") { "application/vnd.github.raw" }
        else { "application/vnd.github+json" };
    let mut h = vec![("Accept", accept.to_string()), ("User-Agent", "AllInOne".into()),
                     ("X-GitHub-Api-Version", "2022-11-28".into())];
    if !token.is_empty() { h.push(("Authorization", format!("Bearer {token}"))); }
    h
}

/// GET a JSON endpoint; Ok(None) on 404 so optional things (like releases) can be missing.
fn call(url: &str, token: &str) -> Res<Option<serde_json::Value>> {
    let mut req = ureq::get(url).timeout(Duration::from_secs(30));
    for (k, v) in headers(token, url) { req = req.set(k, &v); }
    match req.call() {
        Ok(r) => Ok(Some(serde_json::from_str(&r.into_string()?)?)),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(ureq::Error::Status(code, r)) => {
            let out_of_calls = r.header("x-ratelimit-remaining") == Some("0");
            Err(match code {
                401 => "GitHub refused the token. Check it in Settings.".to_string(),
                403 | 429 if out_of_calls => "GitHub's hourly limit was reached. Add a token in Settings or try again later.".into(),
                _ => format!("GitHub answered with error {code}"),
            }.into())
        }
        Err(e) => Err(e.into()),
    }
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

fn installer(name: &str) -> bool {
    let lower = name.to_lowercase();
    EXTS.iter().any(|e| lower.ends_with(e))
}

pub fn list(input: &str, token: &str) -> Res<Vec<Item>> {
    let repo = parse(input).ok_or(if input.starts_with("OWNER/") {
        "No default repository is set yet. Pick Custom GitHub in Settings, or set DEFAULT_REPO in src/github.rs."
    } else {
        "Enter the repository as owner/name or paste its github.com link."
    })?;
    let base = format!("{API}/repos/{}/{}", repo.owner, repo.name);
    let info = call(&base, token)?
        .ok_or("Repository not found. Check the name, or add a token if it is private.")?;
    let branch = repo.branch.unwrap_or_else(|| info["default_branch"].as_str().unwrap_or("main").to_string());

    let mut out = Vec::new();
    let item = |id: String, name: &str, category: &str, size: u64, url: String| Item {
        id, name: name.into(), category: category.into(), size, url,
        on: true, status: String::new(), reason: String::new(),
    };

    if let Some(tree) = call(&format!("{base}/git/trees/{}?recursive=1", enc(&branch)), token)? {
        for (n, f) in tree["tree"].as_array().into_iter().flatten().enumerate() {
            let path = f["path"].as_str().unwrap_or("");
            if f["type"] != "blob" || !installer(path) { continue; }
            let mut parts: Vec<&str> = path.split('/').collect();
            let name = parts.pop().unwrap_or(path);
            if parts.len() > 3 || parts.iter().any(|p| p.starts_with('.')) { continue; }
            let category = parts.first().copied().unwrap_or("General");
            let sha = f["sha"].as_str().unwrap_or("");
            let encoded = path.split('/').map(enc).collect::<Vec<_>>().join("/");
            let url = format!("{base}/contents/{encoded}?ref={}", enc(&branch));
            out.push(item(format!("f{n}-{}", &sha[..sha.len().min(10)]), name, category,
                          f["size"].as_u64().unwrap_or(0), url));
        }
    }

    if let Some(release) = call(&format!("{base}/releases/latest"), token)? {
        for a in release["assets"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().unwrap_or("");
            if !installer(name) { continue; }
            out.push(item(format!("asset-{}", a["id"]), name, "Releases",
                          a["size"].as_u64().unwrap_or(0), a["url"].as_str().unwrap_or("").into()));
        }
    }
    Ok(out)
}
