use crate::path_identity::{canonicalize_lossy, PathIdentity};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::Match;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const HARD_DEFAULTS: &[&str] = &[
    ".git",
    "node_modules",
    "dist",
    "build",
    "target",
    "coverage",
    ".next",
    ".turbo",
    ".cache",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".tox",
    ".mypy_cache",
    "Pods",
];

/// Root-level ignore files, in increasing precedence.
const ROOT_IGNORE_FILES: &[(&str, &str)] = &[
    (".gitignore", "gitignore"),
    (".ignore", "ignore"),
    (".cursorignore", "cursorignore"),
];

/// Depth limit for the nested `.gitignore` scan (entries, including the file itself).
const NESTED_GITIGNORE_MAX_DEPTH: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IgnoreRule {
    pub pattern: String,
    pub source: String,
}

/// One gitignore-style matcher anchored at `prefix` (root-relative directory, `""` for root).
#[derive(Debug, Clone)]
struct SourceMatcher {
    prefix: Vec<String>,
    source: String,
    gitignore: Gitignore,
}

/// Ignore evaluation for workspace mode.
///
/// Paths are evaluated relative to the workspace root, so directories above the root never
/// influence the answer. Hard defaults match path components; ignore files use gitignore
/// semantics (anchoring, negation, directory-only patterns, parent directories).
#[derive(Debug, Clone)]
pub struct IgnoreEngine {
    /// Descriptive rule list surfaced as `planning.ignores`. Evaluation does not use it.
    pub rules: Vec<IgnoreRule>,
    root_components: Vec<String>,
    root: PathBuf,
    hard_defaults: bool,
    matchers: Vec<SourceMatcher>,
    case_sensitive: bool,
}

/// Root-relative (`inside`) or common-ancestor-relative (outside the root) components.
struct Relative {
    components: Vec<String>,
    inside: bool,
}

impl IgnoreEngine {
    /// Empty ignore engine for filesystem mode (no software hard-defaults or gitignore).
    pub fn empty(case_sensitive: bool) -> crate::Result<Self> {
        Ok(Self {
            rules: Vec::new(),
            root_components: Vec::new(),
            root: PathBuf::new(),
            hard_defaults: false,
            matchers: Vec::new(),
            case_sensitive,
        })
    }

    pub fn build(root: &Path, case_sensitive: bool) -> crate::Result<Self> {
        let root = canonicalize_lossy(root);
        let mut rules = Vec::new();
        for d in HARD_DEFAULTS {
            rules.push(IgnoreRule {
                pattern: format!("**/{d}/**"),
                source: "hard-default".into(),
            });
            rules.push(IgnoreRule {
                pattern: format!("**/{d}"),
                source: "hard-default".into(),
            });
        }

        let mut matchers = Vec::new();
        for (name, source) in ROOT_IGNORE_FILES {
            let file = root.join(name);
            if !file.is_file() {
                continue;
            }
            describe_root_ignore_file(&file, source, &mut rules);
            if let Some(gitignore) = load_gitignore(&root, &file, case_sensitive) {
                matchers.push(SourceMatcher {
                    prefix: Vec::new(),
                    source: (*source).into(),
                    gitignore,
                });
            }
        }

        for (dir, file) in nested_gitignores(&root) {
            let Ok(rel) = dir.strip_prefix(&root) else {
                continue;
            };
            let prefix_display = rel.to_string_lossy().replace('\\', "/");
            let source = format!("gitignore:{prefix_display}");
            describe_nested_gitignore(&file, &prefix_display, &source, &mut rules);
            if let Some(gitignore) = load_gitignore(&dir, &file, case_sensitive) {
                matchers.push(SourceMatcher {
                    prefix: split_components(&prefix_display),
                    source,
                    gitignore,
                });
            }
        }

        let root_components = split_components(&slash_path(&root));
        Ok(Self {
            rules,
            root_components,
            root,
            hard_defaults: true,
            matchers,
            case_sensitive,
        })
    }

    pub fn is_ignored(&self, path: &Path) -> bool {
        self.evaluate(path).is_some()
    }

    /// The rule that ignores `path`, if any. For ignore files, `pattern` is the original line.
    pub fn explain(&self, path: &Path) -> Option<IgnoreRule> {
        self.evaluate(path)
    }

