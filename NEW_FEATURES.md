# New Features Added

## 🎨 Icon & Branding
- **Real Application Icon**: The app now uses a custom icon throughout (taskbar, window title)
- **Updated Loading Animation**: Loading screen now displays the actual app icon with smooth animations
- **Icon Setup**: Create an `icon.ico` file in the project root (256x256 or 128x128) with your design
  - The icon should match the blue square design in the app (blue background #6280FF with white squares)
  - Use any icon editor or online converter to create the .ico file
  - The build system will automatically embed it

## 🤖 Multi-AI Provider Support
- **Multiple AI Providers**: Choose from Claude (Anthropic), GPT (OpenAI), or Gemini (Google)
- **Provider Selection**: Easy toggle in Settings to switch between AI providers
- **Error Handling**: Clear error messages when AI is not connected or API key is missing
- **Unified Smart Pick**: All providers use the same hardware detection and selection logic

### Supported AI Providers:
1. **Claude** (Anthropic) - `claude-haiku-5-5` model
2. **GPT** (OpenAI) - `gpt-4o-mini` model  
3. **Gemini** (Google) - `gemini-2.0-flash-exp` model

## ⚙️ Installation Controls

### Restore Point Toggle
- **Optional Restore Point**: Create system restore point is now optional (default: OFF)
- Saves time on repeated installations
- Still available as checkbox in Settings for users who want the safety net

### Auto-Load Settings
- **Auto-Load on Startup**: Toggle to automatically load installers when app starts (default: ON)
- Useful for USB stick deployments where you want immediate loading
- Can be disabled in Settings if you prefer manual connection

### Installation Progress & Control
- **Real-Time Progress**: See actual progress during installation with live updates
- **Cancel Anytime**: New Cancel button during installation to stop the process
- **Clearer Status Messages**: Better feedback about what's happening at each stage

## 📊 Progress Improvements
- **Better Progress Bar**: Shows actual completion (X of Y finished)
- **Download Progress**: Individual file download progress shown as percentage
- **Status Updates**: Each installer shows its current state (Downloading, Installing, Installed, etc.)

## 🎛️ Settings Enhancements
- **AI Provider Selection**: Radio buttons to choose your preferred AI provider
- **Installation Options Card**: New dedicated section for installation preferences
  - Restore point toggle with explanation
  - Auto-load toggle with description
- **Better Labeling**: All API keys now labeled generically (not provider-specific)

## 🚀 Usage

### First Time Setup
1. Create an `icon.ico` file in the project root (optional but recommended)
2. Open Settings
3. Choose your installer source (GitHub/Drive)
4. Select your AI provider (Claude/GPT/Gemini)
5. Enter your AI API key
6. Configure installation preferences:
   - Enable/disable restore points
   - Enable/disable auto-load
7. Click "Connect"

### Installation Flow
1. Select installers from the library
2. Click "Install selected"
3. Confirm the installation
4. Watch real-time progress
5. Cancel anytime if needed

## 📝 Notes

- The restore point feature requires administrator rights
- AI provider selection persists between sessions
- Auto-load works only when source is properly configured
- Cancel during installation stops gracefully after current file
