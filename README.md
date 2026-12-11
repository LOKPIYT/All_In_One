# All in One

A fast, dark-themed Windows app that pulls your installers and drivers from **GitHub** (default) or a Google Drive folder and installs them in one go. It also has an optional **Smart Pick** button that suggests what your PC needs.

Written in Rust with [`eframe`/`egui`](https://github.com/emilk/egui). Ships as a single portable `.exe`.

> Windows 10 / 11 only. The app asks for administrator rights, because it installs drivers and software.

## 📦 Included Software (18 Installers)

This repository comes pre-loaded with 18 popular installers across 6 categories:

- 🌐 **Browsers** (1): Firefox
- 💬 **Communication** (1): Discord
- 👨‍💻 **Development** (4): Git, .NET SDK, Claude Desktop, Blockbench
- 🎮 **Gaming** (3): Steam, Roblox, Modrinth App
- 🎥 **Media** (1): OBS Studio
- 🛠️ **Utilities** (8): 7-Zip, qBittorrent, WinSCP, CrystalDiskInfo, and more

**See:** [INSTALLER_CATALOG.md](INSTALLER_CATALOG.md) for complete details and descriptions.

---

## Features

- **GitHub by default.** On first start the app connects to this repo and lists installers from two places:
  - files in the `installers/` folder (sub-folders become categories), and
  - assets attached to **Releases** (use this for files over 100 MB; each release becomes a category).
- **Custom source in Settings.** Change the repository, folder and branch, add an access token for a private repo, or switch to a **Google Drive** folder (subfolders up to 3 levels deep become categories). *Reset to default repo* puts it back.
- **Cards UI.** Sidebar categories with counts, search, a card grid, *Select all* / *Select none*, live download progress and install status per item, and a GitHub page that lists everything found in the repo.
- **Drivers first.** Anything in a folder called `Drivers` is installed before the apps.
- **Silent installs.** The app detects the installer framework and uses the right quiet flags:

  | Installer type | Flags |
  | --- | --- |
  | Inno Setup | `/VERYSILENT /NORESTART /SP- /SUPPRESSMSGBOXES` |
  | NSIS | `/S` |
  | WiX Burn | `/quiet /norestart` |
  | Squirrel | `--silent` |
  | `.msi` | `msiexec /i … /passive /norestart` |
  | `.zip` driver packs | extracted, then `pnputil /add-driver *.inf /subdirs /install` |
  | `.msix` | opened with the system installer |

  If the detected flags are rejected, it tries the other dialects. Unknown installers run normally, so you can click through them.
- **Restore point first.** A System Restore point is created before the install queue starts. If it can't be created, the app tells you and carries on.
- **Hardware summary.** On start-up it detects your CPU, GPU(s), RAM, OS version and whether the PC is a laptop. It shows a one-line summary at the top, for example `Ryzen 7 5800X • NVIDIA RTX 4070 • 32 GB RAM • Windows 11 • Desktop`.
- **Smart Pick (optional).** Type a goal such as `Gaming + Discord` and press **Smart Pick for This PC**. A language model pre-selects the matching items and adds a short reason badge to each. You can still change the selection before installing. There is no chat box, and the app never runs scripts supplied by a model.

## How Smart Pick handles your data

Smart Pick is off until you add an LLM API key in **Drive settings**. When you press the button, the app sends only:

- your hardware profile (CPU, GPUs, RAM, OS, architecture, laptop or desktop),
- your goal text,
- the names, categories and IDs of the items in your Drive folder.

Nothing else leaves your PC. The reply is accepted only as strict JSON (`selected_item_ids` and `item_reasons`). Unknown IDs are dropped, reasons are cut to a few words, and item names are treated as untrusted data.

## Setup

### GitHub (default)

1. Put installers in the `installers/` folder of the repo, using sub-folders as categories (name one `Drivers` for driver packages). Files over 100 MB can't be committed, so attach them to a **Release** instead.
2. Start the app. It connects to `LOKPIYT/All_In_One` on its own.
3. Choose what you want and click **Install selected** (click twice to confirm).

**Public repo:** no token needed. GitHub allows 60 unauthenticated API calls per hour per IP, which is plenty.

**Private repo:** open **Settings** and paste an access token. Use a fine-grained personal access token with read-only **Contents** permission on that one repository. Every PC that runs the app needs the token, and it is sent only to `api.github.com`, never to the download host.

### Custom source

Open **Settings** and either edit the GitHub repository, folder and branch, or switch to **Google Drive**:

1. Make a Drive folder with your installers and share it as *Anyone with the link can view*.
2. Create a Google API key with the Drive API enabled.
3. Paste the folder link and the key, then click **Save and load**.

Settings are saved next to the app in `AllInOne.txt`. **Tokens and keys are stored there in plain text**, so don't share that file or commit it (the `.gitignore` already excludes it). Files from an older version (Drive link, key, LLM key) are read automatically and keep using Drive.

## Build from source

Requirements: Windows, [Rust](https://rustup.rs/) (stable) and the MSVC build tools.

```bat
git clone https://github.com/LOKPIYT/All_In_One.git
cd All_In_One
cargo build --release
```

Or just run `build.cmd`. The result is `target\release\allinone.exe`.

The build embeds a manifest that requests administrator rights, and links the C runtime statically (`.cargo/config.toml`), so the `.exe` runs without extra redistributables.

## Project layout

```
src/
  main.rs      UI: splash screen, sidebar, card grid, settings, install queue
  config.rs    settings file (AllInOne.txt) and the default GitHub source
  github.rs    GitHub listing (repo folder + Releases) and downloads
  drive.rs     Google Drive listing, shared download-to-disk helper
  install.rs   framework detection, silent installs, restore point
  hw.rs        hardware and OS detection (sysinfo, WMI, registry)
  ai.rs        Smart Pick: request to the LLM and strict response validation
build.rs       embeds the admin manifest
build.cmd      one-click release build
```

## Safety notes

- Only install files you trust. The app runs whatever is in your repo or Drive folder, with administrator rights, so keep write access to that repo tight.
- Keep your Wi-Fi driver on a USB stick in case a network driver install goes wrong.
- Use restricted tokens and keys (read-only, one repo), and rotate them if they leak.

## License

Add a license of your choice (for example MIT) as `LICENSE`.
