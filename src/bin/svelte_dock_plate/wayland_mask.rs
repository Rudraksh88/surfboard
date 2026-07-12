use std::error::Error;
use std::ffi::c_void;

use gtk4::cairo::{RectangleInt, Region};
use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;
use gtk4::{gdk, ApplicationWindow};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_compositor, wl_region, wl_registry, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
use wayland_protocols_plasma::blur::client::{org_kde_kwin_blur, org_kde_kwin_blur_manager};
use wayland_protocols_plasma::contrast::client::{
    org_kde_kwin_contrast, org_kde_kwin_contrast_manager,
};

use super::shape::SpanRect;

unsafe extern "C" {
    fn gdk_wayland_display_get_wl_display(display: *mut gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_surface_get_wl_surface(surface: *mut gdk::ffi::GdkSurface) -> *mut c_void;
}

pub struct PlateMask {
    gdk_surface: gdk::Surface,
    wayland: Option<WaylandMask>,
}

impl PlateMask {
    pub fn new(window: &ApplicationWindow) -> Option<Self> {
        let gdk_surface = window.surface()?;
        let wayland = match WaylandMask::new(&gdk_surface) {
            Ok(mask) => Some(mask),
            Err(error) => {
                eprintln!("[plate] squircle blur mask unavailable: {error}");
                None
            }
        };
        Some(Self {
            gdk_surface,
            wayland,
        })
    }

    pub fn apply(&self, spans: &[SpanRect]) {
        let rectangles: Vec<_> = spans
            .iter()
            .map(|r| RectangleInt::new(r.x, r.y, r.width, r.height))
            .collect();
        self.gdk_surface
            .set_input_region(&Region::create_rectangles(&rectangles));
        if let Some(wayland) = &self.wayland {
            wayland.apply(spans);
        }
    }
}

struct WaylandMask {
    connection: Connection,
    _queue: EventQueue<MaskState>,
    compositor: wl_compositor::WlCompositor,
    effect: Effect,
}

enum Effect {
    Ext(ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1),
    Legacy {
        blur: org_kde_kwin_blur::OrgKdeKwinBlur,
        contrast: Option<org_kde_kwin_contrast::OrgKdeKwinContrast>,
    },
}

impl WaylandMask {
    fn new(gdk_surface: &gdk::Surface) -> Result<Self, Box<dyn Error>> {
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
            let effect = manager.get_background_effect(&surface, &qh, ());
            manager.destroy();
            Effect::Ext(effect)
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
        connection.flush()?;

        Ok(Self {
            connection,
            _queue: queue,
            compositor,
            effect,
        })
    }

    fn apply(&self, spans: &[SpanRect]) {
        // An empty legacy KDE blur region can mean the entire surface. Sizes
        // are clamped by the caller, but never broaden the effect if that changes.
        if spans.is_empty() {
            return;
        }

        let qh = self._queue.handle();
        let region = self.compositor.create_region(&qh, ());
        for rect in spans {
            region.add(rect.x, rect.y, rect.width, rect.height);
        }
        match &self.effect {
            Effect::Ext(effect) => effect.set_blur_region(Some(&region)),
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
}

impl Drop for WaylandMask {
    fn drop(&mut self) {
        match &self.effect {
            Effect::Ext(effect) => effect.destroy(),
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
delegate_noop!(MaskState: ignore ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1);
delegate_noop!(MaskState: ignore ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1);
delegate_noop!(MaskState: ignore org_kde_kwin_blur_manager::OrgKdeKwinBlurManager);
delegate_noop!(MaskState: ignore org_kde_kwin_blur::OrgKdeKwinBlur);
delegate_noop!(MaskState: ignore org_kde_kwin_contrast_manager::OrgKdeKwinContrastManager);
delegate_noop!(MaskState: ignore org_kde_kwin_contrast::OrgKdeKwinContrast);
