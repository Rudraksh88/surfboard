use std::error::Error;
use std::ffi::c_void;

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
}

pub struct SurfaceEffect {
    wayland: Option<WaylandMask>,
}

impl SurfaceEffect {
    #[allow(dead_code)]
    pub fn new(window: &ApplicationWindow) -> Option<Self> {
        Some(Self::from_surface(&window.surface()?, None))
    }

    /// Opt in only for surfaces whose compositor blur also follows the
    /// committed alpha multiplier. The plate keeps its existing slide path.
    #[allow(dead_code)]
    pub fn with_opacity(window: &ApplicationWindow, opacity: f64) -> Option<Self> {
        Some(Self::from_surface(&window.surface()?, Some(opacity)))
    }

    fn from_surface(gdk_surface: &gdk::Surface, opacity: Option<f64>) -> Self {
        let wayland = match WaylandMask::new(gdk_surface, opacity) {
            Ok(mask) => Some(mask),
            Err(error) => {
                eprintln!("[surface-effect] compositor effect unavailable: {error}");
                None
            }
        };
        Self { wayland }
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
}

impl WaylandMask {
    fn new(gdk_surface: &gdk::Surface, opacity: Option<f64>) -> Result<Self, Box<dyn Error>> {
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
