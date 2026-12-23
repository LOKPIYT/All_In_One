//! Lists installers in a GitHub repository: files in the repo tree, plus the latest release's assets.
//!
//! Layout the app expects in the repo:
//!   Drivers/nvidia.exe      -> category "Drivers"
//!   Apps/Discord.exe        -> category "Apps"
//!   setup.msi               -> category "Installers"
//!   latest release assets   -> category "Releases" (use this for files over GitHub's 100 MB limit)
use crate::source::{Item, Listing, Res, TreeEntry};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::time::Duration;

/// "Same repo": the built-in repository the app ships with.
pub const DEFAULT_REPO: &str = "LOKPIYT/All_In_One";
/// "Another repo": presets the second repository; empty means the user connects one (in the app
/// or in repos.json next to the exe).
pub const DEFAULT_ANOTHER: &str = "";

/// Repository addresses used by the two sidebar tabs. The defaults above are compiled into the
/// exe; an optional `repos.json` next to the exe overrides them without rebuilding:
///   { "same": "LOKPIYT/All_In_One", "another": "owner/name" }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Repos {
    pub same: String,
    pub another: String,
}

impl Repos {
    pub fn path() -> std::path::PathBuf {
        std::env::current_exe().unwrap_or_default().with_file_name("repos.json")
    }

    pub fn built_in() -> Self {
        Repos { same: DEFAULT_REPO.into(), another: DEFAULT_ANOTHER.into() }
    }

    /// Reads repos.json when present; missing or empty fields fall back to the built-in values.
    pub fn load() -> Self {
        let mut r: Repos = std::fs::read_to_string(Self::path()).ok()
            .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let b = Self::built_in();
        if r.same.trim().is_empty() { r.same = b.same; }
        if r.another.trim() == "OWNER/REPO" { r.another.clear(); }
        r
    }

    /// First run: write the defaults next to the exe so the config is easy to find and edit.
    pub fn ensure_file() {
        let p = Self::path();
        if !p.exists() {
            if let Ok(text) = serde_json::to_string_pretty(&Self::built_in()) { let _ = std::fs::write(p, text); }
        }
    }
}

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

