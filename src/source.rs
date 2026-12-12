//! Where installers come from: the built-in GitHub repo (default), a custom GitHub repo, or a Drive folder.
use crate::{ai::AIProvider, drive, github};
use serde::{Deserialize, Serialize};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub category: String,
    pub size: u64,
    pub url: String,
    pub on: bool,
    pub status: String,
    pub reason: String,
}

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Source { #[default] Default, GitHub, Drive }

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub source: Source,
    pub repo: String,  // custom GitHub repo: owner/name or a github.com link
    pub token: String, // optional GitHub token: needed if the repo is private, also lifts the hourly limit
    pub link: String,  // Google Drive folder link
    pub key: String,   // Google API key
    pub llm: String,   // AI API key for Smart Pick
    pub ai_provider: AIProvider, // Which AI provider to use
    pub auto_load: bool, // Auto-load on startup
    pub restore_point: bool, // Create restore point before install
}

impl Settings {
    fn path() -> PathBuf {
        std::env::current_exe().unwrap_or_default().with_file_name("AllInOne.json")
    }

    pub fn load() -> Self {
        if let Some(s) = fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            return s;
        }
        // Older versions kept "link / key / llm" on three lines in AllInOne.txt
        let old = fs::read_to_string(Self::path().with_file_name("AllInOne.txt")).unwrap_or_default();
        let mut l = old.lines().map(|x| x.trim().to_string());
        let (link, key, llm) = (l.next().unwrap_or_default(), l.next().unwrap_or_default(), l.next().unwrap_or_default());
        let source = if link.is_empty() { Source::Default } else { Source::Drive };
        Settings { 
            source, 
            link, 
            key, 
            llm, 
            ai_provider: AIProvider::Claude,
            auto_load: true,
            restore_point: false,
            ..Default::default() 
        }
    }

    pub fn save(&self) -> Res<()> {
        Ok(fs::write(Self::path(), serde_json::to_string_pretty(self)?)?)
    }

    /// Something to connect to has been filled in.
    pub fn ready(&self) -> bool {
        match self.source {
            Source::Default => true,
            Source::GitHub => !self.repo.trim().is_empty(),
            Source::Drive => !self.link.trim().is_empty() && !self.key.trim().is_empty(),
        }
    }

    fn repo(&self) -> &str {
        if self.source == Source::Default { github::DEFAULT_REPO } else { self.repo.trim() }
    }

    fn token(&self) -> &str {
        if self.source == Source::Drive { "" } else { self.token.trim() }
    }

    /// ("GitHub", "owner/name") for the sidebar
    pub fn label(&self) -> (&'static str, String) {
        match self.source {
            Source::Drive => ("Google Drive", "Shared folder".into()),
            _ => ("GitHub", github::parse(self.repo()).map(|r| format!("{}/{}", r.owner, r.name))
                .unwrap_or_else(|| "No repository".into())),
        }
    }

    pub fn list(&self) -> Res<Vec<Item>> {
        match self.source {
            Source::Drive => {
                let mut items = Vec::new();
                drive::list(self.key.trim(), &drive::folder_id(&self.link), "General", 0, &mut items)?;
                Ok(items)
            }
            _ => github::list(self.repo(), self.token()),
        }
    }

    fn headers(&self, url: &str) -> Vec<(&'static str, String)> {
        match self.source {
            Source::Drive => vec![("X-Goog-Api-Key", self.key.trim().to_string())],
            _ => github::headers(self.token(), url),
        }
    }
}

pub fn download(settings: &Settings, item: &Item, progress: impl Fn(u64)) -> Res<PathBuf> {
    let safe: String = item.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let dir = std::env::temp_dir().join("AllInOne").join(safe);
    fs::create_dir_all(&dir)?;
    let path = dir.join(Path::new(&item.name).file_name().ok_or("bad file name")?);
    let mut req = ureq::get(&item.url);
    for (k, v) in settings.headers(&item.url) { req = req.set(k, &v); }
    let mut input = match req.call() {
        Ok(r) => r.into_reader(),
        Err(ureq::Error::Status(code, _)) => return Err(format!("download refused (HTTP {code})").into()),
        Err(e) => return Err(e.into()),
    };
    let mut file = fs::File::create(&path)?;
    let mut buf = vec![0u8; 1 << 17];
    let (mut done, mut last) = (0u64, u64::MAX);
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 { break; }
        file.write_all(&buf[..n])?;
        done += n as u64;
        let pct = (done * 100 / item.size.max(1)).min(100);
        if pct != last { last = pct; progress(pct); }
    }
    if item.size > 0 && done != item.size { return Err("download was incomplete".into()); }
    Ok(path)
}
