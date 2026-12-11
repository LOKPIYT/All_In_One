use embed_manifest::{embed_manifest, manifest::ExecutionLevel, new_manifest};
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let m = new_manifest("AllInOne").requested_execution_level(ExecutionLevel::RequireAdministrator);
        embed_manifest(m).expect("manifest");
    }
}
