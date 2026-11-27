//! The dock surface the host talks to (docs/qml-dock-port.md): the QML dock in
//! its own Quickshell process (src/dock_qml.rs), or with
//! `SURFBOARD_DOCK_FRONTEND=rust` surfboard-rs in its place on the same
//! channel (src/dock_frontend.rs, docs/dock-channel.md). Every host → dock call is
//! `call(entry, args)`: one of the surface's entry names and its arguments as
//! JSON texts joined by ", ". `call_icons` is for the calls that carry rendered
//! icons, `call_bool` for the one whose result the host reads, and `reload`
//! restarts the surface. The WebKit page that was the other surface is gone
//! since package release 85.

pub type DockView = crate::dock_qml::QmlDock;
