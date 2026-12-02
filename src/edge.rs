//! The edge-reveal strip without GTK (docs/gtk-free-host.md): a wlr layer
//! surface on the host's own Wayland connection, drawn through `wl_shm` only.
//!
//! It is what `create_edge_trigger` made with GTK and gtk4-layer-shell: the
//! Overlay layer, anchored to the bottom edge, `exclusive_zone(-1)`, no
//! keyboard, namespace "dock", the size the host asks for. It reports what
//! the GTK window's controllers reported (pointer enter, motion and leave;
//! a drag's enter and leave; its own resizes), takes an input region made of
//! added and subtracted rectangles as cairo's region was, and paces itself
//! with frame callbacks as GTK's frame clock did: a draw or render request
//! runs one frame (tick callbacks, the hint's paint, the staged input
//! region, a commit, then after-paint callbacks), and the next waits for the
//! compositor's frame callback.
//!
//! Transparent, it attaches one 1x1 transparent pixel scaled to its size
//! (wp_viewporter), so it holds no pixels to speak of; while Settings shows
//! the hint it paints a full buffer at the output's fractional scale.

use std::cell::{Cell, RefCell};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::rc::Rc;
use std::time::Duration;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_data_device::{self, WlDataDevice},
    wl_data_device_manager::{DndAction, WlDataDeviceManager},
    wl_data_offer::WlDataOffer,
    wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_registry::{self, WlRegistry},
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::{self, WlSurface},
    wl_touch::{self, WlTouch},
};
use wayland_client::{event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

/// What the strip reports, as GTK's controllers on it did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Enter(f64, f64),
    Motion(f64, f64),
    Leave,
    DragEnter(f64, f64),
    DragLeave,
    /// The strip's size changed (the DrawingArea's `resize`); also the
    /// first configure of a strip made anew after its output went away.
    Resize,
    /// The Wayland connection broke: the compositor quit, crashed or
    /// restarted. Sent once; the strip stops reading its socket.
    Lost,
}

/// A rectangle in surface coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

/// An input region as cairo built it: rectangles added and cut, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Region(pub Vec<(bool, Rect)>);

impl Region {
    pub fn union_rectangle(&mut self, rect: Rect) {
        self.0.push((true, rect));
    }

    pub fn subtract_rectangle(&mut self, rect: Rect) {
        self.0.push((false, rect));
    }

    /// Whether `(x, y)` is in the region.
    #[cfg(test)]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.0.iter().fold(false, |inside, (add, r)| {
            let hit = x >= r.x && y >= r.y && x < r.x + r.width && y < r.y + r.height;
            if hit { *add } else { inside }
        })
    }
}

/// The output the strip is on, in global logical pixels (GdkMonitor).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub connector: Option<String>,
}

/// The settings hint: a white rounded band at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub alpha: f64,
    /// The configured strip height; the hint never covers the capture room
    /// above it.
    pub height: i32,
}

type Handler = Rc<dyn Fn(Event)>;
type Painter = Rc<dyn Fn() -> Option<Hint>>;

#[derive(Clone)]
pub struct EdgeTrigger(Rc<Inner>);

struct Inner {
    conn: Connection,
    queue: RefCell<EventQueue<State>>,
    state: RefCell<State>,
    handler: RefCell<Option<Handler>>,
    painter: RefCell<Option<Painter>>,
    ticks: RefCell<Vec<Box<dyn FnMut() -> bool>>>,
    after_paint: RefCell<Vec<Box<dyn FnOnce()>>>,
    /// A frame is queued to run on the next loop iteration.
    frame_queued: Cell<bool>,
    /// A frame was asked for while the last one's callback is outstanding.
    frame_wanted: Cell<bool>,
    region: RefCell<Option<Region>>,
    /// What the attached buffer shows.
    shown: Cell<Option<Shown>>,
}

/// The attached buffer's content: the hint (None: transparent), and the
/// size and scales it was painted for.
type Shown = (Option<Hint>, (i32, i32), u32, i32);

struct Output {
    global: u32,
    wl: WlOutput,
    connector: Option<String>,
    logical: (i32, i32, i32, i32),
    scale: i32,
}

struct Buffer {
    wl: WlBuffer,
    busy: bool,
}