    pub fn rule_patterns(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.pattern.clone()).collect()
    }

    pub fn matches_identity(&self, id: &PathIdentity) -> bool {
        self.is_ignored(Path::new(&id.display))
    }

    fn evaluate(&self, path: &Path) -> Option<IgnoreRule> {
        if !self.hard_defaults && self.matchers.is_empty() {
            return None;
        }
        let rel = self.relativize(path);
        let comps = &rel.components;

        if self.hard_defaults {
            for (i, c) in comps.iter().enumerate() {
                if let Some(d) = HARD_DEFAULTS.iter().find(|d| self.hard_default_eq(c, d)) {
                    let pattern = if i + 1 < comps.len() {
                        format!("**/{d}/**")
                    } else {
                        format!("**/{d}")
                    };
                    return Some(IgnoreRule {
                        pattern,
                        source: "hard-default".into(),
                    });
                }
            }
        }

        if !rel.inside || comps.is_empty() || self.matchers.is_empty() {
            return None;
        }
        let is_dir = self.root.join(comps.join("/")).is_dir();
        let mut decision: Option<(bool, IgnoreRule)> = None;
        for m in &self.matchers {
            if m.prefix.len() >= comps.len()
                || !m
                    .prefix
                    .iter()
                    .zip(comps.iter())
                    .all(|(a, b)| self.component_eq(a, b))
            {
                continue;
            }
            let sub = comps[m.prefix.len()..].join("/");
            match m
                .gitignore
                .matched_path_or_any_parents(Path::new(&sub), is_dir)
            {
                Match::None => {}
                Match::Ignore(glob) => {
                    decision = Some((
                        true,
                        IgnoreRule {
                            pattern: glob.original().to_string(),
                            source: m.source.clone(),
                        },
                    ));
                }
                Match::Whitelist(glob) => {
                    decision = Some((
                        false,
                        IgnoreRule {
                            pattern: glob.original().to_string(),
                            source: m.source.clone(),
                        },
                    ));
                }
            }
        }
        decision.and_then(|(ignored, rule)| ignored.then_some(rule))
    }

    /// Relative inputs are root-relative. Absolute inputs are compared to the root lexically,
    /// then canonically; outside-root paths keep only components below the common ancestor.
    fn relativize(&self, path: &Path) -> Relative {
        let raw = slash_path(path);
        if !path.is_absolute() && !raw.starts_with('/') {
            let mut components = Vec::new();
            let mut escaped = false;
            for c in raw.split('/').filter(|c| !c.is_empty() && *c != ".") {
                if c == ".." {
                    if components.pop().is_none() {
                        escaped = true;
                    }
                } else {
                    components.push(c.to_string());
                }
            }
            return Relative {
                components,
                inside: !escaped,
            };
        }

        let comps = split_components(&raw);
        if let Some(rest) = self.strip_root(&comps) {
            return Relative {
                components: rest,
                inside: true,
            };
        }
        let canon = split_components(&slash_path(&canonicalize_lossy(path)));
        if let Some(rest) = self.strip_root(&canon) {
            return Relative {
                components: rest,
                inside: true,
            };
        }
        let common = canon
            .iter()
            .zip(self.root_components.iter())
            .take_while(|(a, b)| self.component_eq(a, b))
            .count();
        Relative {
            components: canon[common..].to_vec(),
            inside: false,
        }
    }

    fn strip_root(&self, comps: &[String]) -> Option<Vec<String>> {
        if comps.len() < self.root_components.len() {
            return None;
        }
        let matches = self
            .root_components
            .iter()
            .zip(comps.iter())
            .all(|(a, b)| self.component_eq(a, b));
        matches.then(|| comps[self.root_components.len()..].to_vec())
    }

    fn component_eq(&self, a: &str, b: &str) -> bool {
        if self.case_sensitive {
            a == b
        } else {
            a == b || a.to_lowercase() == b.to_lowercase()
        }
    }

    fn hard_default_eq(&self, component: &str, name: &str) -> bool {
        if self.case_sensitive {
            component == name
        } else {
            component.eq_ignore_ascii_case(name)
        }
    }
}

fn slash_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    match s.strip_prefix("//?/") {
        Some(stripped) => stripped.to_string(),
        None => s,
    }
}

fn split_components(s: &str) -> Vec<String> {
    s.split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .map(str::to_string)
        .collect()
}

fn load_gitignore(dir: &Path, file: &Path, case_sensitive: bool) -> Option<Gitignore> {
    let mut builder = GitignoreBuilder::new(dir);
    builder.case_insensitive(!case_sensitive).ok()?;
    // Invalid lines are reported as partial errors; valid lines are still added.
    let _ = builder.add(file);
    let gitignore = builder.build().ok()?;
    (gitignore.num_ignores() + gitignore.num_whitelists() > 0).then_some(gitignore)
}

fn nested_gitignores(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut found: Vec<(PathBuf, PathBuf)> = walkdir::WalkDir::new(root)
        .follow_links(false)
        .max_depth(NESTED_GITIGNORE_MAX_DEPTH)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 || !e.file_type().is_dir() {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            !HARD_DEFAULTS.iter().any(|d| name.eq_ignore_ascii_case(d))
        })
        .flatten()
        .filter(|e| e.file_type().is_file() && e.file_name() == ".gitignore")
        .filter_map(|e| {
            let parent = e.path().parent()?.to_path_buf();
            (parent != root).then(|| (parent, e.path().to_path_buf()))
        })
        .collect();
    // Shallow first so deeper files take precedence during evaluation.
    found.sort_by(|(a, _), (b, _)| {
        a.components()
            .count()
            .cmp(&b.components().count())
            .then_with(|| a.cmp(b))
    });
    found
}

/// Descriptive glob strings for `planning.ignores` (format unchanged since 0.1.x).
fn describe_root_ignore_file(file: &Path, source: &str, rules: &mut Vec<IgnoreRule>) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let pattern = if line.contains('/') || line.contains('*') {
            if line.starts_with('/') {
                format!("**{line}")
            } else if line.ends_with('/') {
                format!("**/{line}**")
            } else {
                format!("**/{line}")
            }
        } else {
            format!("**/{line}/**")
        };
        rules.push(IgnoreRule {
            pattern,
            source: source.into(),
        });
    }
}

fn describe_nested_gitignore(file: &Path, prefix: &str, source: &str, rules: &mut Vec<IgnoreRule>) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        rules.push(IgnoreRule {
            pattern: format!("**/{prefix}/{line}"),
            source: source.into(),
        });
    }
}

pub fn hard_default_names() -> &'static [&'static str] {
    HARD_DEFAULTS
}
