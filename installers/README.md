# 📦 All_In_One Installers

**Current Collection: 18 Installers Across 6 Categories**

Browse the complete catalog: [INSTALLER_CATALOG.md](../INSTALLER_CATALOG.md)

---

## 📂 Categories

### 🌐 Browsers (1)
Essential web browsers for everyday use
- Firefox - Privacy-focused open-source browser

### 💬 Communication (1)
Stay connected with friends and teams
- Discord - Voice, video, and text chat platform

### 👨‍💻 Development (4)
Tools for developers and creators
- Git - Version control system
- .NET SDK 11 - Microsoft development framework
- Claude Desktop - AI coding assistant
- Blockbench - 3D modeling for Minecraft and low-poly

### 🎮 Gaming (3)
Game platforms and mod managers
- Steam - Largest PC gaming platform
- Roblox - Create and play games
- Modrinth App - Minecraft launcher and mod manager

### 🎥 Media (1)
Content creation and streaming
- OBS Studio - Professional streaming and recording software

### 🛠️ Utilities (8)
Essential system tools and productivity software
- 7-Zip - File compression utility
- qBittorrent - Torrent client
- WinSCP - SFTP/FTP file transfer
- CrystalDiskInfo - Disk health monitoring
- OP Auto Clicker - Automation tool
- Windhawk - Windows customization
- Attack Shark Mouse Software - Gaming mouse config
- Aula Hub - Gaming keyboard config

---

## 🚀 Quick Start

1. Run **All_In_One.exe**
2. Browse categories and select what you need
3. Click **Install selected** (twice to confirm)
4. The app installs everything silently

---

## ⚙️ Technical Details

### Supported Formats
- **`.exe`** - Auto-detects: Inno Setup, NSIS, WiX Burn, Squirrel
- **`.msi`** - Windows Installer packages
- **`.msix`** - Modern Windows packages
- **`.zip`** - Driver packs (auto-extracted, installed via pnputil)

### Installation Features
- ✅ Silent installation with appropriate flags
- ✅ System Restore point created before installation
- ✅ Drivers installed first (if Drivers category exists)
- ✅ Admin rights automatically requested

### File Size Guidelines
- **Under 100 MB:** Commit to Git repository
- **Over 100 MB:** Attach to GitHub Releases

---

## 📋 Complete List

See [INSTALLER_CATALOG.md](../INSTALLER_CATALOG.md) for:
- Detailed descriptions
- Official websites
- File sizes
- Installation recommendations

---

## ➕ Adding More Installers

Want to add more software? See: [HOW_TO_ADD_INSTALLERS.md](../HOW_TO_ADD_INSTALLERS.md)

### Quick Add
```powershell
# Copy installer to appropriate category
Copy-Item "path\to\installer.exe" "installers\[Category]\"

# Commit and push
git add installers/
git commit -m "Add [software name]"
git push
```

### Create New Category
```powershell
# Create folder
mkdir installers/YourCategory

# Add installers
Copy-Item "installer.exe" "installers/YourCategory\"

# Push to repo
git add installers/YourCategory/
git commit -m "Add YourCategory with installers"
git push
```

---

## 🔗 Resources

- **Repository:** https://github.com/LOKPIYT/All_In_One
- **Releases:** https://github.com/LOKPIYT/All_In_One/releases
- **Issues:** https://github.com/LOKPIYT/All_In_One/issues

---

**All software remains property of their respective publishers.**
