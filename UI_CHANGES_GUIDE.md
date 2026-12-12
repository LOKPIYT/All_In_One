# UI Changes Visual Guide

## 🎨 Loading Screen

### Before
```
┌────────────────────────────────────┐
│                                    │
│         [Spinning Block]           │
│         ● ● ●  Loading             │
│                                    │
│    "Connecting to GitHub"          │
│    "Tip: Drivers are installed..."│
│                                    │
└────────────────────────────────────┘
```

### After
```
┌────────────────────────────────────┐
│                                    │
│    [Rotating App Icon 🔄]          │
│    [Motion Blur Effect]            │
│         ● ● ●  Loading             │
│                                    │
│    "Connecting to GitHub"          │
│    "Tip: Drivers are installed..."│
│                                    │
└────────────────────────────────────┘
```

**Changes:**
- Replaced spinning block with actual app icon
- Full 360° continuous rotation
- Motion blur trail effect (8 layers)
- Soft glow effect around icon
- More professional appearance
- Consistent with app branding

---

## ⚙️ Settings Page

### Smart Pick Section - Before
```
┌──────────────────────────────────────────┐
│ Smart Pick                               │
│ Optional. Lets AI pre-select...          │
│                                          │
│ Anthropic API key                        │
│ [sk-ant-...              ]               │
│                                          │
│ Smart Pick sends only your hardware...   │
└──────────────────────────────────────────┘
```

### Smart Pick Section - After
```
┌──────────────────────────────────────────┐
│ Smart Pick                               │
│ Optional. Lets AI pre-select...          │
│                                          │
│ AI Provider                              │
│ ○ Claude (Anthropic)                     │
│ ○ GPT (OpenAI)                           │
│ ○ Gemini (Google)                        │
│                                          │
│ API Key                                  │
│ [Enter your AI API key    ]              │
│                                          │
│ Smart Pick sends only your hardware...   │
└──────────────────────────────────────────┘
```

**Changes:**
- Added AI provider selection (radio buttons)
- Generic "API Key" label (not provider-specific)
- Clear provider names with company labels
- Better organization

---

### New Section: Installation Options
```
┌──────────────────────────────────────────┐
│ Installation Options                     │
│                                          │
│ ☐ Create restore point before install   │
│   Windows may limit restore points to    │
│   once per 24 hours. Requires admin.     │
│                                          │
│ ☑ Auto-load installers on startup        │
│   When enabled, the app will auto-       │
│   matically connect and load installers. │
│                                          │
└──────────────────────────────────────────┘
```

**Features:**
- Restore point checkbox (default: OFF)
- Auto-load checkbox (default: ON)
- Clear explanatory text for each
- Grouped in dedicated card

---

## 📦 Installation Bottom Bar

### Before (Not Installing)
```
┌────────────────────────────────────────────────┐
│ 5 selected                                     │
│ 150 MB to download        [Install selected]   │
└────────────────────────────────────────────────┘
```

### After (Not Installing)
```
┌────────────────────────────────────────────────┐
│ 5 selected                                     │
│ 150 MB to download        [Install selected]   │
└────────────────────────────────────────────────┘
```
(Same - no changes when not installing)

---

### Before (Installing)
```
┌────────────────────────────────────────────────┐
│ [████████████░░░░░░░░░░░] 2 of 5 finished     │
└────────────────────────────────────────────────┘
```

### After (Installing)
```
┌────────────────────────────────────────────────┐
│ [████████████░░░░░░░░░░░] 2 of 5 finished     │
│                                      [Cancel]  │
└────────────────────────────────────────────────┘
```

**Changes:**
- Added prominent Cancel button
- Red color for visibility
- Click to stop installation gracefully
- Button appears only during installation

---

## 📋 Item Cards

### Status Display Updates

#### Before
```
┌────────────────────────────────────────────┐
│ [A] Discord              [✓]               │
│     App · EXE · 95.5 MB                    │
│                          Installed         │
└────────────────────────────────────────────┘
```

#### After
```
┌────────────────────────────────────────────┐
│ [D] Discord              [✓]               │
│     App · EXE · 95.5 MB                    │
│                    [Installed] ✓           │
└────────────────────────────────────────────┘
```

#### During Download
```
┌────────────────────────────────────────────┐
│ [D] Discord              [✓]               │
│     App · EXE · 95.5 MB                    │
│           [████████░░] 85% | Downloading   │
└────────────────────────────────────────────┘
```

**Features:**
- Real-time download progress bar
- Percentage display
- Color-coded status badges
- Clear visual feedback

---

## 🎨 Color-Coded Status

### Status Colors Reference

#### Success States (Green)
```
[Installed] ✓
[Nothing to update]
```

#### Warning States (Yellow)
```
[Restart needed] ⚠
```

#### Error States (Red)
```
[Failed: reason] ✗
```

#### In Progress (Blue)
```
[Downloading 45%]
[Installing]
```

