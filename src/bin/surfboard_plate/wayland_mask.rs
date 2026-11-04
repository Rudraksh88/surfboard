use std::error::Error;
use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, glib, graphene, ApplicationWindow};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_compositor, wl_region, wl_registry, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
use wayland_protocols::wp::alpha_modifier::v1::client::{
    wp_alpha_modifier_surface_v1, wp_alpha_modifier_v1,
};
use wayland_protocols_plasma::blur::client::{org_kde_kwin_blur, org_kde_kwin_blur_manager};
use wayland_protocols_plasma::contrast::client::{
    org_kde_kwin_contrast, org_kde_kwin_contrast_manager,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

unsafe extern "C" {
    fn gdk_wayland_display_get_wl_display(display: *mut gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_surface_get_wl_surface(surface: *mut gdk::ffi::GdkSurface) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

pub struct SurfaceEffect {
    wayland: Option<WaylandMask>,
}

impl SurfaceEffect {
    /// The window's child must be a [`BlurRegion`] for the blur region to
    /// reach the compositor under GTK 4.24 (see `gtk_owns_background_effect`).
    #[allow(dead_code)]
    pub fn new(window: &ApplicationWindow) -> Option<Self> {
        Self::from_window(window, None)
    }

    /// Opt in only for surfaces whose compositor blur also follows the
    /// committed alpha multiplier. The plate keeps its existing slide path.
    #[allow(dead_code)]
    pub fn with_opacity(window: &ApplicationWindow, opacity: f64) -> Option<Self> {
        Self::from_window(window, Some(opacity))
    }

    fn from_window(window: &ApplicationWindow, opacity: Option<f64>) -> Option<Self> {
        let gdk_surface = window.surface()?;
        let region = window.child().and_downcast::<BlurRegion>();
        let wayland = match WaylandMask::new(&gdk_surface, opacity, region) {
            Ok(mask) => Some(mask),
            Err(error) => {
                eprintln!("[surface-effect] compositor effect unavailable: {error}");
                None
            }
        };
        Some(Self { wayland })
    }

    pub fn apply(&self, spans: &[SpanRect]) {
        if let Some(wayland) = &self.wayland {
            wayland.apply(spans);
        }
    }

    /// Stage opacity and full damage for GDK's next surface commit. The
    /// caller must queue a render; committing here could publish GTK's
    /// pending geometry before its matching buffer is ready.
    #[allow(dead_code)]
    pub fn set_opacity(&self, opacity: f64) -> bool {
        let Some(wayland) = &self.wayland else {
            return false;
        };
        let Some(alpha) = &wayland.alpha else {
            return false;
        };
        alpha.set_multiplier(alpha_multiplier(opacity));
        wayland.damage();
        true
    }

    #[allow(dead_code)]
    pub fn has_opacity(&self) -> bool {
        self.wayland
            .as_ref()
            .is_some_and(|wayland| wayland.alpha.is_some())
    }

    #[allow(dead_code)]
    pub fn damage(&self) {
        if let Some(wayland) = &self.wayland {
            wayland.damage();
        }
    }

    #[allow(dead_code)]
    pub fn is_available(&self) -> bool {
        self.wayland.is_some()
    }
}

struct WaylandMask {
    connection: Connection,
    _queue: EventQueue<MaskState>,
    compositor: wl_compositor::WlCompositor,
    surface: wl_surface::WlSurface,
    alpha: Option<wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1>,
    effect: Effect,
}

enum Effect {
    Ext(ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1),
    Legacy {
        blur: org_kde_kwin_blur::OrgKdeKwinBlur,
        contrast: Option<org_kde_kwin_contrast::OrgKdeKwinContrast>,
    },
    /// GTK owns the surface's background effect (see
    /// `gtk_owns_background_effect`): the region goes through the content.
    Gdk(BlurRegion),
    /// GTK owns it and the window has no [`BlurRegion`]: no blur region.
    None,
}

impl WaylandMask {
    fn new(
        gdk_surface: &gdk::Surface,
        opacity: Option<f64>,
        region: Option<BlurRegion>,
    ) -> Result<Self, Box<dyn Error>> {
        let display = gdk_surface.display();
        let display_ptr = unsafe { gdk_wayland_display_get_wl_display(display.to_glib_none().0) };
        let surface_ptr =
            unsafe { gdk_wayland_surface_get_wl_surface(gdk_surface.to_glib_none().0) };
        if display_ptr.is_null() || surface_ptr.is_null() {
            return Err("not a GTK Wayland surface".into());
        }

        // Guest mode neither owns nor closes GTK's display. The wrapped surface
        // remains GDK-owned; we only use it as the target of KDE effect objects.
        let backend = unsafe { Backend::from_foreign_display(display_ptr.cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<MaskState>(&connection)?;
        let qh = queue.handle();
        let compositor = globals.bind::<wl_compositor::WlCompositor, _, _>(&qh, 1..=6, ())?;
        let surface_id =
            unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface_ptr.cast())? };
        let surface = wl_surface::WlSurface::from_id(&connection, surface_id)?;
        let effect = if let Ok(manager) =
            globals.bind::<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1, _, _>(
                &qh,
                1..=1,
                (),
            ) {
            if gtk_owns_background_effect() {
                // A second effect object on the same wl_surface is a protocol
                // error that ends the whole connection (KWin 6.8: "surface
                // already has an associated blur object"). GDK sets its own
                // object's region from the surface content, so the region
                // travels as render nodes (BlurRegion); legacy KDE blur is not
                // mixed in on top of GTK's object.
                manager.destroy();
                match region {
                    Some(region) => Effect::Gdk(region),
                    None => {
                        eprintln!(
                            "[surface-effect] GTK {}.{} owns this surface's background \
                             effect and the window has no BlurRegion: no blur region",
                            gtk4::major_version(),
                            gtk4::minor_version()
                        );
                        Effect::None
                    }
                }
            } else {
                let effect = manager.get_background_effect(&surface, &qh, ());
                manager.destroy();
                Effect::Ext(effect)
            }
        } else {
            let blur_manager = globals
                .bind::<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager, _, _>(&qh, 1..=1, ())?;
            let contrast_manager = globals
                .bind::<org_kde_kwin_contrast_manager::OrgKdeKwinContrastManager, _, _>(
                    &qh,
                    1..=2,
                    (),
                )
                .ok();
            Effect::Legacy {
                blur: blur_manager.create(&surface, &qh, ()),
                contrast: contrast_manager.map(|manager| manager.create(&surface, &qh, ())),
            }
        };
        let alpha = opacity.and_then(|opacity| {
            let manager = globals
                .bind::<wp_alpha_modifier_v1::WpAlphaModifierV1, _, _>(&qh, 1..=1, ())
                .ok()?;
            let alpha = manager.get_surface(&surface, &qh, ());
            manager.destroy();
            alpha.set_multiplier(alpha_multiplier(opacity));
            Some(alpha)
        });
        connection.flush()?;

        Ok(Self {
            connection,
            _queue: queue,
            compositor,
            surface,
            alpha,
            effect,
        })
    }

    fn apply(&self, spans: &[SpanRect]) {
        // An empty legacy KDE blur region can mean the entire surface. Sizes
        // are clamped by the caller, but never broaden the effect if that changes.
        if spans.is_empty() || matches!(self.effect, Effect::None) {
            return;
        }
        if let Effect::Gdk(region) = &self.effect {
            region.set_spans(spans);
            return;
        }

        let qh = self._queue.handle();
        let region = self.compositor.create_region(&qh, ());
        for rect in spans {
            region.add(rect.x, rect.y, rect.width, rect.height);
        }
        match &self.effect {
            Effect::Ext(effect) => effect.set_blur_region(Some(&region)),
            Effect::Gdk(_) | Effect::None => {}
            Effect::Legacy { blur, contrast } => {
                blur.set_region(Some(&region));
                blur.commit();
                if let Some(contrast) = contrast {
                    contrast.set_region(Some(&region));
                    contrast.set_contrast(1.0);
                    contrast.set_intensity(1.0);
                    contrast.set_saturation(1.0);
                    contrast.commit();
                }
            }
        }
        region.destroy();
        let _ = self.connection.flush();
    }

    fn damage(&self) {
        // Surface coordinates work at every fractional output scale and on
        // every wl_surface version. Damage is clipped to the actual buffer.
        self.surface.damage(0, 0, i32::MAX, i32::MAX);
        let _ = self.connection.flush();
    }
}

impl Drop for WaylandMask {
    fn drop(&mut self) {
        if let Some(alpha) = &self.alpha {
            alpha.destroy();
        }
        match &self.effect {
            Effect::Ext(effect) => effect.destroy(),
            Effect::Gdk(_) | Effect::None => {}
            Effect::Legacy { blur, contrast } => {
                blur.release();
                if let Some(contrast) = contrast {
                    contrast.release();
                }
            }
        }
        let _ = self.connection.flush();
    }
}

struct MaskState;

/// GTK 4.24 (the 4.23 development series onwards) creates its own
/// `ext_background_effect_surface_v1` for every surface it maps whenever the
/// compositor offers the global, for CSS `backdrop-filter`. Earlier GTK never
/// touches the protocol.
fn gtk_owns_background_effect() -> bool {
    (gtk4::major_version(), gtk4::minor_version()) >= (4, 23)
}

/// GTK counts a blur of the copied background as background blur from this
/// radius on (gsk/gskblurutils.c, BACKGROUND_BLUR_THRESHOLD in 4.24).
const BACKGROUND_BLUR_RADIUS: f64 = 20.0;

/// The GTK 4.14/4.22 calls the content-derived region needs, resolved at run
/// time: the bindings predate them, and older GTK must still load the binary.
struct CopyPaste {
    push_copy: unsafe extern "C" fn(*mut gtk4::ffi::GtkSnapshot),
    append_paste: unsafe extern "C" fn(
        *mut gtk4::ffi::GtkSnapshot,
        *const graphene::ffi::graphene_rect_t,
        usize,
    ),
    push_fill: unsafe extern "C" fn(*mut gtk4::ffi::GtkSnapshot, *mut c_void, i32),
    path_builder_new: unsafe extern "C" fn() -> *mut c_void,
    path_builder_add_rect: unsafe extern "C" fn(*mut c_void, *const graphene::ffi::graphene_rect_t),
    path_builder_free_to_path: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    path_unref: unsafe extern "C" fn(*mut c_void),
}

const GSK_FILL_RULE_WINDING: i32 = 0;

fn copy_paste() -> Option<&'static CopyPaste> {
    static FNS: OnceLock<Option<CopyPaste>> = OnceLock::new();
    FNS.get_or_init(|| {
        let symbol = |name: &[u8]| {
            let found = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr().cast()) };
            (!found.is_null()).then_some(found)
        };
        // SAFETY: the symbols are GTK's own, with the C signatures declared on
        // the fields (gtk/gtksnapshot.h, gsk/gskpathbuilder.h, gsk/gskpath.h).
        let fns = unsafe {
            Some(CopyPaste {
                push_copy: std::mem::transmute(symbol(b"gtk_snapshot_push_copy\0")?),
                append_paste: std::mem::transmute(symbol(b"gtk_snapshot_append_paste\0")?),
                push_fill: std::mem::transmute(symbol(b"gtk_snapshot_push_fill\0")?),
                path_builder_new: std::mem::transmute(symbol(b"gsk_path_builder_new\0")?),
                path_builder_add_rect: std::mem::transmute(symbol(b"gsk_path_builder_add_rect\0")?),
                path_builder_free_to_path: std::mem::transmute(
                    symbol(b"gsk_path_builder_free_to_path\0")?,
                ),
                path_unref: std::mem::transmute(symbol(b"gsk_path_unref\0")?),
            })
        };
        if fns.is_none() {
            eprintln!("[surface-effect] GTK lacks copy/paste snapshots: no blur region");
        }
        fns
    })
    .as_ref()
}

