# All_In_One Project Structure

This document outlines the complete structure of the All_In_One installer application.

## Repository Overview

**Name:** All_In_One  
**GitHub:** LOKPIYT/All_In_One  
**Language:** Rust (edition 2021)  
**UI Framework:** eframe/egui  
**Target:** Windows 10/11

## Directory Structure

```
All_In_One/
├── .cargo/
│   └── config.toml              # Cargo configuration (static MSVC runtime)
├── .github/
│   └── workflows/
│       └── build.yml            # GitHub Actions build workflow
├── installers/                  # Installer files directory
│   ├── Browsers/               # Browser installers category
│   │   └── .gitkeep
│   ├── Drivers/                # Driver packages (installed first)
│   │   └── .gitkeep
│   ├── Media/                  # Media applications
│   │   └── .gitkeep
│   ├── Utilities/              # System utilities
│   │   └── .gitkeep
│   └── README.md               # Installer organization guide
├── src/                        # Source code
│   ├── main.rs                 # UI: splash, sidebar, cards, settings, install queue
│   ├── config.rs               # Settings management (AllInOne.txt)
│   ├── github.rs               # GitHub API integration & downloads
│   ├── drive.rs                # Google Drive integration & downloads
│   ├── install.rs              # Installer detection & silent installation
│   ├── hw.rs                   # Hardware detection (CPU, GPU, RAM, OS)
│   └── ai.rs                   # Smart Pick LLM integration
├── target/                     # Build output (ignored by Git)
├── .gitignore                  # Git ignore rules
├── build.cmd                   # One-click build script
├── build.rs                    # Build script (embeds admin manifest)
├── Cargo.lock                  # Dependency lock file
├── Cargo.toml                  # Project manifest & dependencies
├── CONTRIBUTING.md             # Contribution guidelines
├── LICENSE                     # MIT License
├── PROJECT_STRUCTURE.md        # This file
└── README.md                   # Main documentation

```

## Key Components

### Source Files

1. **main.rs** - Main application UI and state management
   - Splash screen with hardware summary
   - Sidebar with categories and counts
   - Card grid with installers
   - Search functionality
   - Settings panel
   - Install queue with progress tracking

2. **config.rs** - Configuration management
   - Loads/saves settings to `AllInOne.txt`
   - Handles GitHub and Google Drive source settings
   - API token/key management
   - Default configuration fallback

3. **github.rs** - GitHub integration
   - Lists files from repository folders
   - Fetches releases and attached assets
   - Downloads installers with progress tracking
   - Handles authentication for private repos

4. **drive.rs** - Google Drive integration
   - Lists files from shared Drive folders (up to 3 levels)
   - Downloads files using Drive API
   - Shared download-to-disk helper

5. **install.rs** - Installation engine
   - Detects installer framework (Inno, NSIS, WiX, Squirrel, MSI, MSIX, ZIP)
   - Applies silent install flags automatically
   - Creates System Restore point before installation
   - Handles driver packs with pnputil
   - Manages install queue and status reporting

6. **hw.rs** - Hardware detection
   - CPU model and architecture
   - GPU detection (multiple GPUs supported)
   - RAM capacity
   - Windows version
   - Form factor (laptop vs desktop)

7. **ai.rs** - Smart Pick feature
   - Sends hardware profile and goal to LLM
   - Validates strict JSON response
   - Pre-selects matching installers with reasons
   - Never executes LLM-provided scripts

### Build System

- **build.rs** - Embeds Windows manifest requesting admin rights
- **build.cmd** - Quick build script for release builds
- **.cargo/config.toml** - Static MSVC runtime linking

### CI/CD

- **.github/workflows/build.yml** - Automated builds on tag push
  - Builds release executable
  - Caches dependencies
  - Creates GitHub releases automatically
  - Uploads artifacts

### Installer Organization

The `installers/` folder structure:
- Each subfolder becomes a category in the UI
- `Drivers/` folder is processed first
- Files under 100 MB: commit to repository
- Files over 100 MB: attach to GitHub Releases

Supported formats:
- `.exe` (Inno Setup, NSIS, WiX Burn, Squirrel)
- `.msi` (Windows Installer)
- `.msix` (Modern Windows packages)
- `.zip` (Driver packs)

## Dependencies

### Runtime Dependencies
- `eframe` 0.29 - GUI framework
- `ureq` 2 - HTTP client
- `zip` 2 - ZIP archive handling
- `serde_json` 1 - JSON parsing
- `serde` 1 - Serialization framework
- `sysinfo` 0.31 - System information
- `wmi` 0.13 - Windows Management Instrumentation
- `winreg` 0.52 - Windows Registry access

### Build Dependencies
- `embed-manifest` 1 - Embeds admin elevation manifest

## Configuration File

**Location:** Next to executable as `AllInOne.txt`

**Contents:**
- Source type (GitHub or Google Drive)
- Repository/folder details
- API tokens (stored in plain text - keep secure)
- LLM API key for Smart Pick

## GitHub Setup Instructions

### 1. Create GitHub Repository
```bash
# Go to github.com and create a new repository named "All_In_One"
# Then push this repository:
git remote add origin https://github.com/LOKPIYT/All_In_One.git
git push -u origin main
```

### 2. Add Installers
- Commit files under 100 MB to `installers/` folders
- For larger files, create a Release and attach them as assets

### 3. Enable GitHub Actions
- Actions are automatically enabled with the workflow file
- Create a tag to trigger a release build:
  ```bash
  git tag v1.0.0
  git push origin v1.0.0
  ```

### 4. Configure App
On first run, the app connects to `LOKPIYT/All_In_One` automatically.

For private repositories:
1. Create a fine-grained personal access token with read-only Contents permission
2. Open Settings in the app
3. Paste the token and save

## Building from Source

**Requirements:**
- Windows 10/11
- Rust (stable) via rustup
- MSVC build tools

**Build commands:**
```bash
# Clone
git clone https://github.com/LOKPIYT/All_In_One.git
cd All_In_One

# Build
cargo build --release

# Or use the quick script
build.cmd
```

**Output:** `target\release\allinone.exe` (portable, single-file executable)

## Security Considerations

1. **Installer Trust:** Only install files from trusted sources
2. **API Tokens:** Stored in plain text in `AllInOne.txt` - don't share or commit
3. **Admin Rights:** App requires elevation to install drivers and software
4. **Smart Pick:** Only sends hardware profile and file list, never system data
5. **Driver Backup:** Keep network drivers on USB in case of installation issues

## Next Steps

1. Build the project: `cargo build --release`
2. Create GitHub repository and push
3. Add your installers to the appropriate folders
4. Test the app with your installer collection
5. Create a release for wider distribution

## License

MIT License - See LICENSE file for details
