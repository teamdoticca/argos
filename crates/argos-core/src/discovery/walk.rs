use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Directories never entered during topology walks.
pub const SKIP_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "dist",
    "build",
    "target",
    "coverage",
    ".next",
    ".turbo",
    ".cache",
    "bin",
    "obj",
    ".vs",
    "artifacts",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".tox",
    ".mypy_cache",
    "Pods",
];

pub fn is_skip_dir_name(name: &str) -> bool {
    SKIP_DIR_NAMES.iter().any(|s| name.eq_ignore_ascii_case(s))
}

/// One walk of the workspace tree (skip list applied), shared by every walking provider.
#[derive(Debug, Default)]
pub struct Tree {
    pub files: Vec<PathBuf>,
    pub dirs: Vec<PathBuf>,
}

impl Tree {
    pub fn collect(root: &Path) -> Self {
        let mut tree = Tree::default();
        let walker = WalkDir::new(root)
            .follow_links(false)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                if !e.file_type().is_dir() {
                    return true;
                }
                let name = e.file_name().to_string_lossy();
                !is_skip_dir_name(&name)
            });
        for entry in walker.flatten() {
            if entry.file_type().is_dir() {
                tree.dirs.push(entry.into_path());
            } else {
                tree.files.push(entry.into_path());
            }
        }
        tree
    }

    /// Files whose name equals `name` exactly.
    pub fn files_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a PathBuf> + 'a {
        self.files
            .iter()
            .filter(move |p| p.file_name().and_then(|s| s.to_str()) == Some(name))
    }
}

pub fn dir_id(dir: &Path, fallback: &str) -> String {
    dir.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| fallback.into())
}

pub fn file_id(path: &Path, fallback: &str) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| fallback.into())
}
