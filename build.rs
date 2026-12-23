use embed_manifest::{embed_manifest, manifest::ExecutionLevel, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let m = new_manifest("AllInOne").requested_execution_level(ExecutionLevel::RequireAdministrator);
        embed_manifest(m).expect("manifest");
        
        // Set the application icon
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().ok(); // Don't fail build if icon is missing
    }
}