/// GET a JSON endpoint; Ok(None) when the endpoint is optional or has nothing to list.
fn call(url: &str, token: &str) -> Res<Option<serde_json::Value>> {
    let mut req = ureq::get(url).timeout(Duration::from_secs(30));
    for (k, v) in headers(token, url) { req = req.set(k, &v); }
    match req.call() {
        Ok(r) => Ok(Some(serde_json::from_str(&r.into_string()?)?)),
        // 404: optional endpoints (like releases) can be missing. 409: the repository is empty
        // (no commits yet), so there is no tree to list.
        Err(ureq::Error::Status(404 | 409, _)) => Ok(None),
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

/// Whether a file name is an installer type the library lists (.exe, .msi, .msix, .zip).
pub fn is_installer(name: &str) -> bool { installer(name) }

/// Downloads one file of a repository (raw contents API, default branch). Used by the Download
/// buttons in the Projects / Files browser.
pub fn download(input: &str, token: &str, path: &str) -> Res<Vec<u8>> {
    let repo = parse(input).ok_or("Connect a GitHub repository first.")?;
    let base = format!("{API}/repos/{}/{}", repo.owner, repo.name);
    let encoded = path.split('/').map(enc).collect::<Vec<_>>().join("/");
    let url = format!("{base}/contents/{encoded}");
    let mut req = ureq::get(&url).timeout(Duration::from_secs(300));
    for (k, v) in headers(token, &url) { req = req.set(k, &v); }
    match req.call() {
        Ok(r) => {
            let mut bytes = Vec::new();
            r.into_reader().read_to_end(&mut bytes)?;
            Ok(bytes)
        }
        Err(ureq::Error::Status(404, _)) => Err("That file was not found in the repository.".into()),
        Err(ureq::Error::Status(code, _)) => Err(format!("GitHub answered with error {code}").into()),
        Err(e) => Err(e.into()),
    }
}

/// Folders that belong to the program itself (source, build output, docs...). They are never shown
/// as installer folders and their files are never listed as installers.
fn app_folder(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    n.starts_with('.') || matches!(n.as_str(),
        "src" | "assets" | "target" | "docs" | "node_modules" | "cargo" |
        "program files" | "program files (x86)")
}

pub fn list(input: &str, token: &str) -> Res<Listing> {
    let repo = parse(input).ok_or(if input.starts_with("OWNER/") {
        "No repository is set yet. Connect another repository, or set \"another\" in repos.json next to the app."
    } else if input.trim().is_empty() {
        "Connect a GitHub repository to load installers from it."
    } else {
        "Enter the repository as owner/name or paste its github.com link."
    })?;
    let base = format!("{API}/repos/{}/{}", repo.owner, repo.name);
    let info = call(&base, token)?
        .ok_or("Repository not found. Check the name, or add a token if it is private.")?;
    let branch = repo.branch.unwrap_or_else(|| info["default_branch"].as_str().unwrap_or("main").to_string());

    let mut out = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    let mut tree_out: Vec<TreeEntry> = Vec::new();
    let item = |id: String, name: &str, category: &str, size: u64, url: String, path: &str| Item {
        id, name: name.into(), category: category.into(), size, url, path: path.into(),
        on: true, status: String::new(), reason: String::new(),
    };

    if let Some(tree) = call(&format!("{base}/git/trees/{}?recursive=1", enc(&branch)), token)? {
        for (n, f) in tree["tree"].as_array().into_iter().flatten().enumerate() {
            let path = f["path"].as_str().unwrap_or("");
            let typ = f["type"].as_str().unwrap_or("");
            if typ != "tree" && typ != "blob" { continue; }
            let segs: Vec<&str> = path.split('/').collect();
            if segs.is_empty() { continue; }
            let name = segs[segs.len() - 1];
            let dir = typ == "tree";
            // The app's own program folders (src, assets, target, .cargo, docs, Program Files...)
            // and dot-folders are never listed as folders or files.
            let own = if dir {
                segs.iter().any(|p| p.starts_with('.') || app_folder(p))
            } else {
                name.starts_with('.') || segs[..segs.len() - 1].iter().any(|p| p.starts_with('.') || app_folder(p))
            };
            if own { continue; }
            if dir {
                tree_out.push(TreeEntry { path: path.to_string(), size: 0, dir: true });
                // Top-level folders become sidebar tabs, even when they hold no installers yet.
                if segs.len() == 1 && !folders.iter().any(|x| x.eq_ignore_ascii_case(path)) {
                    folders.push(path.to_string());
                }
                continue;
            }
            let size = f["size"].as_u64().unwrap_or(0);
            tree_out.push(TreeEntry { path: path.to_string(), size, dir: false });
            if !installer(path) { continue; }
            let parents = &segs[..segs.len() - 1];
            if parents.len() > 3 { continue; }
            let category = parents.first().copied().unwrap_or("Installers");
            let sha = f["sha"].as_str().unwrap_or("");
            let encoded = path.split('/').map(enc).collect::<Vec<_>>().join("/");
            let url = format!("{base}/contents/{encoded}?ref={}", enc(&branch));
            out.push(item(format!("f{n}-{}", &sha[..sha.len().min(10)]), name, category, size, url, path));
        }
    }

    if let Some(release) = call(&format!("{base}/releases/latest"), token)? {
        for a in release["assets"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().unwrap_or("");
            if !installer(name) { continue; }
            out.push(item(format!("asset-{}", a["id"]), name, "Releases",
                          a["size"].as_u64().unwrap_or(0), a["url"].as_str().unwrap_or("").into(), ""));
        }
    }
    folders.sort_by_key(|f| (!f.eq_ignore_ascii_case("drivers"), f.to_lowercase()));
    tree_out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    Ok(Listing { items: out, folders, tree: tree_out })
}

// ---------------------------------------------------------------- real installer icons
//
// Installers embed their app icon as a PE resource (RT_GROUP_ICON + RT_ICON). Only the headers and
// the `.rsrc` section are fetched with HTTP byte ranges, so each real app icon costs a few small
// requests instead of downloading the whole installer.

/// One HTTP byte range from raw.githubusercontent.com (the API's raw endpoint ignores `Range`
/// when authenticated, while raw content honours it; a Bearer token is sent for private repos).
fn range_get(url: &str, token: &str, start: u64, end: u64) -> Res<Vec<u8>> {
    if end < start { return Err("bad byte range".into()); }
    let mut req = ureq::get(url).timeout(Duration::from_secs(30))
        .set("Range", &format!("bytes={start}-{end}"))
        .set("User-Agent", "AllInOne");
    if !token.is_empty() { req = req.set("Authorization", &format!("Bearer {token}")); }
    match req.call() {
        Ok(r) => {
            let status = r.status();
            if start > 0 && status != 206 {
                return Err("GitHub did not honour the byte range.".into());
            }
            let want = end - start + 1;
            let mut bytes = Vec::with_capacity(want.min(1 << 20) as usize);
            r.into_reader().take(want).read_to_end(&mut bytes)?;
            Ok(bytes)
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("GitHub answered with error {code}").into()),
        Err(e) => Err(e.into()),
    }
}

fn le16(b: &[u8], o: usize) -> Option<u16> { b.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]])) }
fn le32(b: &[u8], o: usize) -> Option<u32> { b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) }

