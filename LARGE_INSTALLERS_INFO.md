# Large Installers (> 100 MB)

GitHub rejects files over 100 MB in commits. These installers are available via **GitHub Releases** instead.

## 📦 Large Installers Hosted on Releases

The following installers are over 100 MB and attached to GitHub Releases:

### Development
- **dotnet-sdk-11.0.101-win-x64.exe** (~180 MB)
  - Microsoft .NET SDK 11
  - Release: `large-installers-dev`

- **Blockbench_x64_5.2.4.exe** (~140 MB)
  - 3D modeling tool for Minecraft
  - Release: `large-installers-dev`

### Communication
- **DiscordSetup.exe** (~150 MB)
  - Voice and text chat platform
  - Release: `large-installers-communication`

### Media
- **OBS-Studio-33.0.3-Windows-x64-Installer.exe** (~135 MB)
  - Streaming and recording software
  - Release: `large-installers-media`

### Utilities
- **Aula Hub Setup 1.1.22.exe** (~115 MB)
  - Gaming keyboard configuration software
  - Release: `large-installers-utilities`

---

## ✅ How the App Handles These

**Automatic:** The All_In_One app automatically:
1. Scans GitHub Releases for attached installers
2. Lists them in categories (by release title)
3. Downloads and installs them like normal

**No manual work needed** - just attach files to releases and the app finds them!

---

## 📤 For Maintainers: How to Upload Large Files

### Create a Release

1. **Go to Releases:**
   https://github.com/LOKPIYT/All_In_One/releases

2. **Click "Draft a new release"**

3. **Configure:**
   - **Tag:** `large-installers-dev` (or appropriate category)
   - **Title:** `Development` (this becomes the category name in app)
   - **Description:** Optional description

4. **Attach Files:**
   - Drag and drop large installer files
   - GitHub accepts up to 2 GB per file

5. **Publish**

### Directory Structure for Large Files

Locally stored at: `C:\Users\Windows 25H2\OneDrive\Desktop\All_In_One_Large_Installers`

**Files in this folder:**
- dotnet-sdk-11.0.101-win-x64.exe
- OBS-Studio-33.0.3-Windows-x64-Installer.exe
- DiscordSetup.exe
- Aula Hub Setup 1.1.22.exe
- Blockbench_x64_5.2.4.exe

---

## 🔄 Release Organization

Releases are organized by category:

| Release Tag | Title | Installers |
|-------------|-------|------------|
| `large-installers-dev` | Development | .NET SDK, Blockbench |
| `large-installers-communication` | Communication | Discord |
| `large-installers-media` | Media | OBS Studio |
| `large-installers-utilities` | Utilities | Aula Hub |

**Multiple files per release:** You can attach multiple installers to one release - they'll all show in that category.

---

## ✨ Benefits of Using Releases

1. **No Git Bloat:** Repository stays fast and lightweight
2. **Unlimited Size:** GitHub allows 2 GB per file in releases
3. **Fast Downloads:** Direct CDN downloads
4. **Version History:** Easy to update and track versions
5. **Automatic Integration:** App reads releases automatically

---

## 🚀 Quick Upload Command

You can use GitHub CLI to upload programmatically:

```bash
# Install gh CLI first: https://cli.github.com/

# Create release and upload files
gh release create large-installers-dev \
  --title "Development Tools" \
  --notes "Large development installers over 100 MB" \
  "dotnet-sdk-11.0.101-win-x64.exe" \
  "Blockbench_x64_5.2.4.exe"
```

---

## 📝 Notes

- **Small installers (< 100 MB)** are committed to `installers/` folders
- **Large installers (> 100 MB)** are attached to GitHub Releases
- Both appear seamlessly in the All_In_One app
- Users don't see any difference in the UI

---

**Large files location:** `C:\Users\Windows 25H2\OneDrive\Desktop\All_In_One_Large_Installers`
