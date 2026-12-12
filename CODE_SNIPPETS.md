# Code Snippets Reference

## Adding a New AI Provider

To add a new AI provider, follow this pattern:

### 1. Add to AIProvider enum (src/ai.rs)
```rust
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum AIProvider {
    Claude,
    GPT,
    Gemini,
    YourNewProvider,  // Add here
}

impl AIProvider {
    pub fn name(&self) -> &str {
        match self {
            AIProvider::Claude => "Claude (Anthropic)",
            AIProvider::GPT => "GPT (OpenAI)",
            AIProvider::Gemini => "Gemini (Google)",
            AIProvider::YourNewProvider => "Your Provider Name",  // Add here
        }
    }

    pub fn all() -> Vec<Self> {
        vec![
            AIProvider::Claude, 
            AIProvider::GPT, 
            AIProvider::Gemini,
            AIProvider::YourNewProvider,  // Add here
        ]
    }
}
```

### 2. Add provider implementation (src/ai.rs)
```rust
pub fn pick(provider: AIProvider, api_key: &str, hw: &Hardware, goal: &str, items: &[Item]) -> Res<Pick> {
    if api_key.trim().is_empty() {
        return Err(format!("{} is not connected. Add an API key in Settings.", provider.name()).into());
    }

    let entries: Vec<Entry> = items.iter()
        .map(|i| Entry { id: &i.id, name: &i.name, category: &i.category }).collect();
    let user = serde_json::json!({ "hardware": hw, "goal": goal, "items": entries }).to_string();

    match provider {
        AIProvider::Claude => pick_claude(api_key, &user, items),
        AIProvider::GPT => pick_gpt(api_key, &user, items),
        AIProvider::Gemini => pick_gemini(api_key, &user, items),
        AIProvider::YourNewProvider => pick_your_provider(api_key, &user, items),  // Add here
    }
}

// Implement your provider function
fn pick_your_provider(api_key: &str, user: &str, items: &[Item]) -> Res<Pick> {
    // Your API call implementation here
    // Must return Res<Pick> with:
    // - selected_item_ids: Vec<String>
    // - item_reasons: HashMap<String, String>
    
    // Example structure:
    let body = serde_json::json!({
        "model": "your-model-name",
        "messages": [{"role": "user", "content": user}],
        // ... your provider's specific format
    });

    let resp = ureq::post("https://your-api-endpoint.com/v1/chat")
        .timeout(Duration::from_secs(90))
        .set("Authorization", &format!("Bearer {api_key}"))
        .send_string(&body.to_string())
        .map_err(|e| format!("Your Provider failed: {e}"))?;

    // Parse response and validate
    let pick: Pick = /* parse your response */;
    validate_pick(pick, items)
}
```

## Customizing Installation Behavior

### Add a new installation option
```rust
// In src/source.rs - Settings struct
pub struct Settings {
    // ... existing fields
    pub your_new_option: bool,  // Add your option
}

// Update load() to set default
pub fn load() -> Self {
    if let Some(s) = fs::read_to_string(Self::path()).ok()
        .and_then(|t| serde_json::from_str(&t).ok()) {
        return s;
    }
    Settings { 
        // ... existing defaults
        your_new_option: true,  // Set default
        ..Default::default() 
    }
}
```

### Add UI for the option (src/main.rs)
```rust
// In settings_page(), Installation Options card
ui.horizontal(|ui| {
    ui.checkbox(&mut self.settings.your_new_option, "");
    ui.label(RichText::new("Your option description").size(13.5).color(INK));
});
ui.label(RichText::new("Detailed explanation of what this does.")
    .size(12.0).color(MUTED));
```

## Adding Status Messages

### Custom installation status
```rust
// In src/main.rs - install() function
let result = source::download(&settings, &item, |p| {
    state.lock().unwrap().items[n].status = format!("Your custom status {p}%");
    ctx.request_repaint();
});

// Or set directly
state.lock().unwrap().items[n].status = "Your custom message".into();
ctx.request_repaint();
```

### Banner messages
```rust
// In any UI function
if !message.is_empty() {
    banner(ui, &message, failed, busy);
}

// To set a message
state.lock().unwrap().message = "Your message here".into();
state.lock().unwrap().failed = false;  // or true for error
```

## Creating Custom Cards

### Basic card
```rust
card(ui, |ui| {
    ui.label(head("Card Title", 19.0).color(INK));
    ui.add_space(10.0);
    
    // Your content here
    ui.label(RichText::new("Card content").size(13.5).color(SOFT));
});
```