/// Entries of an IMAGE_RESOURCE_DIRECTORY: (name/id field, offset field).
fn resource_entries(res: &[u8], dir: usize) -> Vec<(u32, u32)> {
    let named = le16(res, dir + 12).unwrap_or(0) as usize;
    let ids = le16(res, dir + 14).unwrap_or(0) as usize;
    (0..(named + ids).min(4096)).filter_map(|i| {
        let e = dir + 16 + i * 8;
        Some((le32(res, e)?, le32(res, e + 4)?))
    }).collect()
}

/// Start (in the fetched `.rsrc` buffer) and length of an IMAGE_RESOURCE_DATA_ENTRY.
fn resource_data(res: &[u8], entry: usize, rsrc_rva: u32) -> Option<(usize, usize)> {
    let rva = le32(res, entry)? as usize;
    let size = le32(res, entry + 4)? as usize;
    let start = rva.checked_sub(rsrc_rva as usize)?;
    (start.checked_add(size)? <= res.len()).then_some((start, size))
}

/// Picks the largest group icon and wraps its RT_ICON image as a one-entry .ico file.
fn ico_from_resources(res: &[u8], rsrc_rva: u32) -> Option<Vec<u8>> {
    let mut icons: Vec<(u32, usize, usize)> = Vec::new(); // id, start, size
    let mut groups: Vec<(usize, usize)> = Vec::new();     // start, size of GRPICONDIR
    for (typ, off) in resource_entries(res, 0) {
        if typ & 0x8000_0000 != 0 || (typ != 3 && typ != 14) || off & 0x8000_0000 == 0 { continue; }
        for (name, off2) in resource_entries(res, (off & 0x7fff_ffff) as usize) {
            if off2 & 0x8000_0000 == 0 { continue; }
            for (_, off3) in resource_entries(res, (off2 & 0x7fff_ffff) as usize) {
                if off3 & 0x8000_0000 != 0 { continue; }
                let Some((start, size)) = resource_data(res, off3 as usize, rsrc_rva) else { continue };
                if typ == 3 { icons.push((name & 0x7fff_ffff, start, size)); } else { groups.push((start, size)); }
            }
        }
    }
    // (area, width, height, colours, planes, bits, icon id, score)
    let mut best: Option<(u32, u8, u8, u8, u16, u16, u32, u32)> = None;
    for (gstart, gsize) in groups {
        let Some(g) = res.get(gstart..gstart.saturating_add(gsize)) else { continue };
        let count = le16(g, 4).unwrap_or(0) as usize;
        for i in 0..count.min(256) {
            let e = 6 + i * 14;
            let (Some(&w), Some(&h), Some(&colors)) = (g.get(e), g.get(e + 1), g.get(e + 2)) else { break };
            let (Some(planes), Some(bits)) = (le16(g, e + 4), le16(g, e + 6)) else { break };
            let Some(id) = le16(g, e + 12).map(|n| n as u32) else { break };
            let area = (if w == 0 { 256u32 } else { w as u32 }) * (if h == 0 { 256u32 } else { h as u32 });
            let score = area * 1024 + bits as u32;
            if best.as_ref().map_or(true, |b| score > b.7) { best = Some((area, w, h, colors, planes, bits, id, score)); }
        }
    }
    let (_, w, h, colors, planes, bits, id, _) = best?;
    let (_, start, size) = *icons.iter().find(|(iid, _, _)| *iid == id)
        .or_else(|| icons.iter().max_by_key(|(_, _, s)| *s))?;
    let data = res.get(start..start + size)?;
    let mut ico = Vec::with_capacity(22 + data.len());
    for v in [0u16, 1, 1] { ico.extend_from_slice(&v.to_le_bytes()); }
    ico.extend_from_slice(&[w, h, colors, 0]);
    ico.extend_from_slice(&planes.to_le_bytes());
    ico.extend_from_slice(&bits.to_le_bytes());
    ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(data);
    Some(ico)
}