#### Neutral States (Gray)
```
[Opened]
[Exit code 0]
```

---

## 🔄 Smart Pick Experience

### Before Selection
```
┌────────────────────────────────────────────────┐
│ ✨ Smart Pick                                  │
│ [What is this PC for?    ] [Choose for me]    │
└────────────────────────────────────────────────┘

[Items with no badges or reasons]
```

### After Selection
```
┌────────────────────────────────────────────────┐
│ ✨ Smart Pick                                  │
│ [Gaming + Discord        ] [Choose for me]    │
└────────────────────────────────────────────────┘

[✓] Discord     [matches goal]
[✓] Steam       [gaming platform]
[ ] Adobe       
[✓] NVIDIA      [GPU driver]
```

**Changes:**
- Items show selection reasons in badges
- Clear why AI picked each item
- Truncated to 9 words max
- Color-coded badge

---

## 📱 Responsive Layout

### Narrow Window
```
┌─────────────────────┐
│ ☰ All in One        │
├─────────────────────┤
│ Everything      (12)│
│ Drivers         (3) │
│ Apps           (9)  │
│                     │
│ Settings            │
├─────────────────────┤
│ [Item 1]            │
│ [Item 2]            │
│ [Item 3]            │
├─────────────────────┤
│ 3 selected          │
│ [Install]  [Cancel] │
└─────────────────────┘
```

### Wide Window
```
┌──────────────────────────────────────────────────────────┐
│ ⬛ All in One                                             │
├───────────┬──────────────────────────────────────────────┤
│ Everything│ Everything                                   │
│    (12)   │ 🖥️ AMD Ryzen 7 · 32GB · Windows 11 · RTX    │
│           │                                              │
│ Drivers   │ [Search apps and drivers...]  [All] [None]  │
│    (3)    │                                              │
│           │ ✨ Smart Pick [Gaming PC...] [Choose for me] │
│ Apps      │                                              │
│    (9)    │ [Item 1 ───────────────────────] [✓]        │
│           │ [Item 2 ───────────────────────] [ ]        │
│ Settings  │ [Item 3 ───────────────────────] [✓]        │
│           │                                              │
├───────────┴──────────────────────────────────────────────┤
│ 3 selected · 150 MB to download    [Install selected]   │
└──────────────────────────────────────────────────────────┘
```

---

## 💡 Visual Feedback

### Loading States

#### Connecting
```
🔵 Connecting to GitHub...
   [Animated dots]
```

#### Success
```
🟢 Loaded 15 items from repository
```

#### Error
```
🔴 Could not connect: Invalid repository name
```

### Progress Indicators

#### Indeterminate (Spinner)
```
⚡ Smart Pick is choosing... [spinning]
```

#### Determinate (Progress Bar)
```
[████████████░░░░░░░░] 60% (3 of 5 finished)
```

---

## 🎯 Hover Effects

### Buttons
- **Normal**: Accent color (#6280FF)
- **Hover**: Slightly brighter accent
- **Pressed**: Darker accent
- **Disabled**: Gray with 50% opacity

### Cards
- **Normal**: Dark surface color
- **Hover**: Slightly elevated (lighter)
- **Selected**: Blue tint background
- **Selected + Hover**: Brighter blue tint

### Interactive Elements
- **Cursor**: Changes to pointing hand
- **Highlight**: Smooth transition
- **Feedback**: Immediate visual response

---

## 📐 Spacing & Layout

### Card Spacing
```
[Card 1]
   ↓ 14px
[Card 2]
   ↓ 14px
[Card 3]
```

### Internal Padding
```
┌─────────────────────┐
│  ← 20px             │
│  ↓ 20px             │
│  Content            │
│                     │
│       20px →        │
│       20px ↓        │
└─────────────────────┘
```

### Section Spacing
```
Heading
   ↓ 10px
Description
   ↓ 18px
[Content Card]
```

---

## 🎨 Icon Design

### Application Icon (Recommended)
```
┌──────────────────┐
│ Blue Background  │
│   #6280FF        │
│                  │
│  ⬜ ▫️           │
│  ▫️ ▫️           │
│                  │
└──────────────────┘
```

**Components:**
- Large white square (top-left)
- Three smaller white squares
- Varying opacity (100%, 60%, 35%)
- Rounded corners (11px radius)

---

## ✨ Animations

### Loading Icon Rotation
```
     ↑
   ↗   ↖
 ←   ■   →    (360° continuous)
   ↙   ↘
     ↓
```
- Full 360° rotation
- 1.2 radians per second
- Smooth motion blur trail
- 8 fading copies for effect

### Loading Dots
```
● ○ ○  →  ○ ● ○  →  ○ ○ ●
```
- Smooth sine wave
- 8 frames per second
- Continuous loop

### Transition Timing
- Hover: 150ms ease-out
- Selection: 200ms ease-in-out
- Page change: 300ms ease-in-out
- Icon rotation: Continuous smooth
