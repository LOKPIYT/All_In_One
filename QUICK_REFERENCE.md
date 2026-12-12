# Quick Reference Guide

## 🚀 New Features Quick Start

### AI Provider Setup
1. Go to **Settings**
2. Under **Smart Pick**, select your AI provider:
   - **Claude** - Best for fast, accurate selections (Anthropic)
   - **GPT** - Good alternative if you have OpenAI credits
   - **Gemini** - Google's offering, also effective
3. Enter your API key
4. Click **Connect**

### Installation Options

#### Restore Points
- **Off by default** - Faster installations
- **Enable** in Settings → Installation Options if you want safety net
- Requires administrator rights
- Windows limits to once per 24 hours

#### Auto-Load
- **On by default** - App loads installers automatically
- **Disable** if you want manual control
- Useful for USB stick deployments

### Installation Controls

#### Cancel Installation
- **Cancel button** appears during installation
- Click once to stop after current file
- Partial installations remain in their state
- Safe to use anytime

#### Progress Tracking
- See real-time download progress (%)
- Watch installation status per item
- Overall progress: "X of Y finished"
- Clear messages at each stage

## 🎨 Branding & Icon

### Application Icon
- Create **icon.ico** in project root (optional)
- Recommended: 256x256 pixels
- Design: Blue (#6280FF) with white squares
- Appears in taskbar and window

### Loading Screen
- Shows app icon design
- Smooth pulsing animation
- Rotating helpful tips
- Professional appearance

## ⚙️ Settings Reference

### Source Options
| Setting | Description |
|---------|-------------|
| Default (GitHub) | Built-in repository |
| Custom GitHub | Your own repository |
| Google Drive | Shared Drive folder |

### AI Providers
| Provider | Model | Speed | Cost |
|----------|-------|-------|------|
| Claude | claude-haiku-5-5 | ⚡ Fast | $ Low |
| GPT | gpt-4o-mini | ⚡ Fast | $ Low |
| Gemini | gemini-2.0-flash-exp | ⚡ Fast | $ Free (beta) |

### Installation Options
| Option | Default | Purpose |
|--------|---------|---------|
| Restore Point | ❌ Off | Create system restore point before install |
| Auto-Load | ✅ On | Load installers automatically on startup |

## 🔑 Keyboard Shortcuts

| Action | Shortcut |
|--------|----------|
| Search | Click search box |
| Select All | Click "Select all" button |
| Select None | Click "Select none" button |
| Settings | Click "Settings" in sidebar |

## 💡 Tips & Tricks

### Smart Pick Best Practices
1. Enter a specific goal (e.g., "Gaming PC with streaming")
2. Let hardware detection finish first (green dot)
3. Review AI selections before installing
4. AI explains why each item was selected

### Installation Best Practices
1. Keep Wi-Fi driver on USB stick
2. Drivers install first automatically
3. Restart after all installations complete
4. Check for items needing restart (yellow warning)

### Troubleshooting

#### AI Not Working
- ✅ Check API key is correct
- ✅ Verify provider is selected
- ✅ Ensure internet connection
- ✅ Check API credits/quota

#### Installation Issues
- ✅ Run as Administrator
- ✅ Disable antivirus temporarily
- ✅ Check disk space
- ✅ Try without restore point

#### Connection Problems
- ✅ Verify repository name
- ✅ Check GitHub token (if private)
- ✅ Test internet connection
- ✅ Check API rate limits

## 📊 Status Indicators

### Dots & Colors
| Color | Meaning |
|-------|---------|
| 🟢 Green | Connected / Complete |
| 🔴 Red | Error / Failed |
| 🔵 Blue | In Progress / Loading |
| 🟡 Yellow | Warning / Restart Needed |

### Item Status
| Status | Meaning |
|--------|---------|
| Downloading X% | Download in progress |
| Installing | Running installer |
| Installed | Successfully installed |
| Restart needed | Installation complete, restart required |
| Failed: ... | Installation failed with reason |
| Opened | File opened (manual install) |

## 🛠️ Advanced Usage

### USB Stick Deployment
1. Enable **Auto-Load** in Settings
2. Configure source (GitHub/Drive)
3. Copy exe to USB stick
4. Boot fresh PC and run

### Private Repository
1. Choose **Custom GitHub**
2. Enter: `owner/repository-name`
3. Create GitHub token (Settings → Developer → Tokens)
4. Paste token in **Access token** field
5. Click **Connect**

### Multiple Installations
1. Disable **Restore Point** for speed
2. Use **Smart Pick** to pre-select
3. Review selections
4. Click **Install selected**
5. Watch progress, cancel if needed

## 📞 Getting Help

### Error Messages
- Read the message carefully - they're specific
- Check the relevant section in this guide
- Verify all settings are correct

### Common Issues
1. **"AI not connected"** → Check API key and internet
2. **"No restore point"** → This is OK, just informational
3. **"Exit code X"** → Installer completed with code
4. **"Restart needed"** → Reboot after all installations

### Best Results
- Always let hardware detection complete
- Use specific goals with Smart Pick
- Review selections before installing
- Keep drivers on USB stick
- Run with administrator rights