### Card with options
```rust
card(ui, |ui| {
    ui.label(head("Options", 19.0).color(INK));
    ui.label(RichText::new("Choose your settings").size(13.0).color(MUTED));
    ui.add_space(10.0);
    
    ui.horizontal(|ui| {
        ui.checkbox(&mut self.settings.option1, "");
        ui.label(RichText::new("Option 1").size(13.5).color(INK));
    });
    
    ui.horizontal(|ui| {
        ui.checkbox(&mut self.settings.option2, "");
        ui.label(RichText::new("Option 2").size(13.5).color(INK));
    });
});
```

## Color Customization

### Available colors
```rust
const BG: Color32 = Color32::from_rgb(13, 15, 21);        // Background
const SIDE: Color32 = Color32::from_rgb(18, 20, 28);      // Sidebar
const SURFACE: Color32 = Color32::from_rgb(24, 27, 37);   // Cards
const RAISED: Color32 = Color32::from_rgb(33, 37, 50);    // Elevated
const HOVER: Color32 = Color32::from_rgb(40, 45, 60);     // Hover state
const PICKED: Color32 = Color32::from_rgb(29, 38, 70);    // Selected
const ACCENT: Color32 = Color32::from_rgb(98, 128, 255);  // Primary
const INK: Color32 = Color32::from_rgb(237, 240, 248);    // Text
const SOFT: Color32 = Color32::from_rgb(186, 192, 212);   // Subtle text
const MUTED: Color32 = Color32::from_rgb(122, 130, 154);  // Muted text
const GOOD: Color32 = Color32::from_rgb(86, 212, 148);    // Success
const WARN: Color32 = Color32::from_rgb(255, 184, 92);    // Warning
const BAD: Color32 = Color32::from_rgb(255, 122, 114);    // Error
const DANGER: Color32 = Color32::from_rgb(214, 78, 78);   // Danger
```

### Using colors
```rust
// Text colors
ui.label(RichText::new("Text").color(INK));
ui.label(RichText::new("Muted").color(MUTED));
ui.label(RichText::new("Success").color(GOOD));

// Background colors
egui::Frame::none().fill(SURFACE).show(ui, |ui| {
    // Content
});

// Custom color mixing
let custom = ACCENT.gamma_multiply(0.5);  // 50% opacity
let blend = Color32::from_rgb(100, 150, 200);
```

## Threading Patterns

### Background task
```rust
fn your_task(&self, ctx: &egui::Context) {
    let (state, ctx) = (self.state.clone(), ctx.clone());
    
    // Set busy state
    state.lock().unwrap().busy = true;
    
    thread::spawn(move || {
        // Do work here
        let result = /* your work */;
        
        // Update state
        let mut s = state.lock().unwrap();
        s.busy = false;
        s.message = match result {
            Ok(data) => format!("Success: {:?}", data),
            Err(e) => { s.failed = true; format!("Failed: {e}") }
        };
        
        // Request UI update
        ctx.request_repaint();
    });
}
```

### With progress updates
```rust
thread::spawn(move || {
    for (i, item) in items.iter().enumerate() {
        // Check cancellation
        if *state.lock().unwrap().cancel_flag.lock().unwrap() {
            break;
        }
        
        // Update progress
        {
            let mut s = state.lock().unwrap();
            s.done = i;
            s.message = format!("Processing {}/{}", i+1, items.len());
        }
        ctx.request_repaint();
        
        // Do work
        process_item(item);
    }
    
    // Complete
    state.lock().unwrap().busy = false;
    ctx.request_repaint();
});
```

## Error Handling

### Result type
```rust
pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
```

### Error propagation
```rust
fn your_function() -> Res<String> {
    let data = risky_operation()?;  // ? operator propagates errors
    let result = process(data)?;
    Ok(result)
}
```

### Error messages
```rust
// Convert error to string
Err("Simple error message".into())

// Format error
Err(format!("Error with {}: {}", item, e).into())

// From other errors
other_function().map_err(|e| format!("Failed: {e}"))?;
```

## Testing Snippets

### Manual test helper
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_your_feature() {
        let settings = Settings::default();
        assert_eq!(settings.auto_load, true);
        assert_eq!(settings.restore_point, false);
    }
}
```

### Integration test example
```rust
// Create test settings
let test_settings = Settings {
    source: Source::Default,
    ai_provider: AIProvider::Claude,
    auto_load: false,
    restore_point: false,
    ..Default::default()
};

// Test save/load
test_settings.save().unwrap();
let loaded = Settings::load();
assert_eq!(loaded.auto_load, false);
```
