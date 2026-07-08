mod apps;
mod bridge;
mod monitor_shim;
mod wl;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use base64::prelude::*;
use gdk::prelude::SurfaceExt;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::Connection;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::OrgKdePlasmaWindow;
use webkit6::prelude::*;
use webkit6::{UserContentManager, WebView};

const APP_ID: &str = "org.dock.svelte";

type ProxyMap = Rc<RefCell<HashMap<String, OrgKdePlasmaWindow>>>;

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();

    // Headless icon-resolution probe: `--resolve <app_id>...`
    if let Some(pos) = args.iter().position(|a| a == "--resolve") {
        let mut r = apps::Resolver::new();
        for id in &args[pos + 1..] {
            let t = wl::Task {
                uuid: String::new(),
                title: String::new(),
                app_id: id.clone(),
                active: false,
                minimized: false,
            };
            let u = r.enrich(&t);
            let icon = u
                .icon
                .as_ref()
                .map(|s| format!("{} B data-uri", s.len()))
                .unwrap_or_else(|| "NONE".into());
            println!("{id} -> name={:?} icon={icon}", u.name);
        }
        return glib::ExitCode::SUCCESS;
    }

    // Headless permission probe: no GTK window, just try to bind the manager.
    if args.iter().any(|a| a == "--check-wm") {
        match wl::check() {
            Ok((ver, count)) => {
                println!("OK: bound org_kde_plasma_window_management v{ver}, {count} windows");
                return glib::ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAIL: {e}");
                return glib::ExitCode::FAILURE;
            }
        }
    }

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_dock);
    app.run()
}