struct State {
    compositor: WlCompositor,
    layer_shell: ZwlrLayerShellV1,
    viewporter: Option<WpViewporter>,
    fractional_manager: Option<WpFractionalScaleManagerV1>,
    /// The size last asked for, which a strip made anew asks for again.
    want: (i32, i32),
    shm: WlShm,
    seat: Option<WlSeat>,
    data_device_manager: Option<WlDataDeviceManager>,
    activation: Option<XdgActivationV1>,
    xdg_output_manager: Option<ZxdgOutputManagerV1>,
    outputs: Vec<Output>,
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    entered: Vec<WlOutput>,
    configured: bool,
    size: (i32, i32),
    /// `wp_fractional_scale_v1` preferred scale, in 120ths.
    scale120: u32,
    buffer_scale: i32,
    events: Vec<Event>,
    pointer: Option<WlPointer>,
    touch: Option<WlTouch>,
    pointer_inside: bool,
    /// The last button or touch press on the strip (GDK's implicit grab
    /// serial, which activation tokens carry).
    press_serial: u32,
    drag_offer: Option<WlDataOffer>,
    drag_serial: u32,
    drag_inside: bool,
    frame_callback: Option<WlCallback>,
    frame_done: bool,
    buffers: Vec<Buffer>,
    /// The compositor closed the strip (its output went away). It is made
    /// anew once an output is up, as gtk4-layer-shell re-created the GTK
    /// strip; the host carries on meanwhile.
    closed: bool,
}

