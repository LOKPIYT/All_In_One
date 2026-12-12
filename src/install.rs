use crate::source::Res;
use std::{fs, io::Read, path::Path, process::Command};

#[derive(Clone, Copy, PartialEq)]
enum Kind { Inno, Nsis, Squirrel, Burn, Unknown }

// Silent-flag dialects, in the order they are tried after the detected one
const INNO: &[&str] = &["/VERYSILENT", "/NORESTART", "/SP-", "/SUPPRESSMSGBOXES"];
const NSIS: &[&str] = &["/S"];
const SQUIRREL: &[&str] = &["--silent"];
const BURN: &[&str] = &["/quiet", "/norestart"];

// How much of the exe to scan for framework signatures (they sit near the start)
const SCAN_LIMIT: usize = 16 << 20;

/// Windows System Restore point; best effort, the caller decides what a failure means.
pub fn restore_point(enabled: bool) -> Res<()> {
    if !enabled {
        return Ok(()); // Skip if disabled
    }
    use std::os::windows::process::CommandExt;
    use winreg::{enums::*, RegKey};
    const PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
    const FREQ: &str = "SystemRestorePointCreationFrequency";

    // Windows silently skips a restore point if one was made in the last 24 h,
    // so lift that limit for this call and put the old value back afterwards.
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(PATH, KEY_READ | KEY_WRITE).ok();
    let old = key.as_ref().and_then(|k| k.get_value::<u32, _>(FREQ).ok());
    if let Some(k) = &key { let _ = k.set_value(FREQ, &0u32); }

    let script = "try { Enable-ComputerRestore -Drive ($env:SystemDrive + '\\') } catch {}; \
                  Checkpoint-Computer -Description 'All in One setup' -RestorePointType MODIFY_SETTINGS -ErrorAction Stop";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output();

    if let Some(k) = &key {
        match old { Some(v) => { let _ = k.set_value(FREQ, &v); } None => { let _ = k.delete_value(FREQ); } }
    }
    let out = out?;
    if out.status.success() { return Ok(()); }
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("needs administrator rights or System Protection is off");
    Err(line.chars().take(120).collect::<String>().into())
}

pub fn run(path: &Path) -> Res<String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let dir = path.parent();
    match ext.as_str() {
        "msi" => {
            let mut c = Command::new("msiexec");
            c.arg("/i").arg(path).args(["/passive", "/norestart"]);
            Ok(describe(go(c, dir)?))
        }
        "msix" => { Command::new("explorer").arg(path).spawn()?; Ok("Opened".into()) }
        "zip" => {
            let out = path.with_extension("files");
            let _ = fs::remove_dir_all(&out);
            zip::ZipArchive::new(fs::File::open(path)?)?.extract(&out)?;
            let mut c = Command::new("pnputil");
            c.arg("/add-driver").arg(out.join("*.inf")).args(["/subdirs", "/install"]);
            Ok(match go(c, dir)? {
                Some(259) => "Nothing to update".into(),
                code => describe(code),
            })
        }
        _ => exe(path, dir),
    }
}

fn exe(path: &Path, dir: Option<&Path>) -> Res<String> {
    let kind = sniff(path);
    let first: &[&str] = match kind {
        Kind::Inno => INNO, Kind::Nsis => NSIS, Kind::Squirrel => SQUIRREL, Kind::Burn => BURN,
        // Unknown framework: no safe silent flag, so keep the old interactive behaviour
        Kind::Unknown => return Ok(describe(go(Command::new(path), dir)?)),
    };
    let mut tries = vec![(kind, first)];
    for (k, flags) in [(Kind::Inno, INNO), (Kind::Nsis, NSIS), (Kind::Burn, BURN), (Kind::Squirrel, SQUIRREL)] {
        if k != kind { tries.push((k, flags)); }
    }
    let mut last = None;
    for (_, flags) in tries {
        let mut c = Command::new(path);
        c.args(flags);
        let code = go(c, dir)?;
        if !rejected(code) { return Ok(describe(code)); }
        last = code;
    }
    Ok(format!("Silent flags rejected (exit {})", last.unwrap_or(-1)))
}

// ERROR_INVALID_PARAMETER, ERROR_BAD_ARGUMENTS, ERROR_INVALID_COMMAND_LINE
fn rejected(code: Option<i32>) -> bool { matches!(code, Some(87 | 160 | 1639)) }

fn go(mut cmd: Command, dir: Option<&Path>) -> Res<Option<i32>> {
    if let Some(d) = dir { cmd.current_dir(d); }
    Ok(cmd.status()?.code())
}

fn describe(code: Option<i32>) -> String {
    match code {
        Some(0) => "Installed".into(),
        Some(3010 | 1641) => "Restart needed".into(),
        c => format!("Exit code {}", c.unwrap_or(-1)),
    }
}

/// Looks for framework signatures in the first few MB of the exe.
fn sniff(path: &Path) -> Kind {
    const NEEDLES: [(&[u8], Kind); 5] = [
        (b"Inno Setup Setup Data", Kind::Inno),
        (b"Nullsoft Install System", Kind::Nsis),
        (b"NullsoftInst", Kind::Nsis),
        (b".wixburn", Kind::Burn),
        (b"Squirrel", Kind::Squirrel),
    ];
    const OVERLAP: usize = 24; // longer than the longest needle
    let Ok(mut file) = fs::File::open(path) else { return Kind::Unknown };
    let mut found = [false; 5];
    let (mut window, mut chunk, mut total) = (Vec::new(), vec![0u8; 1 << 20], 0usize);
    while total < SCAN_LIMIT {
        let n = file.read(&mut chunk).unwrap_or(0);
        if n == 0 { break; }
        total += n;
        window.extend_from_slice(&chunk[..n]);
        for (i, (needle, _)) in NEEDLES.iter().enumerate() {
            if !found[i] && window.windows(needle.len()).any(|w| w == *needle) { found[i] = true; }
        }
        if found[0] || found[1] || found[2] { break; }
        let cut = window.len().saturating_sub(OVERLAP);
        window.drain(..cut);
    }
    // Priority: the specific installers beat the generic "Squirrel" string
    [Kind::Inno, Kind::Nsis, Kind::Burn, Kind::Squirrel].into_iter()
        .find(|k| NEEDLES.iter().enumerate().any(|(i, (_, nk))| found[i] && nk == k))
        .unwrap_or(Kind::Unknown)
}
