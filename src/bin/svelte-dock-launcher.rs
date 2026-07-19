//! Minimal process-group-isolated launcher for non-D-Bus desktop actions.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [app_id, action] = &args[1..] else {
        eprintln!("usage: svelte-dock-launcher <app-id> <action>");
        return ExitCode::FAILURE;
    };
    let desktop_id = format!("{app_id}.desktop");
    let Some(info) = gio::DesktopAppInfo::new(&desktop_id) else {
        eprintln!("[launch] no desktop entry for {app_id}");
        return ExitCode::FAILURE;
    };
    if !info.list_actions().iter().any(|id| id.as_str() == action) {
        eprintln!("[launch] {desktop_id}: no desktop action {action:?}");
        return ExitCode::FAILURE;
    }

    info.launch_action(action, None::<&gio::AppLaunchContext>);
    flush_session_bus();
    ExitCode::SUCCESS
}

/// GIO queues D-Bus actions and desktop-launch notifications asynchronously.
/// Make their handoff durable before this short-lived process exits.
fn flush_session_bus() {
    let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return;
    };
    if let Err(error) = connection.flush_sync(None::<&gio::Cancellable>) {
        eprintln!("[launch] could not flush session bus: {error}");
    }
}