impl EdgeTrigger {
    /// Connect, bind, and map the strip at `size`; None without Wayland or
    /// layer-shell.
    pub fn new(size: (i32, i32)) -> Option<Self> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let compositor: WlCompositor = globals.bind(&qh, 4..=6, ()).ok()?;
        let shm: WlShm = globals.bind(&qh, 1..=1, ()).ok()?;
        let layer_shell: ZwlrLayerShellV1 = globals.bind(&qh, 1..=4, ()).ok()?;
        let seat: Option<WlSeat> = globals.bind(&qh, 1..=8, ()).ok();
        let data_device_manager: Option<WlDataDeviceManager> = globals.bind(&qh, 1..=3, ()).ok();
        let activation: Option<XdgActivationV1> = globals.bind(&qh, 1..=1, ()).ok();
        let viewporter: Option<WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
        let fractional_manager: Option<WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
        let xdg_output_manager: Option<ZxdgOutputManagerV1> = globals.bind(&qh, 1..=3, ()).ok();
        let outputs = globals.contents().with_list(|list| {
            list.iter()
                .filter(|global| global.interface == WlOutput::interface().name)
                .map(|global| (global.name, global.version))
                .collect::<Vec<_>>()
        });
        let registry = globals.registry();
        let (surface, viewport, fractional, layer) =
            create_strip(&compositor, &layer_shell, viewporter.as_ref(), fractional_manager.as_ref(), size, &qh);
        let mut state = State {
            compositor,
            layer_shell,
            viewporter,
            fractional_manager,
            want: size,
            shm,
            seat,
            data_device_manager,
            activation,
            xdg_output_manager,
            outputs: Vec::new(),
            surface,
            layer,
            viewport,
            fractional,
            entered: Vec::new(),
            configured: false,
            size: (0, 0),
            scale120: 120,
            buffer_scale: 1,
            events: Vec::new(),
            pointer: None,
            touch: None,
            pointer_inside: false,
            press_serial: 0,
            drag_offer: None,
            drag_serial: 0,
            drag_inside: false,
            frame_callback: None,
            frame_done: false,
            buffers: Vec::new(),
            closed: false,
        };
        for (name, version) in outputs {
            state.add_output(registry, name, version, &qh);
        }
        if let (Some(manager), Some(seat)) = (&state.data_device_manager, &state.seat) {
            let _ = manager.get_data_device(seat, &qh, ());
        }
        // The first configure, the outputs' names and geometry.
        queue.roundtrip(&mut state).ok()?;
        queue.roundtrip(&mut state).ok()?;
        let inner = Rc::new(Inner {
            conn,
            queue: RefCell::new(queue),
            state: RefCell::new(state),
            handler: RefCell::new(None),
            painter: RefCell::new(None),
            ticks: RefCell::new(Vec::new()),
            after_paint: RefCell::new(Vec::new()),
            frame_queued: Cell::new(false),
            frame_wanted: Cell::new(false),
            region: RefCell::new(None),
            shown: Cell::new(None),
        });
        let trigger = EdgeTrigger(inner);
        trigger.watch_socket();
        trigger.queue_render();
        Some(trigger)
    }

    /// Dispatch the connection from the main loop (src/rt.rs).
    fn watch_socket(&self) {
        use calloop::generic::Generic;
        use calloop::{Interest, Mode, PostAction};
        let fd = self.0.conn.backend().poll_fd().try_clone_to_owned().expect("the Wayland socket can be watched");
        let weak = Rc::downgrade(&self.0);
        crate::rt::handle()
            .insert_source(Generic::new(fd, Interest::READ, Mode::Level), move |_, _, _| {
                // A dead socket stays readable (hang-up): stop watching it,
                // or the loop spins on it.
                let alive = weak.upgrade().is_some_and(|inner| EdgeTrigger(inner).pump());
                Ok(if alive { PostAction::Continue } else { PostAction::Remove })
            })
            .expect("the Wayland socket can be watched");
    }

    /// Read and dispatch what the compositor sent, then hand the strip's
    /// events to the host, outside any borrow of the Wayland state. False
    /// once the connection is lost (`Event::Lost` was the last event).
    fn pump(&self) -> bool {
        let (events, lost) = {
            let mut queue = self.0.queue.borrow_mut();
            let mut lost = false;
            if let Some(guard) = self.0.conn.prepare_read() {
                if let Err(error) = guard.read() {
                    if connection_lost(&error) {
                        eprintln!("[edge] the Wayland connection is lost: {error}");
                        lost = true;
                    }
                }
            }
            let mut state = self.0.state.borrow_mut();
            if lost {
                state.events.clear();
                state.events.push(Event::Lost);
            } else {
                let _ = queue.dispatch_pending(&mut state);
                // Closed with an output up (another one, or one back): make
                // the strip anew. Its first configure reports a Resize, on
                // which the host sends the input region again.
                if state.closed && !state.outputs.is_empty() {
                    state.remap(&queue.handle());
                    self.0.shown.set(None);
                    eprintln!("[edge] strip made anew");
                }
            }
            (std::mem::take(&mut state.events), lost)
        };
        let frame_done = std::mem::take(&mut self.0.state.borrow_mut().frame_done);
        // GTK compresses a run of motion events into its last one.
        let mut compressed: Vec<Event> = Vec::with_capacity(events.len());
        for event in events {
            if let (Some(Event::Motion(..)), Event::Motion(..)) = (compressed.last(), event) {
                compressed.pop();
            }
            compressed.push(event);
        }
        let handler = self.0.handler.borrow().clone();
        for event in compressed {
            if event == Event::Resize {
                self.queue_draw();
            }
            if let Some(handler) = &handler {
                handler(event);
            }
        }
        if lost {
            return false;
        }
        if frame_done && (self.0.frame_wanted.replace(false) || !self.0.ticks.borrow().is_empty()) {
            self.schedule_frame();
        }
        let _ = self.0.conn.flush();
        true
    }

    /// Receive the strip's events (`Event`).
    pub fn connect(&self, handler: impl Fn(Event) + 'static) {
        *self.0.handler.borrow_mut() = Some(Rc::new(handler));
    }

    /// Paint with `painter`'s hint, each frame (the DrawingArea's draw func).
    pub fn set_painter(&self, painter: impl Fn() -> Option<Hint> + 'static) {
        *self.0.painter.borrow_mut() = Some(Rc::new(painter));
    }

    pub fn width(&self) -> i32 {
        self.0.state.borrow().size.0
    }

    pub fn height(&self) -> i32 {
        self.0.state.borrow().size.1
    }

    /// Ask for a new size; `Event::Resize` follows once the compositor agrees.
    pub fn set_size(&self, width: i32, height: i32) {
        let mut state = self.0.state.borrow_mut();
        state.want = (width, height);
        if state.closed {
            return; // asked for again when the strip is made anew
        }
        state.layer.set_size(width.max(1) as u32, height.max(1) as u32);
        state.surface.commit();
        drop(state);
        let _ = self.0.conn.flush();
    }

    /// Stage the input region for the next frame's commit.
    pub fn set_input_region(&self, region: Region) {
        *self.0.region.borrow_mut() = Some(region);
    }

    /// The output the strip is on: the one it entered last.
    pub fn monitor(&self) -> Option<Monitor> {
        let state = self.0.state.borrow();
        let wl = state.entered.last()?;
        let output = state.outputs.iter().find(|output| output.wl == *wl)?;
        let (x, y, width, height) = output.logical;
        Some(Monitor { x, y, width, height, connector: output.connector.clone() })
    }

    /// The surface's scale: the compositor's fractional preference, else
    /// its integer buffer scale (`gdk_surface_get_scale`).
    pub fn scale(&self) -> f64 {
        let state = self.0.state.borrow();
        if state.fractional.is_some() {
            state.scale120 as f64 / 120.0
        } else {
            state.buffer_scale as f64
        }
    }

    /// Repaint on the next frame.
    pub fn queue_draw(&self) {
        self.request_frame();
    }

    /// Run a frame even if nothing changed (`gdk_surface_queue_render`).
    pub fn queue_render(&self) {
        self.request_frame();
    }

    /// Call `tick` once per frame until it returns false.
    pub fn add_tick_callback(&self, tick: impl FnMut() -> bool + 'static) {
        self.0.ticks.borrow_mut().push(Box::new(tick));
        self.request_frame();
    }

    /// Call `done` right after the next frame's commit (the frame clock's
    /// `after-paint`).
    pub fn connect_after_paint_once(&self, done: impl FnOnce() + 'static) {
        self.0.after_paint.borrow_mut().push(Box::new(done));
    }

    fn request_frame(&self) {
        if self.0.state.borrow().frame_callback.is_some() {
            self.0.frame_wanted.set(true);
            return;
        }
        self.schedule_frame();
    }

    fn schedule_frame(&self) {
        if self.0.frame_queued.replace(true) {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        crate::rt::timeout_once(Duration::ZERO, move || {
            if let Some(inner) = weak.upgrade() {
                inner.frame_queued.set(false);
                EdgeTrigger(inner).frame();
            }
        });
    }

    /// One frame: ticks, paint, input region, commit, after-paint.
    fn frame(&self) {
        if !self.0.state.borrow().configured || self.0.state.borrow().frame_callback.is_some() {
            self.0.frame_wanted.set(true);
            return;
        }
        let ticks = std::mem::take(&mut *self.0.ticks.borrow_mut());
        let mut kept = Vec::new();
        for mut tick in ticks {
            if tick() {
                kept.push(tick);
            }
        }
        let mut ticks = self.0.ticks.borrow_mut();
        kept.append(&mut ticks);
        *ticks = kept;
        drop(ticks);
        let hint = self.0.painter.borrow().clone().and_then(|painter| painter()).filter(|hint| hint.alpha > 0.0);
        {
            let mut state = self.0.state.borrow_mut();
            let qh = self.0.queue.borrow().handle();
            state.attach(hint, &self.0.shown, &qh);
            if let Some(region) = self.0.region.borrow_mut().take() {
                let wl_region: WlRegion = state.compositor.create_region(&qh, ());
                for (add, rect) in &region.0 {
                    if *add {
                        wl_region.add(rect.x, rect.y, rect.width, rect.height);
                    } else {
                        wl_region.subtract(rect.x, rect.y, rect.width, rect.height);
                    }
                }
                state.surface.set_input_region(Some(&wl_region));
                wl_region.destroy();
            }
            state.frame_callback = Some(state.surface.frame(&qh, ()));
            state.surface.commit();
        }
        let _ = self.0.conn.flush();
        // A compositor that never answers must not stall the strip: GTK's
        // frame clock gives up on a frame after a second as well.
        let weak = Rc::downgrade(&self.0);
        crate::rt::timeout_once(Duration::from_secs(1), move || {
            if let Some(inner) = weak.upgrade() {
                let stale = inner.state.borrow_mut().frame_callback.take();
                if stale.is_some() {
                    inner.state.borrow_mut().frame_done = true;
                    EdgeTrigger(inner).pump();
                }
            }
        });
        let after = std::mem::take(&mut *self.0.after_paint.borrow_mut());
        for done in after {
            done();
        }
    }

    /// An xdg-activation token for launching `app_id`, as GDK's Wayland
    /// launch context mints one: the last press on the strip's serial, the
    /// seat, and the app id (`X-Flatpak` or the desktop id). Blocks for the
    /// compositor's answer, as GDK does.
    pub fn activation_token(&self, app_id: &str) -> Option<String> {
        let (activation, seat, serial) = {
            let state = self.0.state.borrow();
            (state.activation.clone()?, state.seat.clone()?, state.press_serial)
        };
        let mut token_queue: EventQueue<TokenState> = self.0.conn.new_event_queue();
        let token = activation.get_activation_token(&token_queue.handle(), ());
        token.set_serial(serial, &seat);
        token.set_app_id(app_id.to_string());
        token.commit();
        let mut answer = TokenState(None);
        while answer.0.is_none() {
            if token_queue.blocking_dispatch(&mut answer).is_err() {
                break;
            }
        }
        token.destroy();
        let _ = self.0.conn.flush();
        // The blocking read may have queued the strip's own events.
        let weak = Rc::downgrade(&self.0);
        crate::rt::timeout_once(Duration::ZERO, move || {
            if let Some(inner) = weak.upgrade() {
                EdgeTrigger(inner).pump();
            }
        });
        answer.0
    }
}

