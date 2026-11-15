//! Small session D-Bus control surface and its `--pin` client.

use std::sync::mpsc;

use async_channel::Sender;
use gtk4::gio;
use gtk4::gio::prelude::FileExt;

use crate::pinning::{PinBatch, PinError};

pub const BUS_NAME: &str = "dock.surfboard.Control";
pub const OBJECT_PATH: &str = "/dock/surfboard/Control";
pub const INTERFACE: &str = "dock.surfboard.Control";

pub struct PinRequest {
    pub targets: Vec<String>,
    /// `PinAvailable`: pin what can be and return the rest refused, as a drop
    /// does. `Pin`: all or nothing.
    pub partial: bool,
    response: mpsc::Sender<Result<(PinBatch, Vec<PinError>), String>>,
}

impl PinRequest {
    pub fn respond(self, result: Result<(PinBatch, Vec<PinError>), String>) {
        let _ = self.response.send(result);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ClientResult {
    pub added_app_ids: Vec<String>,
    pub already_app_ids: Vec<String>,
    /// Each target not pinned, and why.
    pub refused: Vec<(String, String)>,
}

#[derive(Clone)]
struct ControlService {
    requests: Sender<PinRequest>,
}

#[zbus::interface(name = "dock.surfboard.Control")]
impl ControlService {
    /// All or nothing: one target that cannot be pinned refuses the request.
    fn pin(&self, targets: Vec<String>) -> zbus::fdo::Result<(Vec<String>, Vec<String>)> {
        let (result, _) = self.request(targets, false)?;
        Ok((result.added_app_ids, result.already_app_ids))
    }

    /// As a drop on the dock: what can be pinned is, the rest come back as
    /// (target, reason), and the dock names them in a notification.
    fn pin_available(
        &self,
        targets: Vec<String>,
    ) -> zbus::fdo::Result<(Vec<String>, Vec<String>, Vec<(String, String)>)> {
        let (result, refused) = self.request(targets, true)?;
        let refused = refused
            .iter()
            .map(|error| (error.target().unwrap_or_default().to_string(), error.reason().to_string()))
            .collect();
        Ok((result.added_app_ids, result.already_app_ids, refused))
    }
}

impl ControlService {
    fn request(&self, targets: Vec<String>, partial: bool) -> zbus::fdo::Result<(PinBatch, Vec<PinError>)> {
        if targets.is_empty() {
            return Err(zbus::fdo::Error::InvalidArgs(
                "at least one path or URI is required".to_string(),
            ));
        }

        let (response, receiver) = mpsc::channel();
        self.requests
            .send_blocking(PinRequest {
                targets,
                partial,
                response,
            })
            .map_err(|_| zbus::fdo::Error::Failed("the dock is shutting down".to_string()))?;
        let result = receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => zbus::fdo::Error::TimedOut(
                    "the dock did not finish the request within 10 seconds".to_string(),
                ),
                mpsc::RecvTimeoutError::Disconnected => {
                    zbus::fdo::Error::Failed("the dock did not finish the request".to_string())
                }
            })?;
        result.map_err(zbus::fdo::Error::InvalidArgs)
    }
}

/// Own the control name on the session bus. zbus runs the object server on its
/// internal executor; this thread only keeps the connection alive.
pub fn serve(requests: Sender<PinRequest>) {
    let _ = std::thread::Builder::new()
        .name("dock-control".to_string())
        .spawn(move || {
            let connection = zbus::blocking::connection::Builder::session()
                .and_then(|builder| builder.name(BUS_NAME))
                .and_then(|builder| builder.serve_at(OBJECT_PATH, ControlService { requests }))
                .and_then(|builder| builder.build());
            let _connection = match connection {
                Ok(connection) => connection,
                Err(error) => {
                    eprintln!("[control] could not expose {BUS_NAME}: {error}");
                    return;
                }
            };
            loop {
                std::thread::park();
            }
        });
}

/// Send an external pin request to the already-running dock.
pub fn pin(targets: &[String]) -> Result<ClientResult, String> {
    if targets.is_empty() {
        return Err("at least one path or URI is required".to_string());
    }
    // Resolve relative shell arguments in the client process. Sending them raw
    // would incorrectly make the long-running dock interpret them relative to
    // its own startup directory.
    let targets: Vec<String> = targets
        .iter()
        .map(|target| {
            if target.trim().is_empty() {
                return Err("pin targets cannot be empty".to_string());
            }
            if target.contains('\0') {
                return Err("pin targets cannot contain a NUL byte".to_string());
            }
            Ok(gio::File::for_commandline_arg(target).uri().to_string())
        })
        .collect::<Result<_, _>>()?;
    let connection = zbus::blocking::Connection::session()
        .map_err(|error| format!("could not connect to the session bus: {error}"))?;
    let proxy = zbus::blocking::Proxy::new(&connection, BUS_NAME, OBJECT_PATH, INTERFACE)
        .map_err(|error| format!("could not create the dock control client: {error}"))?;
    let rejected = |error: zbus::Error| format!("the running dock rejected the pin request: {error}");
    match proxy.call::<_, _, (Vec<String>, Vec<String>, Vec<(String, String)>)>("PinAvailable", &targets) {
        Ok((added_app_ids, already_app_ids, refused)) => Ok(ClientResult {
            added_app_ids,
            already_app_ids,
            refused,
        }),
        // A dock started before PinAvailable existed: all or nothing.
        Err(zbus::Error::MethodError(name, _, _)) if name.as_str() == "org.freedesktop.DBus.Error.UnknownMethod" => {
            let (added_app_ids, already_app_ids): (Vec<String>, Vec<String>) =
                proxy.call("Pin", &targets).map_err(rejected)?;
            Ok(ClientResult {
                added_app_ids,
                already_app_ids,
                refused: Vec::new(),
            })
        }
        Err(error) => Err(rejected(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_names_form_one_stable_namespace() {
        assert!(BUS_NAME.starts_with("dock.surfboard"));
        assert!(INTERFACE.starts_with(BUS_NAME));
        assert!(OBJECT_PATH.starts_with("/dock/surfboard"));
    }

    #[test]
    fn empty_client_target_is_rejected_before_bus_access() {
        let error = pin(&["  ".to_string()]).unwrap_err();
        assert_eq!(error, "pin targets cannot be empty");
    }
}
