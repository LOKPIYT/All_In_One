//! GitHub as an installer source: files in a repo folder plus Release assets.
//! Works on public repos with no token; private repos need a token with read access to Contents.

use crate::{config::Cfg, drive::{self, Item, Loc, Res}};
use std::{path::PathBuf, time::Duration};

const API: &str = "https://api.github.com";
const EXTS: [&str; 4] = [".exe", ".msi", ".msix", ".zip"];

/// "owner/name" or a full github.com URL, turned into the API base for that repo.
fn api_base(repo: &str) -> Res<String> {
    let s = repo.trim();
    let s = s.split("github.com/").nth(1).unwrap_or(s);
    let s = s.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = s.split('/').filter(|p| !p.is_empty());
    match (parts.next(), parts.next()) {
        (Some(owner), Some(name)) => Ok(format!("{API}/repos/{owner}/{name}")),
        _ => Err("Repository must look like owner/name".into()),
    }
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn enc_path(p: &str) -> String {
    p.split('/').map(enc).collect::<Vec<_>>().join("/")
}

fn send(req: ureq::Request) -> Res<ureq::Response> {
    match req.call() {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default().to_lowercase();
            let msg: String = match code {
                401 => "GitHub rejected the access token".into(),
                403 | 429 if body.contains("rate limit") => "GitHub rate limit reached. Add an access token or wait a bit".into(),
                403 => "GitHub denied access. Check the token permissions".into(),
                404 => "Not found. Check the repository name, or add an access token if it is private".into(),
                409 => "The repository is empty".into(),
                c => format!("GitHub returned error {c}"),
            };
            Err(msg.into())
        }
        Err(e) => Err(e.into()),
    }
}

/// GET with manual redirects: the token goes to api.github.com only, never to the
/// storage host a release download redirects to (that URL is pre-signed).
fn get(cfg: &Cfg, url: &str, accept: &str) -> Res<ureq::Response> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .user_agent("AllInOne")
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .build();
    let token = cfg.token.trim();
    let mut url = url.to_string();
    for _ in 0..5 {
        let mut req = agent.get(&url).set("Accept", accept);
        if url.starts_with(API) {
            req = req.set("X-GitHub-Api-Version", "2022-11-28");
            if !token.is_empty() { req = req.set("Authorization", &format!("Bearer {token}")); }
        }
        let resp = send(req)?;
        if !matches!(resp.status(), 301 | 302 | 303 | 307 | 308) { return Ok(resp); }
        url = resp.header("location").ok_or("redirect without a location")?.to_string();
    }
    Err("too many redirects".into())
}

fn json(cfg: &Cfg, url: &str) -> Res<serde_json::Value> {
    Ok(serde_json::from_str(&get(cfg, url, "application/vnd.github+json")?.into_string()?)?)
}

pub fn list(cfg: &Cfg, out: &mut Vec<Item>) -> Res<()> {
    let base = api_base(&cfg.repo)?;
    // Also proves the repo is reachable with the current token before anything else runs
    let info = json(cfg, &base)?;
    let branch = match cfg.branch.trim() {
        "" => info["default_branch"].as_str().unwrap_or("main").to_string(),
        b => b.to_string(),
    };

    let mut problems = Vec::new();
    if let Err(e) = files(cfg, &base, &branch, out) { problems.push(e.to_string()); }
    if cfg.releases {
        if let Err(e) = releases(cfg, &base, out) { problems.push(e.to_string()); }
    }
    if out.is_empty() && !problems.is_empty() { return Err(problems.join("; ").into()); }
    Ok(())
}

/// Installers committed to the repo folder; sub-folders become categories.
fn files(cfg: &Cfg, base: &str, branch: &str, out: &mut Vec<Item>) -> Res<()> {
    let tree = json(cfg, &format!("{base}/git/trees/{}?recursive=1", enc(branch)))?;
    let folder = cfg.folder.trim().trim_matches('/');
    let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    for e in tree["tree"].as_array().into_iter().flatten() {
        if e["type"] != "blob" { continue; }
        let path = e["path"].as_str().unwrap_or("");
        let Some(rel) = path.strip_prefix(prefix.as_str()) else { continue };
        let lower = rel.to_lowercase();
        if !EXTS.iter().any(|x| lower.ends_with(x)) { continue; }
        let (category, name) = match rel.split_once('/') {
            Some((cat, rest)) => (cat.to_string(), rest.rsplit('/').next().unwrap_or(rest).to_string()),
            None => ("General".to_string(), rel.to_string()),
        };
        out.push(Item {
            id: format!("f{}", e["sha"].as_str().unwrap_or("0")),
            name,
            category,
            size: e["size"].as_u64().unwrap_or(0),
            on: true,
            status: String::new(),
            reason: String::new(),
            loc: Loc::Path(path.to_string()),
        });
    }
    Ok(())
}

/// Installers attached to Releases (the way to ship files over 100 MB); each release is a category.
fn releases(cfg: &Cfg, base: &str, out: &mut Vec<Item>) -> Res<()> {
    let list = json(cfg, &format!("{base}/releases?per_page=30"))?;
    for r in list.as_array().into_iter().flatten() {
        if r["draft"].as_bool().unwrap_or(false) { continue; }
        let label = r["name"].as_str().filter(|s| !s.is_empty()).or(r["tag_name"].as_str()).unwrap_or("Releases").to_string();
        for a in r["assets"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().unwrap_or("").to_string();
            let lower = name.to_lowercase();
            let (Some(id), true) = (a["id"].as_u64(), EXTS.iter().any(|x| lower.ends_with(x))) else { continue };
            if a["state"] != "uploaded" { continue; }
            out.push(Item {
                id: format!("a{id}"),
                name,
                category: label.clone(),
                size: a["size"].as_u64().unwrap_or(0),
                on: true,
                status: String::new(),
                reason: String::new(),
                loc: Loc::Asset(id),
            });
        }
    }
    Ok(())
}

pub fn download(cfg: &Cfg, item: &Item, progress: impl Fn(u64)) -> Res<PathBuf> {
    let base = api_base(&cfg.repo)?;
    let (url, accept) = match &item.loc {
        Loc::Path(p) => {
            let mut url = format!("{base}/contents/{}", enc_path(p));
            let branch = cfg.branch.trim();
            if !branch.is_empty() { url.push_str(&format!("?ref={}", enc(branch))); }
            (url, "application/vnd.github.raw+json")
        }
        Loc::Asset(id) => (format!("{base}/releases/assets/{id}"), "application/octet-stream"),
        Loc::Drive => return Err("not a GitHub item".into()),
    };
    let input = get(cfg, &url, accept)?.into_reader();
    drive::save(item, input, progress)
}