impl State {
    /// Make the closed strip anew with the size last asked for: the old
    /// surface goes (as the protocol asks of a closed one) and the new one
    /// waits for its first configure. Outputs, seat and pointer stay.
    fn remap(&mut self, qh: &QueueHandle<State>) {
        self.layer.destroy();
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        if let Some(fractional) = self.fractional.take() {
            fractional.destroy();
        }
        self.surface.destroy();
        for buffer in self.buffers.drain(..) {
            buffer.wl.destroy();
        }
        let (surface, viewport, fractional, layer) = create_strip(
            &self.compositor,
            &self.layer_shell,
            self.viewporter.as_ref(),
            self.fractional_manager.as_ref(),
            self.want,
            qh,
        );
        self.surface = surface;
        self.viewport = viewport;
        self.fractional = fractional;
        self.layer = layer;
        self.entered.clear();
        self.configured = false;
        self.size = (0, 0);
        self.frame_callback = None;
        self.frame_done = false;
        self.closed = false;
    }

    fn add_output(&mut self, registry: &WlRegistry, name: u32, version: u32, qh: &QueueHandle<State>) {
        let wl: WlOutput = registry.bind(name, version.min(4), qh, ());
        if let Some(manager) = &self.xdg_output_manager {
            let _ = manager.get_xdg_output(&wl, qh, wl.clone());
        }
        self.outputs.push(Output { global: name, wl, connector: None, logical: (0, 0, 0, 0), scale: 1 });
    }

