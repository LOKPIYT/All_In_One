use crate::source::{Item, Res};

const API: &str = "https://www.googleapis.com/drive/v3/files";

pub fn folder_id(link: &str) -> String {
    let link = link.trim();
    let tail = link.split("folders/").nth(1).or_else(|| link.split("id=").nth(1)).unwrap_or(link);
    tail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

pub fn list(key: &str, folder: &str, category: &str, depth: u8, out: &mut Vec<Item>) -> Res<()> {
    let q = format!("'{folder}' in parents and trashed=false");
    let mut page = String::new();
    loop {
        let mut req = ureq::get(API).set("X-Goog-Api-Key", key)
            .query("q", &q).query("pageSize", "1000").query("orderBy", "name")
            .query("fields", "nextPageToken,files(id,name,size,mimeType)");
        if !page.is_empty() { req = req.query("pageToken", &page); }
        let json: serde_json::Value = serde_json::from_str(&req.call()?.into_string()?)?;
        for f in json["files"].as_array().into_iter().flatten() {
            let text = |k: &str| f[k].as_str().unwrap_or("").to_string();
            let (id, name) = (text("id"), text("name"));
            let lower = name.to_lowercase();
            if text("mimeType") == "application/vnd.google-apps.folder" {
                if depth < 3 { list(key, &id, if depth == 0 { &name } else { category }, depth + 1, out)?; }
            } else if [".exe", ".msi", ".msix", ".zip"].iter().any(|e| lower.ends_with(e)) {
                let size = text("size").parse().unwrap_or(0);
                let url = format!("{API}/{id}?alt=media");
                out.push(Item { id, name, category: category.into(), size, url, path: String::new(), on: true, status: String::new(), reason: String::new() });
            }
        }
        page = json["nextPageToken"].as_str().unwrap_or("").to_string();
        if page.is_empty() { return Ok(()); }
    }
}
