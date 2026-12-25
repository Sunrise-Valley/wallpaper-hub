// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! Kernel-side library roots.
//!
//! Shared rules live in `we-core::library`. In addition the kernel keeps a
//! runtime root table owned by the control plane (`library` command): the Hub no
//! longer writes the `library_dirs` state file directly. The supervisor persists
//! roots received over the API into `library_dirs` (kernel-owned state) and
//! broadcasts them to workers; a worker uses its runtime roots first and falls
//! back to env/state/defaults before the first command arrives.

use std::path::PathBuf;
use std::sync::Mutex;

pub use we_core::library::*;

static RUNTIME_ROOTS: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);

/// Replace the process-local runtime library roots (called from the `library`
/// control command). Returns the number of roots stored.
pub fn set_runtime_roots(roots: Vec<PathBuf>) -> usize {
    let n = roots.len();
    *RUNTIME_ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(roots);
    n
}

/// Normalize roots received over the control plane (`~` expansion + dedupe).
pub fn normalize_roots(raw: &[String]) -> Vec<PathBuf> {
    dedupe(
        raw.iter()
            .map(|s| expand(s))
            .filter(|p| !p.as_os_str().is_empty())
            .collect(),
    )
}

/// JSON array of canonical root path strings.
pub fn roots_json(roots: &[PathBuf]) -> String {
    let items: Vec<String> = roots
        .iter()
        .map(|p| format!("\"{}\"", we_protocol::json_escape(&p.to_string_lossy())))
        .collect();
    format!("[{}]", items.join(","))
}

/// Canonical `library` control line replayed to workers and returned in replies.
pub fn command_line(roots: &[PathBuf]) -> String {
    format!("{{\"cmd\":\"library\",\"roots\":{}}}", roots_json(roots))
}

/// Current runtime roots, if the control plane has provided them.
pub fn runtime_roots() -> Option<Vec<PathBuf>> {
    RUNTIME_ROOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Resolve a control-plane path using runtime roots when present, otherwise the
/// shared default resolution (env / state file / defaults).
pub fn resolve_source(raw: &str) -> Option<PathBuf> {
    match runtime_roots() {
        Some(roots) => we_core::library::resolve_source_in(&roots, raw),
        None => we_core::library::resolve_source(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn runtime_roots_override_default_lookup_and_are_useable_for_ids() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!(
            "we-native-lib-runtime-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join("424242");
        std::fs::create_dir_all(&dir).unwrap();
        let old = runtime_roots();
        assert_eq!(set_runtime_roots(vec![root.clone()]), 1);
        assert_eq!(resolve_source("424242"), Some(dir.clone()));
        // Existing paths pass through unchanged regardless of roots.
        assert_eq!(resolve_source(&dir.to_string_lossy()), Some(dir.clone()));
        *RUNTIME_ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = old;
        let _ = std::fs::remove_dir_all(root);
    }
}