    /// Attach what the frame shows: the transparent pixel, scaled to the
    /// strip, or the hint at the output's scale. An unchanged picture is not
    /// attached again; the viewport follows the size every frame.
    fn attach(&mut self, hint: Option<Hint>, shown: &Cell<Option<Shown>>, qh: &QueueHandle<State>) {
        let size = (self.size.0.max(1), self.size.1.max(1));
        if let Some(viewport) = &self.viewport {
            viewport.set_destination(size.0, size.1);
        }
        let fractional = self.viewport.is_some() && self.fractional.is_some();
        let key: Shown = match (hint, &self.viewport) {
            // The scaled pixel fits any size.
            (None, Some(_)) => (None, (0, 0), 0, 0),
            _ => (hint, size, if fractional { self.scale120 } else { 0 }, if fractional { 1 } else { self.buffer_scale }),
        };
        if shown.get() == Some(key) {
            return;
        }
        let (width, height, buffer_scale) = match (hint, &self.viewport) {
            (None, Some(_)) => (1, 1, 1),
            _ if fractional => {
                let scaled = |v: i32| ((v as u32 * self.scale120 + 60) / 120).max(1) as i32;
                (scaled(size.0), scaled(size.1), 1)
            }
            _ => (size.0 * self.buffer_scale, size.1 * self.buffer_scale, self.buffer_scale),
        };
        let pixels = paint(hint, size, (width, height));
        if let Some(buffer) = self.buffer(width, height, &pixels, qh) {
            self.surface.set_buffer_scale(buffer_scale);
            self.surface.attach(Some(&buffer), 0, 0);
            self.surface.damage_buffer(0, 0, width, height);
            shown.set(Some(key));
        }
    }

