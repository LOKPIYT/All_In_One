use serde::{Deserialize, Serialize};
use sysinfo::System;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
use wmi::{COMLibrary, WMIConnection};

#[derive(Clone, Default, Serialize)]
pub struct Gpu { pub vendor: String, pub name: String }

/// Local machine profile. This (as JSON) is the only system data Smart Pick ever sends.
#[derive(Clone, Default, Serialize)]
pub struct Hardware {
    pub cpu: String,
    pub gpus: Vec<Gpu>,
    pub ram_gb: u32,
    pub form_factor: String, // "laptop" (battery present) or "desktop"
    pub os: String,          // "Windows 11"
    pub os_version: String,  // "23H2"
    pub os_build: String,    // "22631.3007"
    pub arch: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Video { name: Option<String>, adapter_compatibility: Option<String> }

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Battery { #[allow(dead_code)] battery_status: Option<u16> }

pub fn detect() -> Hardware {
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();
    let cpu = sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
    let ram_gb = (sys.total_memory() as f64 / 1_073_741_824.0).round() as u32;
    let (gpus, laptop) = wmi_info();
    let (os, os_version, os_build) = windows();
    Hardware {
        cpu,
        gpus,
        ram_gb,
        form_factor: if laptop { "laptop" } else { "desktop" }.into(),
        os, os_version, os_build,
        arch: std::env::consts::ARCH.into(),
    }
}

// WMI can fail on locked-down machines; in that case GPU stays empty and we assume desktop.
fn wmi_info() -> (Vec<Gpu>, bool) {
    let Ok(com) = COMLibrary::new() else { return (vec![], false) };
    let Ok(wmi) = WMIConnection::new(com.into()) else { return (vec![], false) };

    const VIRTUAL: [&str; 8] = ["basic render", "remote", "virtual", "parsec", "displaylink", "indirect", "mirage", "citrix"];
    let mut gpus = Vec::new();
    let rows: Vec<Video> = wmi
        .raw_query("SELECT Name, AdapterCompatibility FROM Win32_VideoController")
        .unwrap_or_default();
    for v in rows {
        let name = v.name.unwrap_or_default();
        let lower = name.to_lowercase();
        if name.is_empty() || VIRTUAL.iter().any(|w| lower.contains(w)) { continue; }
        let vendor = vendor(&name, &v.adapter_compatibility.unwrap_or_default());
        gpus.push(Gpu { vendor: vendor.into(), name });
    }

    let batteries: Vec<Battery> = wmi.raw_query("SELECT BatteryStatus FROM Win32_Battery").unwrap_or_default();
    (gpus, !batteries.is_empty())
}

fn vendor(name: &str, maker: &str) -> &'static str {
    let s = format!("{name} {maker}").to_lowercase();
    if s.contains("nvidia") || s.contains("geforce") { "NVIDIA" }
    else if s.contains("amd") || s.contains("radeon") || s.contains("advanced micro") { "AMD" }
    else if s.contains("intel") { "Intel" }
    else { "Other" }
}

fn windows() -> (String, String, String) {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok();
    let text = |n: &str| key.as_ref().and_then(|k| k.get_value::<String, _>(n).ok()).unwrap_or_default();
    let build: u32 = text("CurrentBuildNumber").parse().unwrap_or(0);
    let ubr: u32 = key.as_ref().and_then(|k| k.get_value::<u32, _>("UBR").ok()).unwrap_or(0);
    // Windows 11 still reports "10.0" as its version; the build number is what tells them apart
    let name = if build >= 22000 { "Windows 11" } else if build > 0 { "Windows 10" } else { "Windows" };
    (name.into(), text("DisplayVersion"), format!("{build}.{ubr}"))
}

fn short_cpu(raw: &str) -> String {
    let s = raw.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let s = s.split('@').next().unwrap_or("");
    let mut out = Vec::new();
    for w in s.split_whitespace() {
        let lower = w.to_lowercase();
        if lower == "with" { break; }
        if matches!(lower.as_str(), "amd" | "intel" | "cpu" | "processor") || lower.ends_with("-core") { continue; }
        out.push(w);
    }
    if out.is_empty() { raw.trim().to_string() } else { out.join(" ") }
}

fn short_gpu(g: &Gpu) -> String {
    let clean = g.name.replace("(R)", "").replace("(TM)", "").replace("GeForce ", "").replace(" Laptop GPU", "");
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.starts_with(&g.vendor) { clean } else { format!("{} {clean}", g.vendor) }
}

impl Hardware {
    /// e.g. "Ryzen 7 5800X • NVIDIA RTX 4070 • 32 GB RAM • Windows 11 • Desktop"
    #[allow(dead_code)]
    pub fn summary(&self) -> String {
        let discrete = |g: &&Gpu| {
            let n = g.name.to_lowercase();
            g.vendor == "NVIDIA" || n.contains(" rx ") || n.contains("arc") || n.contains("radeon pro")
        };
        let gpu = self.gpus.iter().find(discrete).or(self.gpus.first()).map(short_gpu);
        let mut parts = vec![short_cpu(&self.cpu)];
        parts.extend(gpu);
        parts.push(format!("{} GB RAM", self.ram_gb));
        parts.push(self.os.clone());
        parts.push(if self.form_factor == "laptop" { "Laptop" } else { "Desktop" }.into());
        parts.retain(|p| !p.is_empty());
        parts.join(" • ")
    }
}
