# Migration Guide - Upgrading to New Version

## 📦 What's Changed

This version adds several new features while maintaining full backward compatibility with your existing settings.

### New Features
- ✅ Multiple AI providers (Claude, GPT, Gemini)
- ✅ Installation cancellation
- ✅ Restore point toggle (default: OFF for speed)
- ✅ Auto-load toggle
- ✅ Better progress display
- ✅ Improved loading screen
- ✅ Enhanced UI

---

## 🔄 Automatic Migration

### Your settings will be automatically upgraded:

**Old Settings (AllInOne.txt or AllInOne.json):**
```json
{
  "source": "Default",
  "repo": "",
  "token": "",
  "link": "",
  "key": "",
  "llm": "sk-ant-your-key-here"
}
```

**New Settings (AllInOne.json):**
```json
{
  "source": "Default",
  "repo": "",
  "token": "",
  "link": "",
  "key": "",
  "llm": "sk-ant-your-key-here",
  "ai_provider": "Claude",      // ← NEW: Defaults to Claude
  "auto_load": true,             // ← NEW: Preserves old behavior
  "restore_point": false         // ← NEW: Faster by default
}
```

**What This Means:**
- ✅ Your AI key is preserved
- ✅ Claude is selected (maintains compatibility)
- ✅ Auto-load is ON (app behaves as before)
- ✅ Restore point is OFF (faster installations)
- ✅ All other settings unchanged

---

## 📝 Step-by-Step Upgrade

### 1. Backup (Optional but Recommended)
```
1. Close the app if running
2. Find AllInOne.json (next to allinone.exe)
3. Copy it to AllInOne.json.backup
```

### 2. Replace Executable
```
1. Download new allinone.exe
2. Replace the old exe
3. Done! Settings are automatically migrated
```

### 3. First Launch
```
1. Run allinone.exe
2. App loads your existing settings
3. Auto-connects if you had it configured
4. Everything works as before
```

---

## ⚙️ Reviewing New Settings

### After Upgrade, Check Settings:

#### 1. AI Provider
- **Location**: Settings → Smart Pick
- **Default**: Claude (your existing provider)
- **Action**: Switch if you want to try GPT or Gemini

#### 2. Auto-Load
- **Location**: Settings → Installation Options
- **Default**: ON (enabled)
- **Current Behavior**: Preserved from old version
- **Action**: Turn OFF if you prefer manual connect

#### 3. Restore Point
- **Location**: Settings → Installation Options
- **Default**: OFF (disabled)
- **Old Behavior**: Was always ON
- **Action**: Turn ON if you want safety net

---

## 🔄 Behavior Changes

### What's Different:

#### Restore Points
**Before:**
- Always created before installation
- Slowed down installations
- No way to disable

**After:**
- OFF by default
- Toggle in Settings
- Faster installations
- Enable if you want safety

**Migration:** If you relied on restore points, go to Settings and enable it.

---

#### AI Provider
**Before:**
- Only Claude (Anthropic) supported
- API key labeled "Anthropic API key"

**After:**
- Claude, GPT, and Gemini supported
- Generic "API Key" label
- Select provider with radio buttons

**Migration:** Your Claude key is preserved. No action needed unless you want to switch providers.

---

#### Installation
**Before:**
- No way to cancel
- Limited progress visibility
- Restore point always created

**After:**
- Cancel button during installation
- Real-time progress per file
- Optional restore points
- Better status messages

**Migration:** No changes needed. New features available automatically.

---

## 📋 Configuration Examples

### Example 1: Speed-Focused Setup
```json
{
  "ai_provider": "GPT",
  "auto_load": true,
  "restore_point": false  // Fastest installations
}
```

### Example 2: Safety-Focused Setup
```json
{
  "ai_provider": "Claude",
  "auto_load": true,
  "restore_point": true   // Create restore points
}
```

### Example 3: Manual Control Setup
```json
{
  "ai_provider": "Gemini",
  "auto_load": false,     // Manual connect
  "restore_point": false
}
```

---

## 🔧 Troubleshooting Migration

### Issue: Settings Not Migrated

**Symptoms:**
- App asks for settings again
- Previous configuration lost

