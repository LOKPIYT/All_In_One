use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const API: &str = "https://www.googleapis.com/drive/v3/files";

/// Where an item can be fetched from.
#[derive(Clone)]
pub enum Loc {
    Drive,
    /// File inside the GitHub repo (path from the repo root)
    Path(String),
    /// GitHub Release asset id
    Asset(u64),
}

#[derive(Clone)]
pub struct Item { pub id: String, pub name: String, pub category: String, pub size: u64, pub on: bool, pub status: String, pub reason: String, pub loc: Loc }

pub fn folder_id(link: &str) -> String {
    let link = link.trim();
    let tail = link.split("folders/").nth(1).or_else(|| link.split("id=").nth(1)).unwrap_or(link);
    tail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

pub fn list(key: &str, folder: &str, category: &str, depth: u8, out: &mut Vec<Item>) -> Res<()> {
    let q = format!("'{folder}' in parents and trashed=false");
    let mut page = String::new();
    loop {
        let mut req = ureq::get(API).set("X-Goog-Api-Key", key)
            .query("q", &q).query("pageSize", "1000").query("orderBy", "name")
            .query("fields", "nextPageToken,files(id,name,size,mimeType)");
        if !page.is_empty() { req = req.query("pageToken", &page); }
        let json: serde_json::Value = serde_json::from_str(&req.call()?.into_string()?)?;
        for f in json["files"].as_array().into_iter().flatten() {
            let text = |k: &str| f[k].as_str().unwrap_or("").to_string();
            let (id, name) = (text("id"), text("name"));
            let lower = name.to_lowercase();
            if text("mimeType") == "application/vnd.google-apps.folder" {
                if depth < 3 { list(key, &id, if depth == 0 { &name } else { category }, depth + 1, out)?; }
            } else if [".exe", ".msi", ".msix", ".zip"].iter().any(|e| lower.ends_with(e)) {
                let size = text("size").parse().unwrap_or(0);
                out.push(Item { id, name, category: category.into(), size, on: true, status: String::new(), reason: String::new(), loc: Loc::Drive });
            }
        }
        page = json["nextPageToken"].as_str().unwrap_or("").to_string();
        if page.is_empty() { return Ok(()); }
    }
}

pub fn download(key: &str, item: &Item, progress: impl Fn(u64)) -> Res<PathBuf> {
    let input = ureq::get(&format!("{API}/{}", item.id)).set("X-Goog-Api-Key", key)
        .query("alt", "media").call()?.into_reader();
    save(item, input, progress)
}

/// Streams a download into %TEMP%\AllInOne\<id>\<name>, reporting percent as it goes.
pub fn save(item: &Item, mut input: impl Read, progress: impl Fn(u64)) -> Res<PathBuf> {
    let dir = std::env::temp_dir().join("AllInOne").join(&item.id);
    fs::create_dir_all(&dir)?;
    let path = dir.join(Path::new(&item.name).file_name().ok_or("bad file name")?);
    let mut file = fs::File::create(&path)?;
    let mut buf = vec![0u8; 1 << 17];
    let (mut done, mut last) = (0u64, u64::MAX);
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 { break; }
        file.write_all(&buf[..n])?;
        done += n as u64;
        let pct = done * 100 / item.size.max(1);
        if pct != last { last = pct; progress(pct); }
    }
    if item.size > 0 && done != item.size { return Err("download was incomplete".into()); }
    Ok(path)
}
