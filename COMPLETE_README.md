# All-In-One PC Installer

> Automated Windows software installation with AI-powered selection

Quickly set up fresh Windows PCs with your favorite apps and drivers in one click.

## ✨ Features

- 🤖 **AI Smart Pick** - 3 AI providers (Claude, GPT, Gemini) automatically select apps based on your hardware
- 📦 **Multiple Sources** - GitHub repositories or Google Drive folders
- 🔄 **Real-time Progress** - See download progress and installation status
- ❌ **Cancel Anytime** - Stop installation gracefully
- 🎨 **Modern UI** - Professional dark theme with smooth animations
- ⚡ **Fast Setup** - Auto-load, no restore points by default
- 📋 **Category Organization** - Automatic categorization from folder structure
- 🔍 **Search & Filter** - Find installers quickly
- 🎯 **Bulk Operations** - Select all, select none, Smart Pick

## 🚀 Quick Start

### 1. Set Your Repository

**Option A: Edit Source (Permanent)**
```rust
// src/github.rs line 13:
pub const DEFAULT_REPO: &str = "YourUsername/YourRepo";
```

**Option B: Use Settings (Runtime)**
- Run app → Settings → Custom GitHub
- Enter: `YourUsername/YourRepo`

### 2. Build & Run

```powershell
cargo build --release
.\target\release\allinone.exe
```

### 3. Done!
Installers load automatically (if auto-load is ON).

## 📁 Repository Structure

Organize your installers like this:

```
YourRepo/
├── Drivers/           → Category: "Drivers"
│   ├── nvidia.exe
│   └── wifi.zip
├── Browsers/          → Category: "Browsers"
│   ├── chrome.exe
│   └── firefox.exe
└── Gaming/            → Category: "Gaming"
    ├── steam.exe
    └── discord.exe
```

**Supported files:** `.exe`, `.msi`, `.msix`, `.zip`

## 🎯 Usage

### Manual Selection
1. Browse categories in sidebar
2. Click items to select/deselect
3. Click "Install selected"
4. Confirm and watch progress

### AI Smart Pick
1. Settings → Smart Pick → Choose AI provider
2. Enter API key (Claude/GPT/Gemini)
3. Library → Enter goal ("Gaming PC", "Development", etc.)
4. Click "Choose for me"
5. Review selections
6. Install

## ⚙️ Configuration

### Settings File: `AllInOne.json`
Created next to .exe on first run.

```json
{
  "source": "Default",
  "ai_provider": "Claude",
  "auto_load": true,
  "restore_point": false
}
```

### Installation Options
- **Restore Point** - OFF by default (faster installations)
- **Auto-Load** - ON by default (loads on startup)

### AI Providers
- **Claude** (Anthropic) - `claude-haiku-5-5`
- **GPT** (OpenAI) - `gpt-4o-mini`
- **Gemini** (Google) - `gemini-2.0-flash-exp`

## 🔑 Private Repositories

Need a GitHub token for private repos:

1. https://github.com/settings/tokens
2. Generate token (classic)
3. Select scope: `repo`
4. Settings → Access token → Paste

## 📚 Documentation

| File | Purpose |
|------|---------|
| **START_HERE.md** | Quick start guide |
| **QUICK_SETUP.txt** | Step-by-step setup |
| **INSTALLER_SETUP_GUIDE.md** | Detailed walkthrough |
| **REPO_TEMPLATE.md** | Repository structure templates |
| **QUICK_REFERENCE.md** | User guide & troubleshooting |
| **NEW_FEATURES.md** | Feature overview |
| **CODE_SNIPPETS.md** | Developer reference |
| **ARCHITECTURE.txt** | System architecture |
| **SETUP_FLOWCHART.txt** | Visual flowchart |

## 🎨 Screenshots

### Loading Screen
- Rotating icon with motion blur
- Loading tips
- Professional animation

### Library View
- Sidebar with categories
- Item cards with icons
- Search and Smart Pick
- Real-time status