/// The blur region as content GDK reads it back from: a copy of the
/// background so far, pasted over the spans' bounds, blurred, and filled with
/// the spans as a path. GDK rasterises a fill path at pixel centres, so
/// integer span rectangles come back as exactly these pixels. Drawn before
/// anything else, the copy is the window's transparent background, and its
/// blur stays fully transparent: the client's pixels do not change.
fn append_blur_region(snapshot: &gtk4::Snapshot, spans: &[SpanRect]) {
    if spans.is_empty() || !gtk_owns_background_effect() {
        return;
    }
    let Some(fns) = copy_paste() else {
        return;
    };
    let rect = |x: i32, y: i32, width: i32, height: i32| {
        graphene::Rect::new(x as f32, y as f32, width as f32, height as f32)
    };
    let left = spans.iter().map(|s| s.x).min().unwrap_or(0);
    let top = spans.iter().map(|s| s.y).min().unwrap_or(0);
    let right = spans.iter().map(|s| s.x + s.width).max().unwrap_or(0);
    let bottom = spans.iter().map(|s| s.y + s.height).max().unwrap_or(0);
    let bounds = rect(left, top, right - left, bottom - top);
    let raw: *mut gtk4::ffi::GtkSnapshot = snapshot.to_glib_none().0;
    unsafe {
        let builder = (fns.path_builder_new)();
        for span in spans {
            let r = rect(span.x, span.y, span.width, span.height);
            (fns.path_builder_add_rect)(builder, r.to_glib_none().0);
        }
        let path = (fns.path_builder_free_to_path)(builder);
        (fns.push_copy)(raw);
        (fns.push_fill)(raw, path, GSK_FILL_RULE_WINDING);
        (fns.path_unref)(path);
        snapshot.push_blur(BACKGROUND_BLUR_RADIUS);
        (fns.append_paste)(raw, bounds.to_glib_none().0, 0);
        snapshot.pop(); // blur
        snapshot.pop(); // fill
        snapshot.pop(); // copy
    }
}

