# Installer Setup Guide - Complete Walkthrough

## 🎯 Goal
Get your installers showing in the All-In-One app.

---

## 📦 Step-by-Step Setup

### Method 1: Quick Start with Existing Repository

If you already have a repository at `LOKPIYT/All_In_One`:

1. **Build the app** (default is already set):
   ```powershell
   cargo build --release
   ```

2. **Run the app**:
   ```powershell
   .\target\release\allinone.exe
   ```

3. **Wait for auto-load** (or click Connect in Settings)

4. **Done!** Your installers should appear.

---

### Method 2: Use Your Own Repository

#### Step 1: Create GitHub Repository

1. Go to https://github.com/new
2. Repository name: `PC-Installers` (or any name)
3. Set to **Public** (or Private with token)
4. Click **Create repository**

#### Step 2: Organize Your Installers

Create this structure locally:

```
PC-Installers/
├── Drivers/
│   ├── NVIDIA_Driver.exe
│   ├── AMD_Chipset.exe
│   └── Realtek_Audio.zip
│
├── Browsers/
│   ├── Chrome.exe
│   ├── Firefox.exe
│   └── Edge.exe
│
├── Communication/
│   ├── Discord.exe
│   ├── Slack.msi
│   └── Teams.exe
│
├── Development/
│   ├── VSCode.exe
│   ├── Git.exe
│   └── NodeJS.msi
│
└── Gaming/
    ├── Steam.exe
    ├── Epic.msi
    └── GOG.exe
```

#### Step 3: Upload to GitHub

**Option A: Via Git (Recommended)**
```bash
cd /path/to/PC-Installers
git init
git add .
git commit -m "Initial commit with installers"
git branch -M main
git remote add origin https://github.com/YourUsername/PC-Installers.git
git push -u origin main
```

**Option B: Via GitHub Web Interface**
1. Go to your repository page
2. Click **Add file** → **Upload files**
3. Drag and drop your folders
4. Click **Commit changes**

⚠️ **Note**: GitHub has a 100 MB file size limit for direct uploads. For larger files, see "Method 3" below.

#### Step 4: Configure the App

**Option A: Edit Default Repository (Permanent)**

The default repository is already changed to your repository in the previous edit. If you want a different one:

```rust
// In src/github.rs, line 13:
pub const DEFAULT_REPO: &str = "YourUsername/PC-Installers";
```

Then rebuild:
```powershell
cargo build --release
```

**Option B: Use Custom GitHub (No Rebuild Needed)**

1. Build with current settings:
   ```powershell
   cargo build --release
   ```

2. Run the app:
   ```powershell
   .\target\release\allinone.exe
   ```

3. Click **Settings** in sidebar

4. Under **Source**, select **Custom GitHub**

5. Enter your repository:
   - Format: `YourUsername/PC-Installers`
   - Or full URL: `https://github.com/YourUsername/PC-Installers`

6. Click **Connect**

7. Your installers appear!

---

### Method 3: Large Files via GitHub Releases

For files over 100 MB:

#### Step 1: Create a Release

1. Go to your repository on GitHub
2. Click **Releases** → **Create a new release**
3. Tag: `v1.0.0` (or any version)
4. Title: `Installers v1.0.0`
5. Upload large files as **assets**
6. Click **Publish release**

#### Step 2: What Gets Loaded

The app automatically loads:
- Files in repository folders → Their folder categories
- **Latest release assets** → "Releases" category

Example result:
```
Everything       (15)  ← All items
Drivers          (3)   ← From Drivers/ folder
Apps             (5)   ← From Apps/ folder
Releases         (7)   ← From latest GitHub release
```

---

### Method 4: Google Drive

Perfect for very large files or no GitHub account.

#### Step 1: Organize Drive Folder

1. Create folder: `PC Installers`
2. Add subfolders:
   ```
   PC Installers/
   ├── Drivers/
   ├── Apps/
   └── Games/
   ```
3. Upload your .exe, .msi, .zip files

#### Step 2: Share the Folder

1. Right-click folder → **Share**
2. Click **Change to anyone with the link**
3. Copy the link
   - Example: `https://drive.google.com/drive/folders/1a2b3c4d5e...`

#### Step 3: Get Google API Key

1. Go to: https://console.cloud.google.com/
2. Create a new project (or select existing)
3. Enable **Google Drive API**
4. Create credentials → **API Key**
5. Copy the key

#### Step 4: Configure App

1. Run app, go to **Settings**
2. Select **Google Drive**
3. Paste **Folder link**
4. Paste **API key**
5. Click **Connect**

---

## 🔐 Private Repository Setup

If your repository is private:

#### Step 1: Create GitHub Token

1. Go to: https://github.com/settings/tokens
2. Click **Generate new token (classic)**
3. Name: `All-In-One Access`
4. Expiration: `No expiration` (or your preference)
5. Select scopes:
   - ✅ `repo` (Full control of private repositories)
