# All in One

**Set up a fresh Windows PC in one click.** All in One reads a list of drivers and apps from a GitHub repository, lets you choose what to install, then downloads and installs everything silently: drivers first, then apps.

It's built for reinstalling Windows: put it on a USB stick, run it on the new system, click **Install selected**, and walk away.

## Features

- **Works from GitHub out of the box.** By default it loads installers from [LOKPIYT/All_In_One](https://github.com/LOKPIYT/All_In_One). Nothing needs to be filled in.
- **Your own source.** In **Settings** you can switch to any other GitHub repository, or to a Google Drive folder.
- **Silent installs.** It recognises Inno Setup, NSIS, WiX/Burn and Squirrel installers and passes them the right silent flags. `.msi` files install with `msiexec`, and `.zip` driver packs are installed with `pnputil`.
- **Safety net.** It creates a Windows System Restore point before installing anything.
- **Hardware detection.** It shows your CPU, GPU, RAM, Windows version and whether the PC is a laptop or desktop.
- **Smart Pick (optional).** Describe what the PC is for (for example "Gaming + Discord"). AI then pre-selects only the drivers and apps that fit this hardware. It needs an Anthropic API key and sends only the hardware summary, your goal and the file names.
- Search, categories, select all or none, and per-item progress.

## Filling the installer repository

All in One lists every `.exe`, `.msi`, `.msix` and `.zip` file it finds. Top-level folders become the categories in the sidebar:

```
All_In_One/
├── Drivers/
│   ├── NVIDIA-Graphics-Driver.exe
│   ├── Realtek-Audio.zip        ← driver pack with .inf files
│   └── Intel-WiFi.zip
├── Apps/
│   ├── Discord.exe
│   └── Steam.exe
├── Utilities/
│   └── 7-Zip.msi
└── setup.exe                    ← files in the root show under "General"
```

- The **Drivers** folder always installs first.
- **Files larger than 100 MB** (GitHub's limit for files in a repository): attach them to a **Release** instead. Go to *Releases → Draft a new release*, drag the files in, and publish. Files on the latest release show under **Releases** in the app.
- Git LFS files are not supported. Use a Release instead.
- Folders that start with a dot, and anything more than three folders deep, are ignored.

## Public or private repository?

**Public (recommended).** It works with no setup. Anyone with the link can download the installers. That's usually fine, because they are freely available installers anyway.

**Private.** The app then needs a GitHub token to read the repository:

1. On GitHub, go to *Settings → Developer settings → Personal access tokens → Fine-grained tokens*.
2. Create a token with access to **only this repository** and permission **Contents: Read-only**.
3. In All in One, open **Settings** and paste the token into **Access token**. It is saved next to the program in `AllInOne.json`.

> Don't build the token into the program, and don't share `AllInOne.json`. Anyone who has the token can read the repository.

A token also lifts GitHub's limit of 60 requests per hour for anonymous users. That can help if many PCs on the same network use the app.

## Building

You need [Rust](https://rustup.rs) with the MSVC toolchain on Windows.

```bat
build.cmd
```

The program is written to `target\release\allinone.exe`. It asks for administrator rights when it starts, because installing drivers and creating restore points need them.

To use a different default repository, change `DEFAULT_REPO` in `src/github.rs`.

## Settings file

Settings are saved in `AllInOne.json`, next to `allinone.exe`:

| Field    | Meaning                                                  |
|----------|----------------------------------------------------------|
| `source` | `Default`, `GitHub` (custom repo) or `Drive`             |
| `repo`   | Custom repository: `owner/name` or a github.com link     |
| `token`  | Optional GitHub token (private repos)                    |
| `link`, `key` | Google Drive folder link and API key                |
| `llm`    | Anthropic API key for Smart Pick                         |

## Project layout

| File             | What it does                                          |
|------------------|-------------------------------------------------------|
| `src/main.rs`    | Window, pages and design                              |
| `src/source.rs`  | Settings, sources and downloads                       |
| `src/github.rs`  | Reads installers from a GitHub repo and its releases  |
| `src/drive.rs`   | Reads installers from a Google Drive folder           |
| `src/install.rs` | Silent install, driver packs, restore point           |
| `src/hw.rs`      | Hardware detection                                    |
| `src/ai.rs`      | Smart Pick                                            |