mod blur_region_imp {
    use std::cell::RefCell;

    use gtk4::glib;
    use gtk4::prelude::*;
    use gtk4::subclass::prelude::*;

    use super::SpanRect;

    #[derive(Default)]
    pub struct BlurRegion {
        pub spans: RefCell<Vec<SpanRect>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BlurRegion {
        const NAME: &'static str = "SurfboardBlurRegion";
        type Type = super::BlurRegion;
        type ParentType = gtk4::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk4::BinLayout>();
        }
    }

    impl ObjectImpl for BlurRegion {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for BlurRegion {
        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            // First, so the copy is the window's transparent background.
            super::append_blur_region(snapshot, &self.spans.borrow());
            self.parent_snapshot(snapshot);
        }
    }
}

glib::wrapper! {
    /// A window's only child, wrapping its content, that carries the surface's
    /// compositor blur region when GTK owns the background effect.
    pub struct BlurRegion(ObjectSubclass<blur_region_imp::BlurRegion>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl BlurRegion {
    pub fn new(child: &impl IsA<gtk4::Widget>) -> Self {
        let region: Self = glib::Object::new();
        child.set_parent(&region);
        region
    }

    fn set_spans(&self, spans: &[SpanRect]) {
        let changed = {
            let mut stored = self.imp().spans.borrow_mut();
            let changed = stored.as_slice() != spans;
            if changed {
                *stored = spans.to_vec();
            }
            changed
        };
        if changed && std::env::var_os("SURFBOARD_BLUR_REGION_DEBUG").is_some() {
            // One line per change: the rectangles GDK must send as the region.
            let rects: Vec<String> =
                spans.iter().map(|s| format!("{},{},{},{}", s.x, s.y, s.width, s.height)).collect();
            eprintln!("[blur-region] {}", rects.join(" "));
        }
        if changed {
            self.queue_draw();
        }
    }
}

fn alpha_multiplier(opacity: f64) -> u32 {
    (opacity.clamp(0.0, 1.0) * f64::from(u32::MAX)).round() as u32
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for MaskState {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(MaskState: ignore wl_compositor::WlCompositor);
delegate_noop!(MaskState: ignore wl_region::WlRegion);
delegate_noop!(MaskState: ignore wp_alpha_modifier_v1::WpAlphaModifierV1);
delegate_noop!(MaskState: ignore wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1);
delegate_noop!(MaskState: ignore ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1);
delegate_noop!(MaskState: ignore ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1);
delegate_noop!(MaskState: ignore org_kde_kwin_blur_manager::OrgKdeKwinBlurManager);
delegate_noop!(MaskState: ignore org_kde_kwin_blur::OrgKdeKwinBlur);
delegate_noop!(MaskState: ignore org_kde_kwin_contrast_manager::OrgKdeKwinContrastManager);
delegate_noop!(MaskState: ignore org_kde_kwin_contrast::OrgKdeKwinContrast);
