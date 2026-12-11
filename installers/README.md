# Installers

Place your installer files in the category folders below. Each folder becomes a category in the app.

## Directory Structure

- **Drivers/** - Hardware drivers (installed first)
- **Browsers/** - Web browsers
- **Media/** - Media players, codecs, editors
- **Utilities/** - System utilities and tools

You can create additional folders for other categories.

## File Size Limits

- Files **under 100 MB**: commit directly to this folder
- Files **over 100 MB**: attach to a GitHub Release instead (each release becomes a category)

## Supported Formats

- `.exe` - Inno Setup, NSIS, WiX Burn, Squirrel
- `.msi` - Windows Installer packages
- `.msix` - Modern Windows packages
- `.zip` - Driver packs (extracted and installed via pnputil)

The app detects the installer type and uses silent install flags automatically.
