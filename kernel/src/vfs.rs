//! In-memory files, for where there is no disk (the web version).
//!
//! `Import` looks here before the disk, `Export` writes here when the disk
//! can't be written, and `FileNames` lists these files too. On the desktop
//! nothing is ever put here, so it changes nothing.

use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static FILES: RefCell<BTreeMap<String, Vec<u8>>> = const { RefCell::new(BTreeMap::new()) };
}

fn key(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches("./").to_string()
}

/// Add or replace a file.
pub fn put(name: &str, data: Vec<u8>) {
    FILES.with(|f| f.borrow_mut().insert(key(name), data));
}

pub fn get(name: &str) -> Option<Vec<u8>> {
    FILES.with(|f| f.borrow().get(&key(name)).cloned())
}

/// Every file name, sorted.
pub fn names() -> Vec<String> {
    FILES.with(|f| f.borrow().keys().cloned().collect())
}

/// True when the file system is in-memory only (the web build).
pub fn memory_only() -> bool {
    cfg!(target_arch = "wasm32")
}
