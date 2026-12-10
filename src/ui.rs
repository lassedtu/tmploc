//! The launcher window.
//!
//! For now this is a minimal window that checks GTK 4 and layer shell work
//! on the target system. The real launcher contents replace it later.

use std::process::ExitCode;

use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, gdk, glib};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};

use crate::cli::ShowOptions;

pub const APP_ID: &str = "dev.tmploc.Tmploc";

/// The layer-shell namespace. Hyprland layer rules match on this name.
pub const LAYER_NAMESPACE: &str = "tmploc";

const DEFAULT_WIDTH: i32 = 680;
const DEFAULT_HEIGHT: i32 = 420;

pub fn run(options: &ShowOptions) -> ExitCode {
    let app = Application::builder().application_id(APP_ID).build();

    let no_layer_shell = options.no_layer_shell;
    app.connect_activate(move |app| build_window(app, no_layer_shell));

    // GTK must not see tmploc's own arguments.
    let status = app.run_with_args::<&str>(&[]);
    if status == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn build_window(app: &Application, no_layer_shell: bool) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("tmploc")
        .default_width(DEFAULT_WIDTH)
        .default_height(DEFAULT_HEIGHT)
        .decorated(false)
        .resizable(false)
        .build();

    let use_layer_shell = !no_layer_shell && gtk4_layer_shell::is_supported();
    if use_layer_shell {
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_namespace(Some(LAYER_NAMESPACE));
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        // No anchors: the compositor centers the surface on the output.
        tracing::info!("using layer shell (overlay layer, exclusive keyboard)");
    } else if no_layer_shell {
        tracing::info!("layer shell turned off; using a normal window");
    } else {
        tracing::warn!("layer shell is not supported here; using a normal window");
    }

    let label = gtk4::Label::new(Some("tmploc"));
    label.set_margin_top(24);
    label.set_margin_bottom(24);
    label.set_margin_start(24);
    label.set_margin_end(24);
    window.set_child(Some(&label));

    let keys = gtk4::EventControllerKey::new();
    let weak = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            if let Some(window) = weak.upgrade() {
                window.close();
            }
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    window.present();
}
