//! The checked-in contract files must match the Rust types.

use argos_contract::*;
use std::fs;

fn check(rel: &str, fresh: String) {
    let path = repo_root().join(rel);
    if std::env::var_os("ARGOS_UPDATE_CONTRACT").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, fresh).unwrap();
        return;
    }
    let current = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        current == fresh,
        "{rel} is stale; run `ARGOS_UPDATE_CONTRACT=1 cargo test -p argos-contract`"
    );
}

#[test]
fn json_schema_is_current() {
    check(SCHEMA_PATH, render_schema());
}

#[test]
fn typescript_declarations_are_current() {
    check(TYPES_PATH, render_types());
}