fn build_dock(app: &Application) {
    // Report true EDID physical size to WebKit's DRM vblank monitor (see monitor_shim)
    // so it binds a real CRTC and renders at the display refresh rate instead of 60fps.
    monitor_shim::init();

    // transparent windows (the icon window is a transparent overlay). Also kill
    // any GTK-theme CSD border/shadow (e.g. Mojave's .solid-csd 1px border).
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "window, window.background, window.csd, window.solid-csd { \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }\n\
         decoration { background: transparent; border: none; box-shadow: none; }\n\
         /* kill the theme's accent drop-target highlight during external DnD */\n\
         *:drop(active), window:drop(active) { \
         outline-style: none; outline-width: 0; box-shadow: none; \
         background-image: none; border-color: transparent; }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    // The frosted plate is a SEPARATE process so it has its own executable name
    // (KWin class "svelte-dock-plate") that better-blur-dx force-blurs, while
    // this process ("svelte-dock") is excluded. It takes size/zone on stdin.
    let plate = spawn_plate();
    // The plate emits "PLATE_MAPPED" on stdout once its surface is really on
    // screen; read below to re-raise the icon window above it (ZPR-25).
    let plate_stdout = plate.borrow_mut().as_mut().and_then(|c| c.stdout.take());

    // Restore the persisted dock float mode (ZPR-9). Tell the plate NOW — before its
    // first size — so it presents flush/docked without a floating flash; the frontend
    // is told on Ready.
    let config = Rc::new(RefCell::new(load_config()));
    plate_send(&plate, &format!("mode {}", config.borrow().dock_mode));

    // --- icon window: transparent webview on the Top layer, same as the plate, so
    // the whole dock is covered by fullscreen apps like a stock Plasma panel
    // (ZPR-25) instead of hovering over them. Sharing a layer means their relative
    // stacking is decided by map order, so the icon window re-asserts itself above
    // the plate via the PLATE_MAPPED handshake below. exclusive_zone(-1) lets it sit
    // at the very bottom, over the plate (the plate window reserves the space). ---
    let window = ApplicationWindow::builder()
        .application(app)
        .default_height(120)
        .default_width(300)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Bottom, true);
    // Sit flush with the screen edge (not floated up 8px like the plate) so the
    // floating gap below the dock is still inside the window and can capture
    // hover/click — the frontend re-floats the row with padding and extends the
    // input region down to here (ZPR-10). The window grows by that fill; its top is
    // unchanged, so top-anchored content doesn't shift.
    window.set_margin(Edge::Bottom, 0);
    window.set_exclusive_zone(-1);
    window.set_namespace(Some("svelte-dock-icons"));

    // --- webview + bridge plumbing ---
    let ucm = UserContentManager::new();
    ucm.register_script_message_handler("dock", None);

    let webview = WebView::builder().user_content_manager(&ucm).build();
    webview.set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
    // dev tools stay enabled, but the inspector is now reached via the dock menu's
    // Dev section (ZPR-11), not WebKit's built-in context menu.
    if let Some(settings) = webkit6::prelude::WebViewExt::settings(&webview) {
        settings.set_enable_developer_extras(true);
        unlock_high_refresh(&settings);
    }
    // Suppress WebKit's own right-click menu (it renders GTK-styled and clips off the
    // bottom-anchored surface). The frontend owns every right-click: icon menu, or the
    // dock menu on empty area — both drawn by the native Qt helper.
    webview.connect_context_menu(|_, _, _| true);

    // one Wayland connection, shared: dispatched on the wl thread, requests
    // (activate/close) sent from this thread. None if not on Wayland.
    let conn = Connection::connect_to_env().ok();
    let proxies: ProxyMap = Rc::new(RefCell::new(HashMap::new()));
    let last_json: Rc<RefCell<String>> = Rc::new(RefCell::new("[]".into()));
    // app_ids of the last task snapshot (to reship meta on a frontend reload) and
    // the set of app_ids whose name+icon the frontend already holds. Icons are
    // shipped ONCE per app_id via setAppMeta, kept off the per-window hot path.
    let last_ids: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let sent_meta: Rc<RefCell<HashSet<String>>> = Rc::new(RefCell::new(HashSet::new()));
    let resolver = Rc::new(RefCell::new(apps::Resolver::new()));
    let pins: Rc<RefCell<Vec<Pin>>> = Rc::new(RefCell::new(load_pins()));
    // the currently-open native menu helper (only one at a time) + a generation
    // so a superseded/killed menu's result can't act on the newer menu.
    let menu_child: Rc<RefCell<Option<std::process::Child>>> = Rc::new(RefCell::new(None));
    let menu_gen: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    // Minimize-geometry: the invisible anchor surface (published by the wl thread)
    // used as the panel reference, the frontend's resting icon rects (app_id ->
    // x,y,w,h), and the live windows (uuid -> app_id) so a rect can be applied per
    // window via org_kde_plasma_window.set_minimized_geometry.
    let anchor: Rc<RefCell<Option<WlSurface>>> = Rc::new(RefCell::new(None));
    let min_geoms: Rc<RefCell<HashMap<String, (i32, i32, i32, i32)>>> =
        Rc::new(RefCell::new(HashMap::new()));
    let win_apps: Rc<RefCell<Vec<(String, String)>>> = Rc::new(RefCell::new(Vec::new()));
    // last icon-window size (from Layout) so Input can centre its rect, and the
    // last input-region dims so the region can be restored after the icon window is
    // re-mapped to re-raise it above the plate (a re-map drops the region — ZPR-25).
    let icon_size: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((0, 0)));
    let last_input: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((0, 0)));
    let edit_focus_active = Rc::new(Cell::new(false));

    // Svelte -> Rust
    {
        let proxies = proxies.clone();
        let last_json = last_json.clone();
        let last_ids = last_ids.clone();
        let sent_meta = sent_meta.clone();
        let conn = conn.clone();
        let webview = webview.clone();
        let resolver = resolver.clone();
        let pins = pins.clone();
        let win = window.clone();
        let plate = plate.clone();
        let menu_child = menu_child.clone();
        let menu_gen = menu_gen.clone();
        let anchor = anchor.clone();
        let min_geoms = min_geoms.clone();
        let win_apps = win_apps.clone();
        let icon_size = icon_size.clone();
        let last_input = last_input.clone();
        let edit_focus_active = edit_focus_active.clone();
        let config = config.clone();
        ucm.connect_script_message_received(Some("dock"), move |_, value| {
            let raw = value.to_str().to_string();
            let Some(cmd) = bridge::parse(&raw) else {
                return;
            };
            match &cmd {
                bridge::Command::Ready => {
                    // frontend (re)loaded -> it has forgotten all meta; reship it
                    sent_meta.borrow_mut().clear();
                    send_app_meta(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &mut sent_meta.borrow_mut(),
                        &last_ids.borrow(),
                    );
                    push_tasks(&webview, &last_json.borrow());
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                    send_dock_mode(&webview, &config.borrow().dock_mode);
                }
                bridge::Command::Layout { w, h, zone } => {
                    // fixed icon window (max zoom); the plate reserves the space
                    let (iw, ih) = ((*w as i32).max(1), (*h as i32).max(1));
                    win.set_size_request(iw, ih);
                    icon_size.set((iw, ih));
                    plate_send(&plate, &format!("zone {}", *zone as i32));
                }
                bridge::Command::Plate { w, h } => {
                    plate_send(&plate, &format!("size {} {}", *w as i32, *h as i32));
                }
                bridge::Command::Input { w, h } => {
                    let (iw, ih) = (*w as i32, *h as i32);
                    last_input.set((iw, ih));
                    apply_input_region(&win, iw, ih, icon_size.get());
                }
                bridge::Command::Tooltip {
                    visible,
                    cx,
                    w,
                    h,
                    bottom,
                    name,
                } => {
                    let encoded_name = BASE64_STANDARD.encode(name.as_bytes());
                    plate_send(
                        &plate,
                        &format!(
                            "tooltip {} {} {} {} {} {}",
                            if *visible { 1 } else { 0 },
                            cx.round() as i32,
                            w.round().max(1.0) as i32,
                            h.round().max(1.0) as i32,
                            bottom.round().max(0.0) as i32,
                            encoded_name
                        ),
                    );
                }
                bridge::Command::Menu { spec } => {
                    show_native_menu(&webview, spec, &menu_child, &menu_gen)
                }
                bridge::Command::CloseMenu => {
                    dismiss_native_menu(&menu_child, &menu_gen);
                }
                bridge::Command::Inspector => {
                    if let Some(inspector) = webview.inspector() {
                        inspector.show();
                    }
                }
                bridge::Command::DockMode { mode } => {
                    config.borrow_mut().dock_mode = mode.clone();
                    save_config(&config.borrow());
                    plate_send(&plate, &format!("mode {mode}"));
                }
                bridge::Command::Launch { app_id } => {
                    dismiss_native_menu(&menu_child, &menu_gen);
                    launch_app(app_id);
                }
                bridge::Command::Pin { app_id } => {
                    {
                        let mut p = pins.borrow_mut();
                        if !p.iter().any(|pin| pin_has_app_id(pin, app_id)) {
                            p.push(app_pin(app_id));
                            save_pins(&p);
                        }
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::Unpin { app_id } => {
                    {
                        let mut p = pins.borrow_mut();
                        p.retain(|pin| !pin_has_app_id(pin, app_id));
                        save_pins(&p);
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::Reorder { order } => {
                    {
                        let mut p = pins.borrow_mut();
                        // reorder by the given pin ids (drag order); pull each listed
                        // pin out in order, then append any the frontend didn't list.
                        let mut next: Vec<Pin> = Vec::with_capacity(p.len());
                        for id in order {
                            if let Some(pos) = p.iter().position(|pin| &pin.id == id) {
                                next.push(p.remove(pos));
                            }
                        }
                        next.append(&mut p);
                        *p = next;
                        save_pins(&p);
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::AddSeparator { at } => {
                    {
                        let mut p = pins.borrow_mut();
                        let pin = separator_pin();
                        match at {
                            Some(i) => {
                                let i = (*i).min(p.len());
                                p.insert(i, pin);
                            }
                            None => p.push(pin),
                        }
                        save_pins(&p);
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::RemovePin { id } => {
                    {
                        let mut p = pins.borrow_mut();
                        p.retain(|pin| &pin.id != id);
                        save_pins(&p);
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::SetPresentation {
                    id,
                    name,
                    icon,
                    validate_icon,
                } => {
                    let result = normalize_presentation(name.as_deref(), icon.as_ref())
                        .and_then(|(name, icon)| {
                            let (current_icon, app_id) = pins
                                .borrow()
                                .iter()
                                .find(|pin| &pin.id == id)
                                .map(|pin| {
                                    (pin.icon.clone(), pin.source.app_id.clone())
                                })
                                .ok_or_else(|| "Pin no longer exists".to_string())?;
                            let derived_name = app_id
                                .as_deref()
                                .map(|app_id| resolver.borrow_mut().meta(app_id).0);
                            let name =
                                canonicalize_name_override(name, derived_name.as_deref());
                            if *validate_icon || icon != current_icon {
                                if let Some(spec) = &icon {
                                    resolver
                                        .borrow_mut()
                                        .resolve_icon_override(spec.src.as_str(), &spec.value)?;
                                }
                            }
                            let mut p = pins.borrow_mut();
                            let pin = p.iter_mut().find(|pin| &pin.id == id).unwrap();
                            pin.name = name;
                            pin.icon = icon;
                            save_pins(&p);
                            Ok(())
                        });
                    if result.is_ok() {
                        send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                    }
                    send_presentation_result(&webview, id, result.err().as_deref());
                }
                bridge::Command::ReloadPresentationIcon { id } => {
                    let spec = pins
                        .borrow()
                        .iter()
                        .find(|pin| &pin.id == id)
                        .and_then(|pin| pin.icon.clone());
                    let result = match spec {
                        Some(spec) => {
                            let mut resolver = resolver.borrow_mut();
                            resolver.invalidate_icon_override(spec.src.as_str(), &spec.value);
                            resolver
                                .resolve_icon_override(spec.src.as_str(), &spec.value)
                                .map(|_| ())
                        }
                        None => Err("This pin has no icon override".to_string()),
                    };
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                    send_presentation_result(&webview, id, result.err().as_deref());
                }
                bridge::Command::EditFocus { on } => {
                    edit_focus_active.set(*on);
                    if *on {
                        // Acquire focus reliably, then downgrade once JS has focused
                        // the input so an outside click can take focus and dismiss it.
                        win.set_keyboard_mode(KeyboardMode::Exclusive);
                        let webview = webview.clone();
                        let active = edit_focus_active.clone();
                        glib::idle_add_local_once(move || {
                            if !active.get() {
                                return;
                            }
                            webview.grab_focus();
                            webview.evaluate_javascript(
                                "window.__dock && window.__dock.editFocusReady && window.__dock.editFocusReady();",
                                None,
                                None,
                                None::<&gio::Cancellable>,
                                |_| {},
                            );
                        });
                    } else {
                        win.set_keyboard_mode(KeyboardMode::None);
                    }
                }
                bridge::Command::EditFocusSettled => {
                    if edit_focus_active.get() {
                        win.set_keyboard_mode(KeyboardMode::OnDemand);
                    }
                }
                bridge::Command::PinDrop { uris, at } => {
                    let mut added_pin_ids: Vec<String> = Vec::new();
                    let mut already: Vec<String> = Vec::new();
                    {
                        let mut p = pins.borrow_mut();
                        // insert at the drop position (advancing for multiple drops);
                        // None -> append.
                        let mut pos = at.map(|a| a.min(p.len()));
                        for uri in uris {
                            // only pin .desktop files that resolve to an installed
                            // application (validates it's a real desktop entry)
                            let Some(id) = desktop_id_from_uri(uri) else {
                                continue;
                            };
                            if gio::DesktopAppInfo::new(&format!("{id}.desktop")).is_none() {
                                continue;
                            }
                            if p.iter().any(|pin| pin_has_app_id(pin, &id)) {
                                already.push(id); // already pinned -> flash it, don't add
                                continue;
                            }
                            let pin = app_pin(&id);
                            added_pin_ids.push(pin.id.clone());
                            match pos {
                                Some(i) => {
                                    let i = i.min(p.len());
                                    p.insert(i, pin);
                                    pos = Some(i + 1);
                                }
                                None => p.push(pin),
                            }
                        }
                        if !added_pin_ids.is_empty() {
                            save_pins(&p);
                        }
                    }
                    if !added_pin_ids.is_empty() {
                        send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                    }
                    send_drop_result(&webview, &added_pin_ids, &already);
                }
                bridge::Command::MinGeom { rects } => {
                    {
                        let mut g = min_geoms.borrow_mut();
                        g.clear();
                        for r in rects {
                            g.insert(r.app_id.clone(), (r.x, r.y, r.w, r.h));
                        }
                    }
                    if let Some(conn) = &conn {
                        apply_min_geoms(
                            &anchor.borrow(),
                            &proxies.borrow(),
                            &win_apps.borrow(),
                            &min_geoms.borrow(),
                            conn,
                        );
                    }
                }
                bridge::Command::Activate { .. }
                | bridge::Command::Minimize { .. }
                | bridge::Command::Close { .. } => {
                    dismiss_native_menu(&menu_child, &menu_gen);
                    if let Some(conn) = &conn {
                        bridge::control(&cmd, &proxies.borrow(), conn);
                    }
                }
            }
        });
    }

    // Rust -> Svelte: stream window snapshots from the wl thread
    if let Some(conn) = conn {
        let (tx, rx) = async_channel::unbounded::<wl::Snapshot>();
        let (anchor_tx, anchor_rx) = async_channel::bounded::<WlSurface>(1);
        let conn_apply = conn.clone();
        wl::spawn(conn, tx, anchor_tx);

        // The wl thread publishes the mapped anchor surface once; store it and
        // apply any geometry already known to the windows already present.
        {
            let anchor = anchor.clone();
            let proxies = proxies.clone();
            let win_apps = win_apps.clone();
            let min_geoms = min_geoms.clone();
            let conn = conn_apply.clone();
            glib::spawn_future_local(async move {
                if let Ok(surface) = anchor_rx.recv().await {
                    *anchor.borrow_mut() = Some(surface);
                    apply_min_geoms(
                        &anchor.borrow(),
                        &proxies.borrow(),
                        &win_apps.borrow(),
                        &min_geoms.borrow(),
                        &conn,
                    );
                }
            });
        }

        let webview = webview.clone();
        let conn = conn_apply;
        glib::spawn_future_local(async move {
            while let Ok(mut snapshot) = rx.recv().await {
                // A heavy app map fires a burst of window events; only the newest
                // state matters. Collapse anything already queued so we do ONE
                // serialize + evaluate_javascript instead of N interrupts into the
                // WebKit render process while an animation is playing.
                while let Ok(newer) = rx.try_recv() {
                    snapshot = newer;
                }
                let mut map = proxies.borrow_mut();
                map.clear();
                let mut ids: Vec<String> = Vec::with_capacity(snapshot.len());
                // The hot per-window payload is the light `Task` itself (no name /
                // icon) — those are shipped once per app_id via setAppMeta below, so
                // a launch burst never re-marshals base64 icons through the bridge.
                let tasks: Vec<wl::Task> = snapshot
                    .iter()
                    .map(|(t, p)| {
                        map.insert(t.uuid.clone(), p.clone());
                        ids.push(t.app_id.clone());
                        t.clone()
                    })
                    .collect();
                drop(map);

                // remember uuid -> app_id and (re)point each live window's minimize
                // animation at its dock icon (no-op until the anchor + rects exist)
                *win_apps.borrow_mut() = snapshot
                    .iter()
                    .map(|(t, _)| (t.uuid.clone(), t.app_id.clone()))
                    .collect();
                apply_min_geoms(
                    &anchor.borrow(),
                    &proxies.borrow(),
                    &win_apps.borrow(),
                    &min_geoms.borrow(),
                    &conn,
                );

                send_app_meta(
                    &webview,
                    &mut resolver.borrow_mut(),
                    &mut sent_meta.borrow_mut(),
                    &ids,
                );
                *last_ids.borrow_mut() = ids;

                let json = serde_json::to_string(&tasks).unwrap_or_else(|_| "[]".into());
                // Dedup: a filtered portal/picker window still flips `dirty` on the
                // wl thread, producing a snapshot identical to the last one. Skip
                // the (otherwise wasted) evaluate_javascript so the render process
                // isn't interrupted for a no-op update.
                if *last_json.borrow() != json {
                    *last_json.borrow_mut() = json.clone();
                    push_tasks(&webview, &json);
                }
            }
        });
    }

    // 127.0.0.1 (not localhost) so we always hit the same vite server rather than
    // whichever IP stack `localhost` happens to resolve to.
    let url = std::env::var("DOCK_URL").unwrap_or_else(|_| "http://127.0.0.1:5173".into());
    webview.load_uri(&url);
    window.set_child(Some(&webview));
    window.present();

    // ZPR-25: the plate shares the Top layer with this icon window. KWin stacks
    // same-layer surfaces by map order, and the plate maps last (it waits for the
    // frontend's first size), so it lands ON TOP of the icons. When the plate
    // signals it's really mapped, re-map this window once so it re-appends above the
    // plate, then restore its input region.
    if let Some(stdout) = plate_stdout {
        let (mtx, mrx) = async_channel::bounded::<()>(1);
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut sent = false;
            for line in std::io::BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if !sent && line.trim() == "PLATE_MAPPED" {
                    let _ = mtx.send_blocking(());
                    sent = true; // keep draining stdout so the pipe can't fill
                }
            }
        });
        let window = window.clone();
        let icon_size = icon_size.clone();
        let last_input = last_input.clone();
        glib::spawn_future_local(async move {
            if mrx.recv().await.is_err() {
                return;
            }
            // Unmap now; re-map on the next main-loop idle so GTK processes a real
            // unmap->map (rather than coalescing it away) and the new surface is
            // re-appended at the top of the Top layer. Deferring to idle — not a
            // fixed delay — means the unmap is already flushed by the time we
            // present. The brief hidden window lands inside the startup phase where
            // the icons are still invisible, so there's no visible blink.
            window.set_visible(false);
            glib::idle_add_local_once(move || {
                window.present();
                // The re-mapped surface starts with no input region. Restore it from
                // the window's first frame tick, when the surface is guaranteed
                // realised — a fixed timer could fire before it exists and silently
                // no-op in apply_input_region.
                let win = window.clone();
                window.add_tick_callback(move |_, _| {
                    let (iw, ih) = last_input.get();
                    if iw > 0 && ih > 0 {
                        apply_input_region(&win, iw, ih, icon_size.get());
                    }
                    glib::ControlFlow::Break
                });
            });
        });
    }
}

/// Restrict the icon window's input to the dock silhouette (given width x height,
/// centred on the bottom of the `win_w` x `win_h` window) so clicks in the
/// transparent margins fall through to whatever is behind the dock.
fn apply_input_region(win: &ApplicationWindow, w: i32, h: i32, (win_w, win_h): (i32, i32)) {
    if win_w <= 0 || win_h <= 0 {
        return;
    }
    let Some(surface) = win.surface() else {
        return;
    };
    let iw = w.clamp(1, win_w);
    let ih = h.clamp(1, win_h);
    let x = ((win_w - iw) / 2).max(0);
    let y = (win_h - ih).max(0);
    let rect = gtk4::cairo::RectangleInt::new(x, y, iw, ih);
    surface.set_input_region(&gtk4::cairo::Region::create_rectangle(&rect));
}

/// Push a task-list JSON array into the frontend.
fn push_tasks(webview: &WebView, json: &str) {
    let script = format!("window.__dock && window.__dock.setTasks({json});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Point KWin's minimize/restore animation at our dock icons: for each live window
/// whose app has a known dock-icon rect, set that rect (relative to the invisible
/// anchor surface) as the window's taskbar geometry. No-op until the anchor
/// surface has been published by the wl thread.
fn apply_min_geoms(
    anchor: &Option<WlSurface>,
    proxies: &HashMap<String, OrgKdePlasmaWindow>,
    win_apps: &[(String, String)],
    geoms: &HashMap<String, (i32, i32, i32, i32)>,
    conn: &Connection,
) {
    let Some(anchor) = anchor else { return };
    for (uuid, app_id) in win_apps {
        let Some(&(x, y, w, h)) = geoms.get(app_id) else {
            continue;
        };
        if let Some(p) = proxies.get(uuid) {
            p.set_minimized_geometry(
                anchor,
                x.max(0) as u32,
                y.max(0) as u32,
                w.max(1) as u32,
                h.max(1) as u32,
            );
        }
    }
    let _ = conn.flush();
}

/// Tell the frontend how a drop resolved: stable ids of newly-created pins, and
/// app ids that were already pinned (so it can flash them).
fn send_drop_result(webview: &WebView, added_pin_ids: &[String], already: &[String]) {
    let added_json = serde_json::to_string(added_pin_ids).unwrap_or_else(|_| "[]".into());
    let already_json = serde_json::to_string(already).unwrap_or_else(|_| "[]".into());
    let script = format!(
        "window.__dock && window.__dock.dropResult && window.__dock.dropResult({added_json}, {already_json});"
    );
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Ship name+icon for any app_id the frontend hasn't been told about yet
/// (additive; `sent` remembers what's already gone across). This keeps the fat
/// base64 icons OFF the per-window update path — they cross the bridge once per
/// app_id, not on every window event during a launch burst.
fn send_app_meta(
    webview: &WebView,
    resolver: &mut apps::Resolver,
    sent: &mut HashSet<String>,
    ids: &[String],
) {
    let mut fresh = serde_json::Map::new();
    for id in ids {
        if id.is_empty() || sent.contains(id) {
            continue;
        }
        let (name, icon) = resolver.meta(id);
        fresh.insert(id.clone(), serde_json::json!({ "name": name, "icon": icon }));
        sent.insert(id.clone());
    }
    if fresh.is_empty() {
        return;
    }
    let json =
        serde_json::to_string(&serde_json::Value::Object(fresh)).unwrap_or_else(|_| "{}".into());
    let script = format!("window.__dock && window.__dock.setAppMeta({json});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Push the (enriched) pin list into the frontend: stored pin fields joined with
/// resolved presentation. App-kind pins derive name/icon from their app_id; other
/// kinds (later) carry their own — for now non-app pins get empty meta.
fn send_pins(webview: &WebView, resolver: &mut apps::Resolver, pins: &[Pin]) {
    let list: Vec<PinDto> = pins
        .iter()
        .map(|p| {
            let app_id = p.source.app_id.clone();
            let (derived_name, derived_icon) = match &app_id {
                Some(a) => resolver.meta(a),
                None => (String::new(), None),
            };
            // A stored override wins. Corrupt/stale external config falls back to
            // the derived icon but carries its error to the editor instead of
            // silently pretending the override worked.
            let name = p
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(derived_name);
            let (icon, icon_error) = match &p.icon {
                Some(ov) => match resolver.resolve_icon_override(ov.src.as_str(), &ov.value) {
                    Ok(icon) => (Some(icon), None),
                    Err(error) => (derived_icon, Some(error)),
                },
                None => (derived_icon, None),
            };
            PinDto {
                id: p.id.clone(),
                kind: p.kind.clone(),
                app_id,
                name,
                icon,
                name_override: p.name.clone(),
                icon_override: p.icon.clone(),
                icon_error,
            }
        })
        .collect();
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    let script = format!("window.__dock && window.__dock.setPins({json});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

fn send_presentation_result(webview: &WebView, id: &str, error: Option<&str>) {
    let payload = serde_json::json!({ "id": id, "error": error });
    let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
    let script = format!(
        "window.__dock && window.__dock.presentationResult && window.__dock.presentationResult({json});"
    );
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// `file:///path/App.desktop` -> `Some("App")` if the URI names a .desktop file.
/// gio::File handles uri parsing + percent-decoding.
fn desktop_id_from_uri(uri: &str) -> Option<String> {
    let name = gio::File::for_uri(uri).basename()?;
    name.to_str()?.strip_suffix(".desktop").map(str::to_string)
}

/// WebKitGTK clamps page rendering updates (rAF, CSS animations, compositing) to
/// ~60fps by default via the internal `PreferPageRenderingUpdatesNear60FPSEnabled`
/// feature — even on a 120Hz panel. GDK reports the true refresh, but the WebProcess
/// runs its rendering-update scheduler at the clamped 60. Turn the feature off so the
/// dock animates at the display's real refresh rate. Best-effort: no-op if this
/// WebKit build doesn't expose the feature.
fn unlock_high_refresh(settings: &webkit6::Settings) {
    let Some(features) = webkit6::Settings::all_features() else {
        eprintln!("[refresh] no WebKit feature list; leaving refresh at default");
        return;
    };
    let mut disabled = false;
    for i in 0..features.length() {
        let Some(feature) = features.get(i) else { continue };
        let id = feature.identifier().map(|g| g.to_string()).unwrap_or_default();
        // matches PreferPageRenderingUpdatesNear60FPSEnabled
        if id.to_lowercase().contains("60fps") {
            settings.set_feature_enabled(&feature, false);
            eprintln!("[refresh] disabled '{id}' -> render at display refresh rate");
            disabled = true;
        }
    }
    if !disabled {
        eprintln!("[refresh] no 60fps-clamp feature found; nothing to unlock");
    }
}

/// Launch an app by desktop id (handles Exec field codes / DBus activation).
fn launch_app(app_id: &str) {
    let desktop_id = format!("{app_id}.desktop");
    match gio::DesktopAppInfo::new(&desktop_id) {
        Some(info) => {
            if let Err(e) = info.launch(&[], None::<&gio::AppLaunchContext>) {
                eprintln!("[launch] {desktop_id}: {e}");
            }
        }
        None => eprintln!("[launch] no desktop entry for {app_id}"),
    }
}

/// Spawn the native Qt/Kvantum context-menu helper for one right-click. Forwards
/// the frontend's menu spec on stdin, then reads the chosen action id back on a
/// worker thread and hands it to window.__dock.menuResult (empty = dismissed).
///
/// Only one menu is up at a time: opening a new one kills the previous helper and
/// bumps a generation, so the killed helper's (empty) result is dropped instead
/// of dismissing the menu that just replaced it.
fn show_native_menu(
    webview: &WebView,
    spec: &serde_json::Value,
    menu_child: &Rc<RefCell<Option<std::process::Child>>>,
    menu_gen: &Rc<Cell<u64>>,
) {
    use std::io::{Read, Write};
    use std::process::Stdio;

    let Some(path) = menu_bin_path() else {
        eprintln!("[menu] could not locate svelte-dock-menu binary");
        return;
    };
    let spec_line = serde_json::to_string(spec).unwrap_or_else(|_| "{}".into());

    // supersede any menu that's still open
    let gen = menu_gen.get().wrapping_add(1);
    menu_gen.set(gen);
    kill_native_menu_child(menu_child);

    let mut child = match std::process::Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[menu] spawn {path:?} failed: {e}");
            return;
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{spec_line}");
    }
    let stdout = child.stdout.take();
    *menu_child.borrow_mut() = Some(child);

    let (tx, rx) = async_channel::bounded::<String>(1);
    std::thread::spawn(move || {
        let mut out = String::new();
        if let Some(mut so) = stdout {
            let _ = so.read_to_string(&mut out);
        }
        let _ = tx.send_blocking(out.lines().next().unwrap_or("").trim().to_string());
    });

    let webview = webview.clone();
    let menu_child = menu_child.clone();
    let menu_gen = menu_gen.clone();
    glib::spawn_future_local(async move {
        if let Ok(id) = rx.recv().await {
            // ignore results from a menu that's since been superseded/killed
            if menu_gen.get() != gen {
                return;
            }
            if let Some(mut c) = menu_child.borrow_mut().take() {
                let _ = c.wait(); // helper already exited; reap it
            }
            let esc = id.replace('\\', "\\\\").replace('\'', "\\'");
            let js = format!(
                "window.__dock && window.__dock.menuResult && window.__dock.menuResult('{esc}');"
            );
            webview.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
        }
    });
}

/// Dismiss the open native menu, if any, and invalidate the helper thread's
/// eventual result so it cannot close or act on a later menu.
fn dismiss_native_menu(
    menu_child: &Rc<RefCell<Option<std::process::Child>>>,
    menu_gen: &Rc<Cell<u64>>,
) {
    menu_gen.set(menu_gen.get().wrapping_add(1));
    kill_native_menu_child(menu_child);
}

fn kill_native_menu_child(menu_child: &Rc<RefCell<Option<std::process::Child>>>) {
    if let Some(mut child) = menu_child.borrow_mut().take() {
        let _ = child.kill();
        let _ = child.wait(); // reap it (dropping a Child would leave a zombie)
    }
}

/// Locate the sibling context-menu binary (built by build.rs next to us).
fn menu_bin_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("svelte-dock-menu")))
}

type PlateChild = Rc<RefCell<Option<std::process::Child>>>;

/// Spawn the sibling "svelte-dock-plate" binary (the frosted background). It
/// gets its own exe name -> own KWin class, so better-blur-dx blurs it while
/// this process is excluded. Communicates via the child's stdin.
fn spawn_plate() -> PlateChild {
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("svelte-dock-plate")));
    let Some(path) = path else {
        eprintln!("[plate] could not locate plate binary");
        return Rc::new(RefCell::new(None));
    };
    match std::process::Command::new(&path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
    {
        Ok(child) => Rc::new(RefCell::new(Some(child))),
        Err(e) => {
            eprintln!("[plate] spawn {path:?} failed: {e}");
            Rc::new(RefCell::new(None))
        }
    }
}

/// Send a line to the plate process's stdin ("size w h" / "zone z").
fn plate_send(child: &PlateChild, line: &str) {
    use std::io::Write;
    if let Some(c) = child.borrow_mut().as_mut() {
        if let Some(stdin) = c.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}");
            let _ = stdin.flush();
        }
    }
}

fn pins_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    std::path::PathBuf::from(cfg)
        .join("svelte-dock")
        .join("pins.json")
}

// --- Pin model (see docs/pin-model.md) ---------------------------------------
// Phase 1: typed, versioned pins that decouple identity (`id`) from the app_id.
// Only the `app` kind exists yet; `launch`/`match`/`name`/`icon`/`style`/`providers`
// are added in later phases (all with #[serde(default)] so old files keep loading).

const PINS_VERSION: u32 = 2;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Pin {
    /// Stable identity — THE dock key (replaces app_id as keyOf). Generated on
    /// create; survives renames/re-pins and lets non-app / duplicate pins exist.
    id: String,
    #[serde(default = "default_pin_kind")]
    kind: String,
    #[serde(default)]
    source: PinSource,
    /// ZPR-16 presentation overrides. Absent -> name/icon derived via the Resolver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<IconOverride>,
}

/// Stored icon override. Resolution is cached and refreshed explicitly; future
/// automatic policies can be added without changing the source/value contract.
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq)]
struct IconOverride {
    #[serde(default)]
    src: IconSource,
    #[serde(default)]
    value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum IconSource {
    Path,
    Theme,
    Dataurl,
    #[default]
    #[serde(other)]
    Unknown,
}

impl IconSource {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "path" => Ok(Self::Path),
            "theme" => Ok(Self::Theme),
            "dataurl" => Ok(Self::Dataurl),
            _ => Err("Unsupported icon source".to_string()),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Theme => "theme",
            Self::Dataurl => "dataurl",
            Self::Unknown => "unknown",
        }
    }
}

fn normalize_presentation(
    name: Option<&str>,
    icon: Option<&bridge::IconOverrideInput>,
) -> Result<(Option<String>, Option<IconOverride>), String> {
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    if name.is_some_and(|name| name.chars().count() > 256) {
        return Err("Display name is longer than 256 characters".to_string());
    }
    let icon = icon
        .map(|icon| {
            let value = icon.value.trim();
            if value.is_empty() {
                return Err("Icon value cannot be empty".to_string());
            }
            if value.len() > 16 * 1024 * 1024 {
                return Err("Icon value is too large".to_string());
            }
            Ok(IconOverride {
                src: IconSource::parse(icon.src.trim())?,
                value: value.to_string(),
            })
        })
        .transpose()?;
    Ok((name.map(str::to_string), icon))
}

fn canonicalize_name_override(
    name: Option<String>,
    derived_name: Option<&str>,
) -> Option<String> {
    match (name, derived_name) {
        (Some(name), Some(derived)) if name == derived => None,
        (name, _) => name,
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
struct PinSource {
    /// app-kind pins: the canonical .desktop id. (path/url/provider come later.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app_id: Option<String>,
}

fn default_pin_kind() -> String {
    "app".to_string()
}

/// On-disk shape: `{ "version": N, "pins": [ … ] }`.
#[derive(serde::Serialize, serde::Deserialize)]
struct PinStore {
    version: u32,
    pins: Vec<Pin>,
}

/// The frontend pin DTO: the stored pin fields joined with resolved presentation.
#[derive(serde::Serialize)]
struct PinDto {
    id: String,
    kind: String,
    app_id: Option<String>,
    name: String,
    icon: Option<String>,
    name_override: Option<String>,
    icon_override: Option<IconOverride>,
    icon_error: Option<String>,
}

/// A process-unique id (no uuid/rand dep): monotonic time + a counter, base-16.
fn gen_pin_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("u{nanos:x}{c:x}")
}

fn app_pin(app_id: &str) -> Pin {
    Pin {
        id: gen_pin_id(),
        kind: "app".to_string(),
        source: PinSource {
            app_id: Some(app_id.to_string()),
        },
        name: None,
        icon: None,
    }
}

fn separator_pin() -> Pin {
    Pin {
        id: gen_pin_id(),
        kind: "separator".to_string(),
        source: PinSource::default(),
        name: None,
        icon: None,
    }
}

fn pin_has_app_id(pin: &Pin, app_id: &str) -> bool {
    pin.source.app_id.as_deref() == Some(app_id)
}

fn load_pins() -> Vec<Pin> {
    let Ok(text) = std::fs::read_to_string(pins_path()) else {
        return Vec::new();
    };
    // current versioned format
    if let Ok(store) = serde_json::from_str::<PinStore>(&text) {
        return store.pins;
    }
    // legacy `Vec<String>` of app_ids -> migrate to typed pins and persist once
    if let Ok(old) = serde_json::from_str::<Vec<String>>(&text) {
        let pins: Vec<Pin> = old.iter().map(|a| app_pin(a)).collect();
        save_pins(&pins);
        return pins;
    }
    // unparseable: don't wipe it — start empty for this run, leave the file be
    eprintln!("[pins] {:?} unparseable; ignoring", pins_path());
    Vec::new()
}

fn save_pins(pins: &[Pin]) {
    let path = pins_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let store = PinStore {
        version: PINS_VERSION,
        pins: pins.to_vec(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&store) {
        let _ = std::fs::write(path, json);
    }
}

/// Persisted dock config (ZPR-9; the seed of the future Settings store). Extend with
/// more fields as settings land; unknown/missing fields fall back to defaults.
#[derive(serde::Serialize, serde::Deserialize)]
struct Config {
    #[serde(default = "default_dock_mode")]
    dock_mode: String,
}

fn default_dock_mode() -> String {
    "floating".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self { dock_mode: default_dock_mode() }
    }
}

#[cfg(test)]
mod pin_model_tests {
    use super::*;

    #[test]
    fn old_typed_pins_load_without_presentation_fields() {
        let json = r#"{
          "version": 2,
          "pins": [{
            "id": "pin-1",
            "kind": "app",
            "source": { "app_id": "org.example.App" }
          }]
        }"#;
        let store: PinStore = serde_json::from_str(json).unwrap();
        assert_eq!(store.pins.len(), 1);
        assert!(store.pins[0].name.is_none());
        assert!(store.pins[0].icon.is_none());
    }

    #[test]
    fn unknown_icon_sources_do_not_invalidate_the_pin_store() {
        let json = r#"{
          "version": 2,
          "pins": [{
            "id": "pin-1",
            "kind": "app",
            "source": { "app_id": "org.example.App" },
            "icon": { "src": "future-source", "value": "anything" }
          }]
        }"#;
        let store: PinStore = serde_json::from_str(json).unwrap();
        assert!(matches!(
            store.pins[0].icon.as_ref().map(|icon| icon.src),
            Some(IconSource::Unknown)
        ));
    }

    #[test]
    fn presentation_input_is_trimmed_and_typed() {
        let input = bridge::IconOverrideInput {
            src: "theme".to_string(),
            value: "  utilities-terminal  ".to_string(),
        };
        let (name, icon) = normalize_presentation(Some("  Terminal  "), Some(&input)).unwrap();
        assert_eq!(name.as_deref(), Some("Terminal"));
        let icon = icon.unwrap();
        assert!(matches!(icon.src, IconSource::Theme));
        assert_eq!(icon.value, "utilities-terminal");
    }

    #[test]
    fn derived_name_is_not_stored_as_an_override() {
        assert_eq!(
            canonicalize_name_override(Some("Kitty".to_string()), Some("Kitty")),
            None
        );
        assert_eq!(
            canonicalize_name_override(Some("kitty".to_string()), Some("Kitty")),
            Some("kitty".to_string())
        );
    }
}

fn config_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    std::path::PathBuf::from(cfg)
        .join("svelte-dock")
        .join("config.json")
}

fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(config: &Config) {
    let path = config_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, json);
    }
}

/// Restore the persisted dock float mode in the frontend (ZPR-9).
fn send_dock_mode(webview: &WebView, mode: &str) {
    let script = format!("window.__dock && window.__dock.setMode({mode:?});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}
