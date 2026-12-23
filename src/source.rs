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
    /// Path inside the GitHub repository ("" for Drive and release assets): used to fetch the
    /// installer's real icon from its executable resources.
    pub path: String,
    pub on: bool,
    pub status: String,
    pub reason: String,
}

/// One file or folder in a repository, for the Projects / Files browser.
#[derive(Clone)]
pub struct TreeEntry {
    pub path: String,
    pub size: u64,
    pub dir: bool,
}

/// What a source returns: the installers, the repository's folders (categories) and all files and
/// folders for browsing. Folders that do not contain installers yet are included too, so the
/// sidebar can show them and say they are empty. The app's own program folders are never part of
/// this.
#[derive(Clone, Default)]
pub struct Listing {
    pub items: Vec<Item>,
    pub folders: Vec<String>,
    pub tree: Vec<TreeEntry>,
}

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Source { #[default] Default, GitHub, Drive }

/// Which GitHub repository the app is connected to: "Another" (the one you connect, default)
/// or "Same" (the built-in one, `LOKPIYT/All_In_One`). Google Drive is handled by `Source::Drive`.
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum RepoSlot { #[default] Another, Same }

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub source: Source,     // Installers: Drive, or one of the two GitHub repository tabs
    pub repo_slot: RepoSlot, // Another (default) or Same; ignored while source is Drive
    pub repo: String,  // "another" repository: owner/name or a github.com link
    pub token: String, // optional GitHub token: needed if the repo is private, also lifts the hourly limit
    pub link: String,  // Google Drive folder link
    pub key: String,   // Google API key
    /// Projects / Files has its own connection, separate from the installers source:
    /// `Source::GitHub` = your own repository (`files_repo`), `Source::Drive` = Google Drive.
    /// `Source::Default` is never used for Projects / Files (the built-in repo is never browsed).
    pub files_source: Source,
    /// The repository the Projects / Files browser is connected to (your own; never the default).
    pub files_repo: String,
    pub llm: String,   // AI API key for Smart Pick
    pub ai_provider: AIProvider, // Which AI provider to use
    pub auto_load: bool, // Legacy: the app always restores the last connections on startup
    pub restore_point: bool, // Create restore point before install
    pub liquid_glass: bool, // Refract the desktop behind the window (off: built-in backdrop)
    /// One-time marker for the split of Projects / Files from the installers source.
    files_split: bool,
}

impl Settings {
    fn path() -> PathBuf {
        std::env::current_exe().unwrap_or_default().with_file_name("AllInOne.json")
    }

    pub fn load() -> Self {
        let mut s: Settings = if let Some(s) = fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            s
        } else {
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
        };
        // Migration from builds where Projects / Files shared the installers connection:
        // that repo was saved as "Another" with the GitHub source. Give it its own Projects /
        // Files connection and put the installers back on the built-in (Same) repository.
        if !s.files_split && s.files_repo.trim().is_empty() && s.source == Source::GitHub
            && s.repo_slot == RepoSlot::Another && !s.repo.trim().is_empty() {
            s.files_repo = s.repo.clone();
            s.files_source = Source::GitHub;
            s.source = Source::Default;
            s.repo_slot = RepoSlot::Same;
            let _ = s.save();
        }
        s.files_split = true;
        s
    }

    pub fn save(&self) -> Res<()> {
        let mut s = self.clone();
        s.files_split = true;
        Ok(fs::write(Self::path(), serde_json::to_string_pretty(&s)?)?)
    }

    /// None = Google Drive, otherwise the GitHub repository tab.
    pub fn slot(&self) -> Option<RepoSlot> {
        if self.source == Source::Drive { None } else { Some(self.repo_slot) }
    }

    /// Something to connect to has been filled in.
    pub fn ready(&self) -> bool {
        match self.slot() {
            None => !self.link.trim().is_empty() && !self.key.trim().is_empty(),
            Some(_) => !self.repo().trim().is_empty(),
        }
    }

    /// The connection Projects / Files uses: its own repository (or Google Drive), independent
    /// of the installers source. Never the built-in default ("Same") repository.
    pub fn files_settings(&self) -> Settings {
        let mut s = self.clone();
        s.source = if self.files_source == Source::Drive { Source::Drive } else { Source::GitHub };
        s.repo_slot = RepoSlot::Another;
        // A fresh config has no separate Projects / Files repository yet: fall back to the
        // "another" repository so an already connected own repo shows up there.
        s.repo = if self.files_repo.trim().is_empty() { self.repo.clone() } else { self.files_repo.clone() };
        s
    }

    /// Projects / Files has something to connect to (your repository, or Google Drive).
    pub fn files_ready(&self) -> bool {
        self.files_settings().ready()
    }

    /// The repository a given tab points at ("another" falls back to repos.json when not connected).
    pub fn repo_for(&self, slot: RepoSlot) -> String {
        match slot {
            RepoSlot::Same => github::Repos::load().same,
            RepoSlot::Another => {
                let r = self.repo.trim();
                if r.is_empty() { github::Repos::load().another } else { r.to_string() }
            }
        }
    }

    /// The repository the active tab points at.
    pub fn repo(&self) -> String {
        match self.slot() {
            None => String::new(),
            Some(slot) => self.repo_for(slot),
        }
    }

    fn token(&self) -> &str {
        if self.source == Source::Drive { "" } else { self.token.trim() }
    }

    /// ("GitHub", "owner/name") for the sidebar
    pub fn label(&self) -> (&'static str, String) {
        match self.slot() {
            None => ("Google Drive", "Shared folder".into()),
            Some(slot) => ("GitHub", github::parse(&self.repo()).map(|r| format!("{}/{}", r.owner, r.name))
                .unwrap_or_else(|| if slot == RepoSlot::Another { "Not connected".into() } else { "No repository".into() })),
        }
    }

    pub fn list(&self) -> Res<Listing> {
        match self.slot() {
            None => {
                let mut items = Vec::new();
                drive::list(self.key.trim(), &drive::folder_id(&self.link), "Installers", 0, &mut items)?;
                let mut folders: Vec<String> = Vec::new();
                for i in &items { if !folders.contains(&i.category) { folders.push(i.category.clone()); } }
                // Drive has no tree endpoint here: present the category folders and files.
                let mut tree: Vec<TreeEntry> = folders.iter()
                    .map(|f| TreeEntry { path: f.clone(), size: 0, dir: true }).collect();
                for i in &items {
                    let path = if i.category.is_empty() || i.category == "Installers" { i.name.clone() }
                        else { format!("{}/{}", i.category, i.name) };
                    tree.push(TreeEntry { path, size: i.size, dir: false });
                }
                Ok(Listing { items, folders, tree })
            }
            Some(_) => github::list(&self.repo(), self.token()),
        }
    }

    fn headers(&self, url: &str) -> Vec<(&'static str, String)> {
        match self.slot() {
            None => vec![("X-Goog-Api-Key", self.key.trim().to_string())],
            Some(_) => github::headers(self.token(), url),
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

/// Creates the ZIP that "Install everything" fills with the repository's installers, saved in
/// the user's Downloads folder with a unique name.
pub fn create_bundle(settings: &Settings) -> Res<(zip::ZipWriter<fs::File>, PathBuf)> {
    let dir = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads");
    fs::create_dir_all(&dir)?;
    let label = github::parse(&settings.repo()).map(|r| r.name).unwrap_or_else(|| settings.label().1);
    let base: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "repository".to_string() } else { base };
    let mut path = dir.join(format!("{base}-installers.zip"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{base}-installers ({n}).zip"));
        n += 1;
    }
    let writer = zip::ZipWriter::new(fs::File::create(&path)?);
    Ok((writer, path))
}

/// Adds one downloaded file to the ZIP bundle under its original file name (already compressed
/// installers are stored as-is).
pub fn add_to_bundle(archive: &mut zip::ZipWriter<fs::File>, path: &Path, name: &str) -> Res<()> {
    let mut file = fs::File::open(path)?;
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    archive.start_file(name, options)?;
    std::io::copy(&mut file, archive)?;
    Ok(())
}
