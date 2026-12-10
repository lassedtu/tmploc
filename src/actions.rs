//! Running actions that open things outside tmploc.

use std::path::Path;

use gtk4::gdk;
use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;

fn launch_context() -> Option<gio::AppLaunchContext> {
    gdk::Display::default().map(|d| d.app_launch_context().upcast())
}

pub fn launch_app(info: &gio_unix::DesktopAppInfo) -> Result<(), String> {
    info.launch(&[], launch_context().as_ref())
        .map_err(|e| format!("Could not open {}: {}", info.display_name(), e.message()))
}

pub fn open_uri(uri: &str) -> Result<(), String> {
    gio::AppInfo::launch_default_for_uri(uri, launch_context().as_ref())
        .map_err(|e| format!("Could not open {uri}: {}", e.message()))
}

pub fn open_path(path: &Path) -> Result<(), String> {
    if path.symlink_metadata().is_err() {
        return Err(format!(
            "{} does not exist any more",
            crate::paths::display(path)
        ));
    }
    open_uri(&gio::File::for_path(path).uri())
}

/// Opens the directory that holds `path`.
pub fn reveal_path(path: &Path) -> Result<(), String> {
    let parent = path.parent().unwrap_or(path);
    open_path(parent)
}

pub fn copy_text(text: &str) {
    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}
