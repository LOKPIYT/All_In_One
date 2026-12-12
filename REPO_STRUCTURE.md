# Repository Structure for Installers

Your GitHub repository needs to contain installer files in this structure:

```
LOKPIYT/All_In_One/
├── Browsers/
│   ├── Chrome.exe
│   └── Firefox.exe
├── Drivers/
│   ├── NVIDIA.exe
│   └── AMD.exe
├── Apps/
│   ├── Discord.exe
│   ├── Spotify.exe
│   └── VLC.exe
├── Development/
│   ├── VSCode.exe
│   ├── Git.exe
│   └── Python.exe
└── README.md
```

## How It Works

1. **Folder names become categories** - Each folder (Browsers, Drivers, Apps, etc.) shows as a category in the app
2. **Supported file types**: `.exe`, `.msi`, `.msix`, `.zip`
3. **Files in root** - Any installers in the root directory go into "General" category
4. **GitHub Releases** - Files attached to your latest GitHub release appear in "Releases" category (use this for files over 100MB)

## Quick Setup

1. Create folders in your repo for each category you want
2. Upload installer files to those folders
3. For large files (>100MB), create a GitHub Release and attach them
4. The app will automatically find and list all installers

## Example Minimal Setup

If you just want to test, create one folder with one file:
```
Apps/
└── Notepad++.exe
```

That's it! The app will show "Apps" category with "Notepad++" installer.
