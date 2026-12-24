use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    App,
    Image,
    Document,
}

#[derive(Debug, Clone)]
pub struct IndexItem {
    pub name: String,
    pub path: PathBuf,
    pub kind: ItemKind,
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "ico"];
const DOC_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "csv", "rtf", "odt",
];
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "appdata",
    "windows",
    "program files",
    "program files (x86)",
    "$recycle.bin",
    "system volume information",
];

pub fn classify_extension(path: &Path) -> Option<ItemKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if IMAGE_EXTS.contains(&ext.as_str()) {
        Some(ItemKind::Image)
    } else if DOC_EXTS.contains(&ext.as_str()) {
        Some(ItemKind::Document)
    } else {
        None
    }
}

pub fn should_skip_dir(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
    if name.starts_with('.') {
        return true;
    }
    SKIP_DIRS.contains(&name.as_str())
}

pub fn index_all(extra_dirs: &[PathBuf]) -> Vec<IndexItem> {
    let mut items = Vec::new();
    index_apps(&mut items);
    index_user_files(&mut items, extra_dirs);
    items
}

fn index_apps(out: &mut Vec<IndexItem>) {
    let mut roots = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        roots.push(PathBuf::from(progdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }

    for root in roots {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    out.push(IndexItem {
                        name,
                        path: path.to_path_buf(),
                        kind: ItemKind::App,
                    });
                }
            }
        }
    }
}

fn index_user_files(out: &mut Vec<IndexItem>, extra_dirs: &[PathBuf]) {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(p) = dirs::desktop_dir() {
        roots.push(p);
    }
    if let Some(p) = dirs::document_dir() {
        roots.push(p);
    }
    if let Some(p) = dirs::download_dir() {
        roots.push(p);
    }
    if let Some(p) = dirs::picture_dir() {
        roots.push(p);
    }
    roots.extend(extra_dirs.iter().cloned());

    for root in roots {
        if !root.exists() {
            continue;
        }
        let walker = WalkDir::new(root)
            .follow_links(false)
            .max_depth(6)
            .into_iter()
            .filter_entry(|e| !should_skip_dir(e));

        for entry in walker.filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if let Some(kind) = classify_extension(path) {
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    out.push(IndexItem {
                        name,
                        path: path.to_path_buf(),
                        kind,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_images_and_documents_only() {
        assert_eq!(classify_extension(Path::new("cat.PNG")), Some(ItemKind::Image));
        assert_eq!(
            classify_extension(Path::new("notes.pdf")),
            Some(ItemKind::Document)
        );
        assert_eq!(classify_extension(Path::new("kernel.sys")), None);
        assert_eq!(classify_extension(Path::new("app.exe")), None);
    }
}
