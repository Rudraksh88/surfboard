//! Native compositor-blurred backing for the Settings WebView.
//!
//! Settings content stays in the related WebView owned by the main process, but
//! that process is deliberately excluded from Better Blur. This tiny helper has
//! its own KWin class, draws the glass tint and exact outline, and requests the
//! matching rounded blur/input region. Better Blur supplies the final
//! derivative-antialiased SDF edge for the helper's full surface.

use std::cell::RefCell;
use std::io::BufRead;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};

#[path = "../settings_surface.rs"]
mod settings_surface;
#[path = "svelte_dock_plate/shape.rs"]
mod shape;
#[path = "svelte_dock_plate/wayland_mask.rs"]
mod wayland_mask;

const APP_ID: &str = "org.dock.svelte.settings-surface";

struct SettingsMask {
    _surface: gdk::Surface,
    _effect: wayland_mask::SurfaceEffect,
}

impl SettingsMask {
    fn attach(window: &ApplicationWindow, spans: &[wayland_mask::SpanRect]) -> Option<Self> {
        let surface = window.surface()?;
        // The backing must never intercept clicks intended for the WebView or
        // the desktop if the content surface disappears first.
        surface.set_input_region(&gtk4::cairo::Region::create());
        let effect = wayland_mask::SurfaceEffect::new(window)?;
        effect.apply(spans);
        Some(Self {
            _surface: surface,
            _effect: effect,
        })
    }
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "window, window.background, window.csd, window.solid-csd { \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }\n\
         decoration { background: transparent; border: none; box-shadow: none; }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let surface_shape = shape::Shape {
        radius: settings_surface::RADIUS,
        k: settings_surface::CIRCLE_K,
    }
    .normalized();
    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(settings_surface::WIDTH)
        .default_height(settings_surface::HEIGHT)
        .decorated(false)
        .resizable(false)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_exclusive_zone(0);
    window.set_namespace(Some("svelte-dock-settings-surface"));

    let canvas = gtk4::DrawingArea::new();
    canvas.set_content_width(settings_surface::WIDTH);
    canvas.set_content_height(settings_surface::HEIGHT);
    canvas.set_draw_func(move |_, cr, width, height| {
        cr.set_antialias(gtk4::cairo::Antialias::Best);

        shape::append_path(cr, width as f64, height as f64, 0.5, &surface_shape);
        cr.set_source_rgba(9.0 / 255.0, 10.0 / 255.0, 13.0 / 255.0, 0.46);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.82);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        shape::append_path(cr, width as f64, height as f64, 1.5, &surface_shape);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.13);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    window.set_child(Some(&canvas));
    window.present();

    let mask = Rc::new(RefCell::new(None::<SettingsMask>));
    {
        let mask = mask.clone();
        window.add_tick_callback(move |window, _| {
            let spans = shape::region_spans(
                settings_surface::WIDTH,
                settings_surface::HEIGHT,
                &surface_shape,
            );
            *mask.borrow_mut() = SettingsMask::attach(window, &spans);
            // ext_background_effect_v1 applies on GTK's next surface commit.
            window.queue_draw();

            use std::io::Write;
            let mut stdout = std::io::stdout().lock();
            let _ = writeln!(stdout, "SETTINGS_SURFACE_MAPPED");
            let _ = stdout.flush();
            glib::ControlFlow::Break
        });
    }

    let (tx, rx) = async_channel::bounded::<()>(1);
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().eq_ignore_ascii_case("quit") {
                break;
            }
        }
        let _ = tx.send_blocking(());
    });
    let app = app.clone();
    glib::spawn_future_local(async move {
        let _ = rx.recv().await;
        app.quit();
    });
}
