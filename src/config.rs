use std::{fs, path::PathBuf};

/// Where installers come from unless the user changes it in Settings.
pub const DEFAULT_REPO: &str = "LOKPIYT/All_In_One";
pub const DEFAULT_FOLDER: &str = "installers";

#[derive(Clone, Copy, PartialEq)]
pub enum Source { GitHub, Drive }

#[derive(Clone)]
pub struct Cfg {
    pub source: Source,
    // GitHub
    pub repo: String,
    pub folder: String,
    pub branch: String,
    pub token: String,
    pub releases: bool,
    // Google Drive
    pub link: String,
    pub key: String,
    // Smart Pick
    pub llm: String,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            source: Source::GitHub,
            repo: DEFAULT_REPO.into(),
            folder: DEFAULT_FOLDER.into(),
            branch: String::new(),
            token: String::new(),
            releases: true,
            link: String::new(),
            key: String::new(),
            llm: String::new(),
        }
    }
}

fn file() -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("AllInOne.txt")
}

impl Cfg {
    pub fn load() -> Cfg {
        let text = fs::read_to_string(file()).unwrap_or_default();
        let mut c = Cfg::default();
        if text.lines().any(|l| l.starts_with("source=")) {
            for line in text.lines() {
                let Some((k, v)) = line.split_once('=') else { continue };
                let v = v.trim().to_string();
                match k.trim() {
                    "source" => c.source = if v == "drive" { Source::Drive } else { Source::GitHub },
                    "repo" if !v.is_empty() => c.repo = v,
                    "folder" => c.folder = v,
                    "branch" => c.branch = v,
                    "token" => c.token = v,
                    "releases" => c.releases = v != "0",
                    "drive_link" => c.link = v,
                    "drive_key" => c.key = v,
                    "llm" => c.llm = v,
                    _ => {}
                }
            }
        } else {
            // Old three-line format: Drive link, Drive key, LLM key. Keep those users on Drive.
            let mut lines = text.lines().map(|l| l.trim().to_string());
            c.link = lines.next().unwrap_or_default();
            c.key = lines.next().unwrap_or_default();
            c.llm = lines.next().unwrap_or_default();
            if !c.link.is_empty() && !c.key.is_empty() { c.source = Source::Drive; }
        }
        c
    }

    pub fn save(&self) -> std::io::Result<()> {
        let source = if self.source == Source::Drive { "drive" } else { "github" };
        let releases = if self.releases { 1 } else { 0 };
        fs::write(file(), format!(
            "source={source}\nrepo={}\nfolder={}\nbranch={}\ntoken={}\nreleases={releases}\ndrive_link={}\ndrive_key={}\nllm={}\n",
            self.repo, self.folder, self.branch, self.token, self.link, self.key, self.llm
        ))
    }

    pub fn clean(&mut self) {
        for s in [&mut self.repo, &mut self.folder, &mut self.branch, &mut self.token, &mut self.link, &mut self.key, &mut self.llm] {
            *s = s.trim().to_string();
        }
    }

    pub fn reset_github(&mut self) {
        self.repo = DEFAULT_REPO.into();
        self.folder = DEFAULT_FOLDER.into();
        self.branch.clear();
        self.releases = true;
    }

    pub fn ready(&self) -> bool {
        match self.source {
            Source::GitHub => self.repo.trim().contains('/'),
            Source::Drive => !self.link.trim().is_empty() && !self.key.trim().is_empty(),
        }
    }

    pub fn short(&self) -> &'static str {
        if self.source == Source::Drive { "Google Drive" } else { "GitHub" }
    }

    pub fn label(&self) -> String {
        match self.source {
            Source::GitHub => format!("GitHub · {}", self.repo.trim()),
            Source::Drive => "Google Drive".into(),
        }
    }

    /// One line under the page title: what exactly is being read.
    pub fn detail(&self) -> String {
        match self.source {
            Source::GitHub => {
                let f = self.folder.trim().trim_matches('/');
                let place = if f.is_empty() { "whole repo".to_string() } else { format!("{f}/") };
                let more = if self.releases { " + Releases" } else { "" };
                format!("{} · {place}{more}", self.repo.trim())
            }
            Source::Drive => "Google Drive folder".into(),
        }
    }

    pub fn repo_url(&self) -> String {
        let tail = self.repo.trim().split("github.com/").last().unwrap_or("").trim_end_matches('/').trim_end_matches(".git");
        format!("https://github.com/{tail}")
    }

    pub fn empty_hint(&self) -> String {
        match self.source {
            Source::GitHub => {
                let place = if self.folder.trim().is_empty() { "the repo".to_string() } else { format!("the \"{}\" folder", self.folder.trim()) };
                format!("No installers found. Add .exe, .msi, .msix or .zip files to {place}, or attach them to a Release.")
            }
            Source::Drive => "No installers found. That Drive folder has no .exe, .msi, .msix or .zip files.".into(),
        }
    }
}