/// The real app icon embedded in a Windows installer (as .ico bytes), fetched with byte ranges.
pub fn icon(input: &str, token: &str, path: &str) -> Res<Vec<u8>> {
    let repo = parse(input).ok_or("Connect a GitHub repository first.")?;
    let encoded = path.split('/').map(enc).collect::<Vec<_>>().join("/");
    let url = format!("https://raw.githubusercontent.com/{}/{}/HEAD/{encoded}", repo.owner, repo.name);

    let head = range_get(&url, token, 0, 16383)?;
    if head.len() < 0x40 || &head[..2] != b"MZ" { return Err("not a Windows installer".into()); }
    let pe = le32(&head, 0x3C).ok_or("bad executable header")? as usize;
    if head.get(pe..pe + 4) != Some(b"PE\0\0") { return Err("not a PE file".into()); }
    let coff = pe + 4;
    let sections = le16(&head, coff + 2).ok_or("bad executable header")? as usize;
    let opt_size = le16(&head, coff + 16).ok_or("bad executable header")? as usize;
    let opt = coff + 20;
    let dirs = opt + match le16(&head, opt).ok_or("bad executable header")? { 0x20B => 112, 0x10B => 96, _ => return Err("unsupported PE format".into()) };
    let rsrc_rva = le32(&head, dirs + 16).ok_or("bad executable header")?;
    let rsrc_size = le32(&head, dirs + 20).ok_or("bad executable header")?;
    if rsrc_rva == 0 || rsrc_size == 0 { return Err("no icon resources".into()); }

    // The .rsrc section's file offset, where the resource directory RVA maps to.
    let table = opt + opt_size;
    let mut rsrc_raw: Option<u64> = None;
    for i in 0..sections {
        let s = table + i * 40;
        let (Some(vsize), Some(va), Some(rawsize), Some(rawptr)) = (le32(&head, s + 8), le32(&head, s + 12), le32(&head, s + 16), le32(&head, s + 20)) else { break };
        if va <= rsrc_rva && rsrc_rva < va.saturating_add(vsize.max(rawsize)) {
            rsrc_raw = Some(rawptr as u64 + (rsrc_rva - va) as u64);
            break;
        }
    }
    let rsrc_raw = rsrc_raw.ok_or("icon section not found")?;
    let res = range_get(&url, token, rsrc_raw, rsrc_raw + (rsrc_size as u64).min(8 << 20) - 1)?;
    ico_from_resources(&res, rsrc_rva).ok_or_else(|| "no app icon inside the installer".into())
}
