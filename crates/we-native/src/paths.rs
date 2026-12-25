// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! Kernel-side path helpers. The shared XDG rules live in
//! `we-core::paths`; this module only keeps the kernel's legacy-data migration
//! file list/marker.

#[allow(unused_imports)]
pub use we_core::paths::{
    APP_ID, LEGACY_APP_IDS, LEGACY_DIR_NAME, WALLPAPERS_DIR_NAME, data_dir, default_wallpaper_root,
    home, kernel_socket_path, legacy_kernel_socket_path, legacy_wallpaper_root, pictures_dir,
    xdg_config_home, xdg_data_home,
};

/// Copy the kernel-relevant files from legacy `~/.local/share/wallpaper-hub`
/// into the XDG data directory.
pub fn migrate_legacy_data() {
    we_core::paths::migrate_legacy_data_files(
        &["library_dirs", "prop_overrides.json", "scene_fps.json"],
        ".migrated-kernel-data-v1",
    );
}