6. Click **Generate token**
7. **Copy the token** (you won't see it again!)

#### Step 2: Add Token to App

1. Run app, go to **Settings**
2. Under **Source**, choose source type
3. Paste token in **Access token** field
4. Click **Connect**

---

## 📋 Supported File Types

The app recognizes these installer formats:

| Extension | Type | Example |
|-----------|------|---------|
| `.exe` | Executable | Chrome.exe, Steam.exe |
| `.msi` | Windows Installer | Office.msi, Python.msi |
| `.msix` | Modern Windows App | Terminal.msix |
| `.zip` | Driver Package | NVIDIA_Driver.zip |

**All other files are ignored.**

---

## 🎨 How Categories Work

### Automatic Categories
- **Folder name** = **Category name**
- Files in root = "General" category
- Nested folders supported (max 3 levels)

### Examples:

```
Repo structure:              App categories:
├── Drivers/                 → Drivers (3 items)
│   ├── nvidia.exe
│   ├── amd.exe
│   └── wifi.zip
├── Web Browsers/            → Web Browsers (2 items)
│   ├── chrome.exe
│   └── firefox.exe
└── discord.exe              → General (1 item)
```

### Special Categories:

- **Everything** - Shows all items (always present)
- **Releases** - GitHub release assets (if any)

---

## 🚀 Testing Your Setup

### Quick Test:

1. **Build and run**:
   ```powershell
   cargo build --release
   .\target\release\allinone.exe
   ```

2. **Check loading screen**:
   - See rotating icon
   - See "Connecting to..." message

3. **Check sidebar**:
   - Should see "Everything"
   - Should see your categories
   - Should see item counts

4. **Check library**:
   - Should see installer cards
   - Should see file names
   - Should see sizes

### Troubleshooting Tests:

**Test Connection:**
```powershell
# Test GitHub API manually
curl https://api.github.com/repos/YourUsername/YourRepo
```

**Expected Response:**
```json
{
  "name": "YourRepo",
  "full_name": "YourUsername/YourRepo",
  "private": false,
  ...
}
```

**Test File Listing:**
```powershell
# List repository contents
curl https://api.github.com/repos/YourUsername/YourRepo/git/trees/main?recursive=1
```

---

## 📊 Sample Repository Templates

### Template 1: Gaming PC
```
Gaming-PC-Setup/
├── Drivers/
│   ├── NVIDIA_Driver.exe
│   ├── Chipset.exe
│   └── Audio.exe
├── Gaming/
│   ├── Steam.exe
│   ├── Epic.msi
│   ├── GOG.exe
│   └── Discord.exe
├── Utilities/
│   ├── 7zip.exe
│   ├── VLC.exe
│   └── Chrome.exe
└── Peripherals/
    ├── Logitech_GHub.exe
    ├── Razer_Synapse.exe
    └── Corsair_iCUE.exe
```

### Template 2: Developer Workstation
```
Dev-Setup/
├── Drivers/
│   └── Chipset.exe
├── IDEs/
│   ├── VSCode.exe
│   ├── PyCharm.exe
│   └── IntelliJ.exe
├── Version Control/
│   ├── Git.exe
│   └── GitHub_Desktop.exe
├── Languages/
│   ├── Python.exe
│   ├── NodeJS.msi
│   └── JDK.msi
└── Tools/
    ├── Docker_Desktop.exe
    ├── Postman.exe
    └── Terminal.msix
```

### Template 3: Office/Business
```
Office-Setup/
├── Drivers/
│   ├── Printer.exe
│   └── Scanner.exe
├── Office/
│   ├── Office365.exe
│   ├── Acrobat.exe
│   └── LibreOffice.msi
├── Communication/
│   ├── Teams.exe
│   ├── Zoom.exe
│   └── Slack.msi
└── Utilities/
    ├── 7zip.exe
    ├── Chrome.exe
    └── Notepad++.exe
```

---

## 🎯 Best Practices

### 1. Naming Conventions
✅ Good:
- `Chrome_Installer.exe`
- `NVIDIA_Driver_v550.exe`
- `Discord_Latest.exe`

❌ Avoid:
- `setup.exe` (too generic)
- `installer (1).exe` (confusing)
- `app-v2-final-FINAL.exe` (messy)

### 2. Version Management
Consider including versions:
- `VSCode_v1.85.exe`
- `Git_v2.43.exe`
- `Chrome_v120.exe`

Or use GitHub releases for versioning:
- Release v1.0.0 → Old installers
- Release v2.0.0 → Updated installers

### 3. Size Optimization
- Keep small files (< 100 MB) in repository
- Use releases for large files (> 100 MB)
- Compress when possible (.zip drivers)

### 4. Organization Tips
- Group by function, not by size
- Use clear folder names
- Don't nest too deep (max 3 levels)
- Keep related items together

### 5. Maintenance
- Update installers regularly
- Remove old versions
- Test after updates
- Document versions in README

---

## 🔧 Advanced Configuration

### Multiple Repositories

Switch between repositories without rebuilding:

1. Use **Custom GitHub** in Settings
2. Enter different repo for each PC type
3. Save as different configs

### Branch Selection

Specify a branch:
```
YourUsername/YourRepo/tree/develop
```

The app will use the `develop` branch instead of default.

### Private + Public Mix

1. Public repo for common apps
2. Private repo for licensed software
3. Switch in Settings as needed

---

## 📞 Getting Help

### Common Issues:

**"No repository set"**
→ Set DEFAULT_REPO or use Custom GitHub

**"Could not connect"**
→ Check repository name
→ Verify it's public or add token
→ Test with curl command

**"No files found"**
→ Check file extensions
→ Verify files are committed
→ Check folder structure

**Rate limit exceeded**
→ Add GitHub token (increases limit)
→ Wait an hour
→ Use Google Drive instead

**Files too large**
→ Use GitHub Releases (up to 2 GB)
→ Use Google Drive (unlimited)
→ Split into multiple files

---

## ✅ Verification Checklist

Before deploying:

- [ ] Repository created and populated
- [ ] Files are .exe, .msi, .msix, or .zip
- [ ] Folders organized logically
- [ ] Repository is public (or token ready)
- [ ] Default repo set (or will use Custom)
- [ ] App builds successfully
- [ ] Can connect and see installers
- [ ] Categories appear correctly
- [ ] File sizes shown accurately
- [ ] Can select and install items

---

## 🎉 You're Ready!

Your installer repository is set up. Now you can:
- ✅ Build the app
- ✅ Connect to your repository
- ✅ See all your installers
- ✅ Use Smart Pick with AI
- ✅ Install with one click

**Happy installing!** 🚀