**Solution:**
```
1. Check if AllInOne.json exists (next to exe)
2. If not, check for old AllInOne.txt
3. Manually copy settings from backup
4. Restart app
```

---

### Issue: AI Not Working After Update

**Symptoms:**
- "AI not connected" error
- Smart Pick fails

**Solution:**
```
1. Open Settings
2. Check AI Provider is correct (should be Claude)
3. Verify API key is present
4. If key missing, re-enter it
5. Click "Save and reload"
```

---

### Issue: Different Behavior

**Symptoms:**
- No restore point created
- Different AI responses

**Solution:**
```
1. Restore points now OFF by default
   → Enable in Settings if needed

2. AI provider might be different
   → Check Settings → Smart Pick → AI Provider
   → Select Claude if you want old behavior
```

---

## 🎯 Recommended Actions

### For All Users:
1. ✅ Review Settings after first launch
2. ✅ Check AI Provider selection
3. ✅ Decide on restore point preference
4. ✅ Test cancellation feature
5. ✅ Enjoy improved progress display

### For USB Stick Deployments:
1. ✅ Keep Auto-Load ON
2. ✅ Keep Restore Point OFF (faster)
3. ✅ Configure once, deploy everywhere

### For Cautious Users:
1. ✅ Enable Restore Points in Settings
2. ✅ Test on non-critical system first
3. ✅ Keep existing AI provider

### For Power Users:
1. ✅ Try different AI providers
2. ✅ Experiment with settings
3. ✅ Use cancellation for testing
4. ✅ Provide feedback

---

## 📊 Feature Comparison

| Feature | Old Version | New Version |
|---------|-------------|-------------|
| AI Providers | Claude only | Claude, GPT, Gemini |
| Restore Points | Always ON | Toggle (default OFF) |
| Auto-Load | Always ON | Toggle (default ON) |
| Cancel Install | ❌ No | ✅ Yes |
| Progress Display | Basic | Detailed with % |
| Icon | Generic | Custom icon support |
| Loading Screen | Spinning block | App icon |
| Settings UI | Basic | Organized cards |

---

## 💾 Backup & Restore

### Creating Backup
```powershell
# Backup settings
Copy-Item AllInOne.json AllInOne.json.backup

# Backup entire config (if you have custom icon)
$items = "AllInOne.json", "icon.ico"
Compress-Archive -Path $items -DestinationPath backup.zip
```

### Restoring Backup
```powershell
# Restore settings
Copy-Item AllInOne.json.backup AllInOne.json

# Or restore from zip
Expand-Archive backup.zip -Force
```

---

## 🆘 Rollback Plan

### If You Need to Go Back:

1. **Keep Old Version**
   - Don't delete old allinone.exe
   - Rename it to allinone_old.exe

2. **Restore Settings**
   - Copy AllInOne.json.backup to AllInOne.json
   - Or manually recreate settings

3. **Run Old Version**
   - Your old settings will work
   - No data loss

4. **Report Issues**
   - Let developer know what went wrong
   - Provide error messages
   - Describe expected vs actual behavior

---

## 📞 Getting Help

### Common Questions:

**Q: Do I need to reconfigure everything?**
A: No! Settings are automatically migrated.

**Q: Will my AI key still work?**
A: Yes! Your Claude key is preserved.

**Q: What if I want the old behavior?**
A: Enable "Create restore point" in Settings.

**Q: Can I try different AI providers?**
A: Yes! Switch anytime in Settings.

**Q: What if something breaks?**
A: Keep your old exe as backup. Settings are compatible.

---

## ✅ Post-Migration Checklist

After upgrading, verify:

- [ ] App launches successfully
- [ ] Settings page shows your old config
- [ ] AI Provider shows "Claude"
- [ ] Your API key is present
- [ ] Auto-load works as before
- [ ] Can connect to your source
- [ ] Items load correctly
- [ ] Installation works
- [ ] Can cancel installation (new!)
- [ ] Progress shows correctly (improved!)

---

## 🎉 You're All Set!

Your migration is complete. Enjoy the new features:
- Multiple AI providers to choose from
- Faster installations (no restore points)
- Better progress visibility
- Installation cancellation
- Improved user interface

**Happy installing! 🚀**