    /// A buffer holding `pixels` (ARGB8888, premultiplied), reusing a free
    /// one of the same size.
    fn buffer(&mut self, width: i32, height: i32, pixels: &[u8], qh: &QueueHandle<State>) -> Option<WlBuffer> {
        self.buffers.retain(|buffer| {
            if !buffer.busy {
                buffer.wl.destroy();
            }
            buffer.busy
        });
        let len = (width * height * 4) as usize;
        let memfd = unsafe { libc::memfd_create(c"surfboard-edge".as_ptr(), libc::MFD_CLOEXEC) };
        if memfd < 0 {
            return None;
        }
        // SAFETY: a fresh file descriptor owned here.
        let fd = unsafe { OwnedFd::from_raw_fd(memfd) };
        let file = std::fs::File::from(fd);
        use std::io::Write;
        (&file).write_all(pixels).ok()?;
        debug_assert_eq!(pixels.len(), len);
        let pool: WlShmPool = self.shm.create_pool(file.as_fd(), len as i32, qh, ());
        let wl = pool.create_buffer(0, width, height, width * 4, wl_shm::Format::Argb8888, qh, ());
        pool.destroy();
        self.buffers.push(Buffer { wl: wl.clone(), busy: true });
        Some(wl)
    }
}

/// A strip: its surface, viewport and fractional scale where the compositor
/// has them, and its layer surface (GTK's layer, anchor, exclusive zone,
/// keyboard mode and namespace) at `size`, committed for its first configure.
fn create_strip(
    compositor: &WlCompositor,
    layer_shell: &ZwlrLayerShellV1,
    viewporter: Option<&WpViewporter>,
    fractional_manager: Option<&WpFractionalScaleManagerV1>,
    size: (i32, i32),
    qh: &QueueHandle<State>,
) -> (WlSurface, Option<WpViewport>, Option<WpFractionalScaleV1>, ZwlrLayerSurfaceV1) {
    let surface = compositor.create_surface(qh, ());
    let viewport = viewporter.map(|viewporter| viewporter.get_viewport(&surface, qh, ()));
    let fractional = fractional_manager.map(|manager| manager.get_fractional_scale(&surface, qh, ()));
    let layer = layer_shell.get_layer_surface(&surface, None, Layer::Overlay, "dock".to_string(), qh, ());
    layer.set_anchor(Anchor::Bottom);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(size.0.max(1) as u32, size.1.max(1) as u32);
    surface.commit();
    (surface, viewport, fractional, layer)
}

/// A failed read that ends the connection: the compositor hung up (it quit,
/// crashed or restarted) or ended it over a protocol error. Only a spurious
/// wakeup, which would block, leaves it usable.
fn connection_lost(error: &wayland_client::backend::WaylandError) -> bool {
    !matches!(error, wayland_client::backend::WaylandError::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock)
}

