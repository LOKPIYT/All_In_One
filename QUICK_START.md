# Quick Start Guide

Get All_In_One up and running in minutes.

## For Users

### Download and Run

1. Go to the [Releases page](https://github.com/LOKPIYT/All_In_One/releases)
2. Download `All_In_One.exe`
3. Run it (Windows will ask for admin rights - required for installing drivers)
4. The app connects to this GitHub repo automatically and shows available installers

### Add Installers

**Option A: Use GitHub (default)**
- The app reads from `installers/` folder and GitHub Releases
- Select what you want and click **Install selected** (click twice to confirm)

**Option B: Use Your Own Source**
1. Click **Settings**
2. Either:
   - Change the GitHub repo, folder, and branch
   - Switch to **Google Drive** (needs a shared folder link and API key)
3. Click **Save and load**

### Smart Pick (optional)

1. Open **Settings** (Drive settings tab)
2. Add an LLM API key (OpenAI, Anthropic, etc.)
3. Type a goal like "Gaming setup + productivity"
4. Click **Smart Pick for This PC**
5. The app pre-selects matching installers based on your hardware
6. Review the selection and install

## For Repository Maintainers

### Setup This Repository

1. **Create the GitHub repository:**
   ```bash
   # Create a new repository on GitHub named "All_In_One"
   # Then from this directory:
   git remote add origin https://github.com/LOKPIYT/All_In_One.git
   git push -u origin main
   ```

2. **Add installers:**
   - Files under 100 MB: commit to `installers/` folders
   - Files over 100 MB: create a Release and attach as assets

3. **Create first release:**
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
   
   GitHub Actions will automatically build and attach the executable.

### Directory Structure for Installers

```
installers/
├── Drivers/        # Installed first
├── Browsers/       # Chrome, Firefox, Edge, etc.
├── Media/          # VLC, media codecs, etc.
└── Utilities/      # 7-Zip, Notepad++, etc.
```

Add more folders to create custom categories.

### Supported Installer Types

- `.exe` - Auto-detects Inno Setup, NSIS, WiX Burn, Squirrel
- `.msi` - Windows Installer packages
- `.msix` - Modern Windows packages  
- `.zip` - Driver packs (extracted and installed via pnputil)

The app uses silent install flags automatically.

## For Developers

### Build from Source

**Requirements:**
- Windows 10 or 11
- [Rust](https://rustup.rs/) (stable)
- MSVC build tools (via Visual Studio or standalone)

**Build:**
```bash
git clone https://github.com/LOKPIYT/All_In_One.git
cd All_In_One
cargo build --release
```

Or just run `build.cmd`.

**Output:** `target\release\allinone.exe`

### Project Structure

- `src/main.rs` - UI and app logic
- `src/github.rs` - GitHub API integration
- `src/drive.rs` - Google Drive integration
- `src/install.rs` - Installer detection & execution
- `src/hw.rs` - Hardware detection
- `src/ai.rs` - Smart Pick LLM feature
- `src/config.rs` - Settings management

See [PROJECT_STRUCTURE.md](PROJECT_STRUCTURE.md) for complete details.

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## Troubleshooting

**App won't start**
- Right-click → Run as Administrator
- Check Windows Defender / antivirus isn't blocking it

**Can't connect to GitHub**
- Check your internet connection
- For private repos, add an access token in Settings
- GitHub has 60 API calls/hour limit without authentication

**Installer fails to run silently**
- The app will retry with different flags
- If detection fails, the installer opens normally (you can click through it)

**Smart Pick not working**
- Add an LLM API key in Settings → Drive settings
- Check the API key has credits/quota
- Verify network connectivity

**Wi-Fi stops working after driver install**
- Keep network drivers on a USB stick as backup
- Use System Restore to roll back (created automatically before installation)

## Next Steps

- Read the full [README.md](README.md) for detailed features
- Check [PROJECT_STRUCTURE.md](PROJECT_STRUCTURE.md) for architecture
- See [CONTRIBUTING.md](CONTRIBUTING.md) to contribute

## Support

- Open an [Issue](https://github.com/LOKPIYT/All_In_One/issues) for bugs
- Check existing issues before creating new ones
- Include your Windows version and hardware when reporting problems