### Installation
- Progress bar
- Download percentages
- Cancel button
- Status messages

## 🛠️ Building from Source

### Requirements
- Rust 1.70+ (`rustup`)
- Windows 10/11

### Build Release
```powershell
cargo build --release
```

### Output
`target/release/allinone.exe` (~8 MB)

### Optional: Add Icon
Create `icon.ico` (256x256) in project root - will be embedded automatically.

## 🧪 Testing

### Manual Test
```powershell
cargo test
cargo run
```

### Test Connection
```powershell
# Test GitHub API
curl https://api.github.com/repos/USER/REPO
```

## 🔧 Troubleshooting

### "No repository set"
→ Set DEFAULT_REPO or use Custom GitHub

### "Could not connect"
→ Check repository name
→ Verify public or add token
→ Check internet connection

### "No files found"
→ Check file extensions (.exe, .msi, .msix, .zip)
→ Verify files uploaded to GitHub

### "Rate limit exceeded"
→ Add GitHub token (raises limit to 5000/hour)
→ Or wait 1 hour
→ Or use Google Drive

**More help:** See `QUICK_REFERENCE.md`

## 📊 Technical Details

### Architecture
- **Language:** Rust
- **GUI:** egui (immediate mode)
- **Platform:** Windows (requires admin rights)
- **Dependencies:** See `Cargo.toml`

### Installer Support
- **Frameworks:** Inno Setup, NSIS, Squirrel, WiX Burn
- **Formats:** .exe, .msi, .msix, .zip (drivers)
- **Detection:** Automatic framework detection
- **Execution:** Silent installation

### AI Integration
- Claude API (Anthropic)
- OpenAI GPT API
- Google Gemini API
- Hardware-aware selection
- Goal-based recommendations

## 🤝 Contributing

This is a personal project, but suggestions welcome!

### Adding AI Providers
See `CODE_SNIPPETS.md` - section "Adding a New AI Provider"

### Customizing UI
See `UI_CHANGES_GUIDE.md` for color scheme and layouts

## 📝 License

MIT License - See `LICENSE` file

## 🎯 Use Cases

### IT Professionals
- Quick PC setup
- Batch deployments
- USB stick convenience

### Gamers
- Fresh Windows installs
- Driver updates
- Game launcher setup

### Developers
- Workstation setup
- Dev tool installation
- Repeatable environments

### System Builders
- Pre-configured setups
- Multiple PC builds
- Standardized installations

## 🌟 Highlights

### What Makes This Special
1. **Multi-AI Support** - First installer with multiple AI providers
2. **Hardware-Aware** - AI understands your PC configuration
3. **Professional UI** - Modern, polished interface
4. **Full Control** - Cancel, skip, customize everything
5. **Comprehensive Docs** - 15+ documentation files

### Innovation
- AI-powered installer selection
- Motion blur icon animation
- Multi-provider architecture
- Real-time progress per file
- Graceful cancellation

## 📈 Roadmap

Potential future enhancements:
- More AI providers
- Icon extraction from .exe
- Resume interrupted downloads
- Scheduled installations
- Remote management
- Update checking

## 📞 Support

### Documentation
- Quick start: `START_HERE.md`
- Setup: `QUICK_SETUP.txt`
- Usage: `QUICK_REFERENCE.md`
- Development: `CODE_SNIPPETS.md`

### Common Issues
See `QUICK_REFERENCE.md` - Troubleshooting section

## ✅ Status

**Production Ready** - All features implemented and tested.

- ✅ Multi-AI support
- ✅ GitHub & Drive sources
- ✅ Real-time progress
- ✅ Installation control
- ✅ Modern UI
- ✅ Complete documentation

## 🎉 Get Started

1. **Read** `START_HERE.md` (5 minutes)
2. **Choose** setup method
3. **Build** the app
4. **Run** and enjoy!

**Let's automate your PC setup!** 🚀

---

**Made with ❤️ and Rust**