/// The hint in a `width` x `height` buffer for a `size` strip: a white
/// rounded band, the configured height tall, radius min(h / 2, 4), at the
/// bottom (the GTK draw func's path).
fn paint(hint: Option<Hint>, size: (i32, i32), buffer: (i32, i32)) -> Vec<u8> {
    use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    let Some(hint) = hint else {
        return vec![0; (buffer.0 * buffer.1 * 4) as usize];
    };
    let Some(mut pixmap) = Pixmap::new(buffer.0 as u32, buffer.1 as u32) else {
        return vec![0; (buffer.0 * buffer.1 * 4) as usize];
    };
    let h = f64::from(hint.height.min(size.1)) as f32;
    let w = size.0 as f32;
    let top = size.1 as f32 - h;
    let r = (h / 2.0).min(4.0);
    // Cubic quarter circles, as cairo approximates its arcs.
    let k = 0.552_284_8 * r;
    let mut path = PathBuilder::new();
    path.move_to(r, top);
    path.line_to(w - r, top);
    path.cubic_to(w - r + k, top, w, top + r - k, w, top + r);
    path.line_to(w, top + h - r);
    path.cubic_to(w, top + h - r + k, w - r + k, top + h, w - r, top + h);
    path.line_to(r, top + h);
    path.cubic_to(r - k, top + h, 0.0, top + h - r + k, 0.0, top + h - r);
    path.line_to(0.0, top + r);
    path.cubic_to(0.0, top + r - k, r - k, top, r, top);
    path.close();
    if let Some(path) = path.finish() {
        let mut paint = Paint::default();
        let alpha = (0.4 * hint.alpha).clamp(0.0, 1.0) as f32;
        paint.set_color_rgba8(255, 255, 255, (alpha * 255.0).round() as u8);
        paint.anti_alias = true;
        let transform = Transform::from_scale(buffer.0 as f32 / size.0 as f32, buffer.1 as f32 / size.1 as f32);
        pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
    // Premultiplied RGBA to little-endian ARGB8888 (B, G, R, A).
    let mut data = pixmap.take();
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    data
}

struct TokenState(Option<String>);

impl Dispatch<XdgActivationTokenV1, ()> for TokenState {
    fn event(state: &mut Self, _: &XdgActivationTokenV1, event: xdg_activation_token_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            state.0 = Some(token);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(state: &mut Self, registry: &WlRegistry, event: wl_registry::Event, _: &GlobalListContents, _: &Connection, qh: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } if interface == WlOutput::interface().name => {
                state.add_output(registry, name, version, qh);
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(index) = state.outputs.iter().position(|output| output.global == name) {
                    let output = state.outputs.remove(index);
                    state.entered.retain(|wl| *wl != output.wl);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for State {
    fn event(state: &mut Self, output: &WlOutput, event: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(entry) = state.outputs.iter_mut().find(|entry| entry.wl == *output) else { return };
        match event {
            wl_output::Event::Name { name } => entry.connector = Some(name),
            wl_output::Event::Scale { factor } => entry.scale = factor,
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputV1, WlOutput> for State {
    fn event(state: &mut Self, _: &ZxdgOutputV1, event: zxdg_output_v1::Event, output: &WlOutput, _: &Connection, _: &QueueHandle<Self>) {
        let Some(entry) = state.outputs.iter_mut().find(|entry| entry.wl == *output) else { return };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                entry.logical.0 = x;
                entry.logical.1 = y;
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                entry.logical.2 = width;
                entry.logical.3 = height;
            }
            zxdg_output_v1::Event::Name { name } if entry.connector.is_none() => entry.connector = Some(name),
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for State {
    fn event(state: &mut Self, _: &WlSurface, event: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_surface::Event::Enter { output } => {
                state.entered.retain(|wl| *wl != output);
                state.entered.push(output);
            }
            wl_surface::Event::Leave { output } => state.entered.retain(|wl| *wl != output),
            wl_surface::Event::PreferredBufferScale { factor } => state.buffer_scale = factor.max(1),
            _ => {}
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.scale120 = scale.max(1);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn event(state: &mut Self, layer: &ZwlrLayerSurfaceV1, event: zwlr_layer_surface_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                let size = (width as i32, height as i32);
                state.configured = true;
                if size != state.size {
                    state.size = size;
                    state.events.push(Event::Resize);
                }
            }
            // The output went away (a VT switch takes them all). The host
            // carries on; pump() makes the strip anew once an output is up.
            // A pointer or drag over the old one has left it.
            zwlr_layer_surface_v1::Event::Closed => {
                eprintln!("[edge] the compositor closed the strip; it is made anew once an output is up");
                state.closed = true;
                state.configured = false;
                if std::mem::take(&mut state.pointer_inside) {
                    state.events.push(Event::Leave);
                }
                if std::mem::take(&mut state.drag_inside) {
                    state.events.push(Event::DragLeave);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlCallback, ()> for State {
    fn event(state: &mut Self, callback: &WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = event {
            if state.frame_callback.as_ref() == Some(callback) {
                state.frame_callback = None;
                state.frame_done = true;
            }
        }
    }
}

impl Dispatch<WlBuffer, ()> for State {
    fn event(state: &mut Self, buffer: &WlBuffer, event: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            if let Some(entry) = state.buffers.iter_mut().find(|entry| entry.wl == *buffer) {
                entry.busy = false;
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(state: &mut Self, seat: &WlSeat, event: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(capabilities) } = event {
            if capabilities.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if capabilities.contains(wl_seat::Capability::Touch) && state.touch.is_none() {
                state.touch = Some(seat.get_touch(qh, ()));
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(state: &mut Self, _: &WlPointer, event: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_pointer::Event::Enter { surface, surface_x, surface_y, .. } if surface == state.surface => {
                state.pointer_inside = true;
                state.events.push(Event::Enter(surface_x, surface_y));
            }
            wl_pointer::Event::Leave { surface, .. } if surface == state.surface => {
                state.pointer_inside = false;
                state.events.push(Event::Leave);
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => state.events.push(Event::Motion(surface_x, surface_y)),
            wl_pointer::Event::Button { serial, state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } => {
                state.press_serial = serial;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlTouch, ()> for State {
    fn event(state: &mut Self, _: &WlTouch, event: wl_touch::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_touch::Event::Down { serial, surface, .. } = event {
            if surface == state.surface {
                state.press_serial = serial;
            }
        }
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(state: &mut Self, _: &WlDataDevice, event: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_data_device::Event::Enter { serial, surface, x, y, id } => {
                if let Some(old) = state.drag_offer.take() {
                    old.destroy();
                }
                if surface == state.surface {
                    // No drop target on the strip: GTK answers every enter
                    // and motion with no actions and no type.
                    if let Some(offer) = &id {
                        refuse(offer, serial, state.data_device_manager.as_ref());
                    }
                    state.drag_inside = true;
                    state.events.push(Event::DragEnter(x, y));
                }
                state.drag_offer = id;
                state.drag_serial = serial;
            }
            wl_data_device::Event::Motion { .. } => {
                if let (true, Some(offer)) = (state.drag_inside, &state.drag_offer) {
                    refuse(offer, state.drag_serial, state.data_device_manager.as_ref());
                }
            }
            wl_data_device::Event::Leave | wl_data_device::Event::Drop => {
                if std::mem::take(&mut state.drag_inside) {
                    state.events.push(Event::DragLeave);
                }
                if let Some(offer) = state.drag_offer.take() {
                    offer.destroy();
                }
            }
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }

    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

fn refuse(offer: &WlDataOffer, serial: u32, manager: Option<&WlDataDeviceManager>) {
    if manager.is_some_and(|manager| manager.version() >= 3) {
        offer.set_actions(DndAction::empty(), DndAction::empty());
    }
    offer.accept(serial, None);
}

macro_rules! ignore_events {
    ($($proxy:ty),* $(,)?) => {$(
        impl Dispatch<$proxy, ()> for State {
            fn event(_: &mut Self, _: &$proxy, _: <$proxy as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}

ignore_events!(
    WlCompositor,
    WlShm,
    WlShmPool,
    WlRegion,
    WlDataDeviceManager,
    WlDataOffer,
    ZwlrLayerShellV1,
    XdgActivationV1,
    WpViewporter,
    WpViewport,
    WpFractionalScaleManagerV1,
    ZxdgOutputManagerV1,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_add_and_cut_in_order() {
        let mut region = Region::default();
        region.union_rectangle(Rect::new(0, 0, 100, 10));
        region.subtract_rectangle(Rect::new(40, 0, 20, 10));
        assert!(region.contains(10, 5));
        assert!(!region.contains(45, 5));
        assert!(region.contains(60, 5));
        assert!(!region.contains(100, 5));
    }

    #[test]
    fn only_a_read_that_would_block_keeps_the_connection() {
        use std::io::{Error, ErrorKind};
        use wayland_client::backend::{protocol::ProtocolError, WaylandError};
        assert!(!connection_lost(&WaylandError::Io(Error::from(ErrorKind::WouldBlock))));
        assert!(connection_lost(&WaylandError::Io(Error::from(ErrorKind::BrokenPipe))));
        assert!(connection_lost(&WaylandError::Io(Error::from(ErrorKind::ConnectionReset))));
        assert!(connection_lost(&WaylandError::Protocol(ProtocolError {
            code: 0,
            object_id: 1,
            object_interface: "wl_display".into(),
            message: String::new(),
        })));
    }

    #[test]
    fn the_hint_is_a_white_band_at_the_bottom() {
        let pixels = paint(Some(Hint { alpha: 1.0, height: 4 }), (20, 10), (30, 15));
        let at = |x: usize, y: usize| &pixels[(y * 30 + x) * 4..][..4];
        assert_eq!(at(15, 2), &[0, 0, 0, 0], "transparent above the band");
        let band = at(15, 12);
        assert_eq!(band[3], 102, "white at 0.4 alpha");
        assert_eq!(band[0], band[3]);
        assert!(paint(None, (20, 10), (20, 10)).iter().all(|&b| b == 0));
    }
}
