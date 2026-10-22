<script>
  import stackCloseIconUrl from './assets/stack-close.svg';
  import { createStackAnchor, createStackControl } from './lib/stack-control.js';
  import { WHOLE_BAND, parseMenuZone, tooltipObstructed, tooltipOverlapsSpan } from './lib/tooltip-zones.js';
  import { folderPreferenceCommand, sameFolderState } from './lib/folder-menu.js';
  import { flushSync, tick, untrack } from 'svelte';
  import { flip } from 'svelte/animate';
  import {
    dockExclusiveZone,
    dockGeometry,
    fitIconSize,
    hiddenLaunchBounceClearance,
    hiddenLaunchBounceOffset,
    launchBounceRise,
  } from './lib/dock-geometry.js';
  import {
    buildTaskGroups,
    launchSatisfiedByRunningSibling,
    tasksOnCurrentDesktop,
  } from './lib/task-groups.js';
  import {
    appMenuItems,
    desktopActionUsesLaunchFeedback,
    dockMenuItems,
  } from './lib/menu-spec.js';
  import appIconUrl from './assets/app-icon.png';
  import {
    createMenuTokenSource,
    isCurrentMenuResult,
    resolveCurrentMenuGroup,
    resolveOriginalWindow,
    resolveOriginalWindows,
  } from './lib/menu-session.js';
  import { createRecentRequestGate, recentsEnabledFor } from './lib/recent-requests.js';
  import { cellZoomFalloff } from './lib/zoom-envelope.js';
  import { createRasterWorkQueue } from './lib/raster-work.js';
  import { createRasterWorkerClient } from './lib/raster-worker-client.js';
  import { counterBadgeLabel } from './lib/counter-badge.js';
  import {
    areaResample,
    RASTER_STEP,
    rebuildCanvasLayers,
    rasterLadder as buildRasterLadder,
    rasterRungFor,
    restingRasterMode,
    keepRefinedRaster,
  } from './lib/icon-raster.js';
  import {
    buildThumbnailWindows,
    isThumbnailEligible,
    resolveThumbnailPick,
    thumbnailAnchors,
    thumbnailSpecKey,
  } from './lib/thumbnail-session.js';

  // Svelte -> Rust bridge (host injects window.webkit.messageHandlers.dock)
  let bridgeMuted = false; // profiler mutes host IPC to isolate webview render cost
  let profiling = false; // a sweep owns cursorX + the envelope; real pointer events stand down
  // Pushes that actually went out, per message type. Counted here rather than at the
  // call sites so muted sweeps don't inflate the tally, and so every channel is
  // covered for free — __magProfile reports the deltas, which is how "which stream
  // churns per frame" gets answered without adding knobs.
  const pushCounts = {};
  const toRust = (msg) => {
    if (bridgeMuted) return;
    pushCounts[msg.type] = (pushCounts[msg.type] ?? 0) + 1;
    return window.webkit?.messageHandlers?.dock?.postMessage(JSON.stringify(msg));
  };
  const recentRequests = createRecentRequestGate(toRust);
  const nextMenuToken = createMenuTokenSource();
  const SETTINGS_APP_ID = 'surfboard-settings-surface';

  // The dock-menu header shows the app icon. The Qt menu helper renders only
  // data: URIs, and the 1024px source is far too heavy to ride along on every
  // menu spec — downscale once to a header-sized raster (18px box × up to 3x
  // display scale) and reuse it for the session.
  let appIconMenuUri = '';
  {
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = 64;
      canvas.getContext('2d').drawImage(img, 0, 0, 64, 64);
      try {
        appIconMenuUri = canvas.toDataURL('image/png');
      } catch {
        // tainted/failed canvas: the header simply shows no icon
      }
    };
    img.src = appIconUrl;
  }

  // live state, fed by the Rust host
  let tasks = $state([]); // one entry per window, including host-assigned matched_pin_id
  let stackOpen = $state(false);
  const stackControl = createStackControl();
  const stackAnchor = createStackAnchor();
  let stackPin = $state(null);
  // Span the open stack occupies above the dock (screen-centre coordinates);
  // tooltips overlapping it stay hidden, all others keep working.
  let stackZone = $state(null);
  // Spans the open context menu covers in the tooltip band, one per menu surface
  // reaching it; the whole band until the helper's first report.
  let menuZone = $state(null);
  let pins = $state([]); // [{ id, kind, app_id, name, icon }] (see docs/pin-model.md)
  // app_id -> { name, icon }. The fat base64 icons live here, shipped once per
  // app_id (setAppMeta), so the per-window task stream stays light and a launch
  // burst never re-marshals icons across the bridge. tiles join tasks -> meta.
  let appMeta = $state({});
  // virtual desktops [{ id, name, position, current }] for the context menu's
  // "Move to Desktop" and the per-desktop window filter; the host pushes it
  // only when the list changes (a desktop switch flips `current`, so it counts).
  let desktops = $state([]);
  // MPRIS players [{ bus_name, identity, desktop_entry, pid, status, can_* }]
  // for the context menu's media section; change-only pushes like desktops.
  let players = $state([]);
  // Places/Devices [{ group, label, icon, uri }] for file-manager menus;
  // change-only pushes (xbel monitor + mount signals) like desktops/players.
  let places = $state([]);
  // Lazy Recent Files settings. The list itself is requested only for the app
  // whose menu is opening; no global recents payload lives in frontend state.
  let recentFilesConfig = $state({ enabled: true, limit: 10, app_overrides: {} });
  let menuSettings = $state({ arrows: false, media_controls: true, places_and_devices: true });
  // Settings → Stacks → New folders: what a folder pin's "Default" count means.
  let stackDefaults = $state({ fan_limit: 8, grid_limit: 50 });
  // One geometry contract for the native Cairo paths and Better Blur's SDFs.
  // updateSurfaceSettings is the runtime API used by the eventual settings UI.
  let surfaceSettings = $state({
    plate: {
      radius: 28,
      blur_radius: 32,
      k: 0.8,
      background_color: '#000000',
      background_opacity: 0.3,
      outline_style: 'dual',
      outer_outline_color: '#121212',
      inner_outline_color: '#FFFFFF',
      glass_deep_depth: 25.6,
      glass_deep_light: 0.06556862745098039,
      glass_rim_depth: 2.4,
      glass_rim_light: 0.38149019607843135,
      glass_outer_width: 1,
      glass_outer_opacity: 0.5,
      glass_outer_plus_darker: true,
      glass_outer_center_strength: 0.45,
      glass_outer_corner_reach: 0.3,
    },
    tooltip: {
      radius: 5,
      glass_radius: 12,
      k: 0.8,
      background_color: '#050505',
      background_opacity: 0.5,
      outline_style: 'dual',
      outer_outline_color: '#121212',
      inner_outline_color: '#FFFFFF',
      glass_deep_depth: 12,
      glass_deep_light: 0.055,
      glass_rim_depth: 1.8,
      glass_rim_light: 0.28,
      glass_outer_width: 1,
      glass_outer_opacity: 0.5,
      glass_outer_plus_darker: true,
      glass_outer_center_strength: 0.45,
      glass_outer_corner_reach: 0.3,
      arrow_height: 8,
      arrow_half: 6.3,
      shoulder: 4,
      tip_radius: 1.6,
      inset: 1,
      feather: 1,
      padding_x: 15,
      padding_y: 6,
    },
    icon_shadow: {
      enabled: true,
      color: '#000000',
      key_offset_y: 7,
      key_blur: 10,
      key_opacity: 0.46,
      ambient_offset_y: 2,
      ambient_blur: 3,
      ambient_opacity: 0.2,
    },
    counter_badge: {
      enabled: true,
      label: 'count',
      size: 22,
      font_size: 12,
      asterisk_size: 12,
      background_color: '#000000',
      text_color: '#ECECEC',
      outline_color: '#585858',
    },
  });
  // Canonical semantic layout inputs. Every allocation/anchor below is derived
  // from this host-normalized snapshot; no native surface keeps its own copy.
  let layoutSettings = $state({
    icon_size: 50,
    max_zoom: 1.8,
    falloff_radius: 120,
    tile_gap: 20,
    side_padding: 16,
    top_padding: 16,
    bottom_padding: 16,
    indicator_size: 6,
    indicator_offset: 6,
    floating_margin: 8,
    reserved_top_clearance: 0,
  });
  let behaviorSettings = $state({
    launch_animation: 'a',
    hover_delay_ms: 0,
    thumbnail_dwell_ms: 350,
    thumbnail_grace_ms: 250,
    tooltip_enabled: true,
    tooltip_offset_px: 0,
    current_desktop_only: false,
    visibility: {
      mode: 'always_visible',
      edge_span_px: 640,
      edge_span_dynamic: false,
      edge_sensitivity_px: 3,
      reveal_delay_ms: 120,
      hide_delay_ms: 650,
      dodge_gap_px: 8,
      animation_ms: 220,
      settings_reveal: true,
    },
  });
  let dockHidden = $state(false);
  let visibilityRevealGeneration = 0;
  let visibilityRevealRaf = 0;
  let pendingStartupPointer = null;

  // --- visibility slide: one clock for both surfaces -----------------------
  // The slide is rAF-driven here (not a CSS transition) so the SAME eased
  // progress that moves the icon layer's transform is streamed to the host
  // and on to the native plate each frame. The plate applies it as-is; its
  // own easing survives only as a dead/starved-frontend fallback. Retargets
  // reverse from the current position, like the CSS transition used to.
  let slideRaf = 0;
  let slideGeneration = 0;
  let slideProgress = 1; // 0 = hidden rest, 1 = shown rest; current eased position
  let slideFrom = 1;
  let slideTarget = 1;
  let slideStart = 0;
  let slideDuration = 0;
  const VISIBILITY_EDGE_GAP = 12;
  let slideTravel = 0; // px of the shared icon/plate path; bounce correction is separate
  let lastStreamedSlide = -1;
  // Slide tracing under SURFBOARD_REVEAL_DEBUG=1: schedule -> first callback gap
  // and the frame count, because a slide that never renders and one that renders
  // a single jump-to-end frame look identical on screen.
  let slideSchedAt = 0;
  let slideStallMs = 0;
  let slideFirstGap = 0;
  let slideFrames = 0;
  const launchVisibilityTracks = new Set();
  let launchVisibilityOffset = 0;

  function setLaunchVisibilityOffset(value) {
    const next = Math.max(0, Number(value) || 0);
    launchVisibilityOffset = next;
    const transform = next > 0.005 ? `translate3d(0, ${next.toFixed(2)}px, 0)` : '';
    for (const node of launchVisibilityTracks) node.style.transform = transform;
  }

  function launchVisibilityTrack(node, active) {
    const update = (enabled) => {
      if (enabled) {
        launchVisibilityTracks.add(node);
        node.style.transform =
          launchVisibilityOffset > 0.005
            ? `translate3d(0, ${launchVisibilityOffset.toFixed(2)}px, 0)`
            : '';
      } else {
        launchVisibilityTracks.delete(node);
        node.style.transform = '';
      }
    };
    update(active);
    return {
      update,
      destroy() {
        launchVisibilityTracks.delete(node);
      },
    };
  }

  // cubic-bezier(0.4, 0, 0.2, 1) — the curve the CSS transition used. Newton
  // iteration on the x polynomial; plenty of precision for slide progress.
  function cubicBezierEase(x1, y1, x2, y2) {
    const cx = 3 * x1;
    const bx = 3 * (x2 - x1) - cx;
    const ax = 1 - cx - bx;
    const cy = 3 * y1;
    const by = 3 * (y2 - y1) - cy;
    const ay = 1 - cy - by;
    const sampleX = (t) => ((ax * t + bx) * t + cx) * t;
    const sampleY = (t) => ((ay * t + by) * t + cy) * t;
    const sampleDx = (t) => (3 * ax * t + 2 * bx) * t + cx;
    return (x) => {
      if (x <= 0) return 0;
      if (x >= 1) return 1;
      let t = x;
      for (let i = 0; i < 5; i++) {
        const err = sampleX(t) - x;
        if (Math.abs(err) < 1e-5) break;
        const dx = sampleDx(t);
        if (Math.abs(dx) < 1e-6) break;
        t -= err / dx;
      }
      return sampleY(Math.min(1, Math.max(0, t)));
    };
  }
  const SLIDE_EASE = cubicBezierEase(0.4, 0, 0.2, 1);

  function slideDurationMs() {
    return Math.max(0, Math.trunc(Number(behaviorSettings.visibility?.animation_ms) || 0));
  }
  function slideEaseAt(elapsed) {
    if (slideDuration <= 0) return slideTarget;
    const t = Math.min(1, Math.max(0, elapsed / slideDuration));
    return slideFrom + (slideTarget - slideFrom) * SLIDE_EASE(t);
  }
  function applySlideTransform() {
    if (!dockEl) return;
    const liveFaceMax = BASE * (1 + BUMP * zoomAmount);
    const bounceClearance = hiddenLaunchBounceClearance(BASE, liveFaceMax);
    setLaunchVisibilityOffset(hiddenLaunchBounceOffset(slideProgress, bounceClearance));
    const travel = (1 - slideProgress) * slideTravel;
    dockEl.style.transform =
      slideProgress >= 1 ? '' : `translate3d(0, ${travel.toFixed(2)}px, 0)`;
  }
  function measureSlideTravel() {
    return dockEl ? dockEl.offsetHeight + VISIBILITY_EDGE_GAP : slideTravel;
  }
  function streamSlideProgress(value) {
    const p = Math.min(1, Math.max(0, value));
    if (p === lastStreamedSlide) return;
    lastStreamedSlide = p;
    // Travel rides along so the plate walks the SAME main-path displacement.
    // The icon-only bounce clearance is deliberately absent: its separate
    // wrapper follows this same progress without changing the dock/plate path.
    toRust({ type: 'slideprogress', generation: slideGeneration, p, travel: slideTravel });
  }
  function startSlideRamp(target, generation) {
    slideGeneration = generation;
    slideFrom = slideProgress;
    slideTarget = target;
    // t0 is claimed by the FIRST frame, not by this call. A main-thread stall
    // between scheduling and that frame (WebKit waking, a GC/JIT trim, the tile
    // render above) otherwise counts as elapsed slide time — a stall longer than
    // the duration made the whole slide resolve in one frame, i.e. the dock
    // appeared instantly instead of sliding. Starting late and playing in full is
    // the failure everyone prefers.
    slideStart = -1;
    slideSchedAt = performance.now();
    slideFirstGap = -1;
    slideFrames = 0;
    // Constant speed on retargets: a reversal from 40% travel gets 40% of the
    // configured duration (CSS restarted the full duration and read as slow).
    slideDuration = slideDurationMs() * Math.abs(slideTarget - slideFrom);
    slideTravel = measureSlideTravel();
    lastStreamedSlide = -1;
    // Always a fresh schedule. The slot may hold the previous reveal's
    // deferred finish callback, which self-cancels on generation mismatch
    // instead of continuing — reusing it would drop this ramp entirely (a
    // hide landing in that one-frame window left the icons standing while
    // the plate's stale-stream fallback slid down alone).
    if (slideRaf) cancelAnimationFrame(slideRaf);
    slideRaf = requestAnimationFrame(slideFrame);
  }
  function slideFrame(ts) {
    slideRaf = 0;
    const now = typeof ts === 'number' && ts > 0 ? ts : performance.now();
    if (slideStart < 0) {
      slideStart = now;
      slideFirstGap = now - slideSchedAt;
    }
    const elapsed = now - slideStart;
    slideFrames += 1;
    const done = slideDuration <= 0 || elapsed >= slideDuration;
    slideProgress = done ? slideTarget : slideEaseAt(elapsed);
    applySlideTransform();
    if (!done) {
      // The plate is a separate pipeline (bridge -> pipe -> its main loop).
      // Hand it the curve evaluated slightly ahead so both surfaces PRESENT
      // the same value — the magnification stream's PLATE_LEAD_MS, applied to
      // the slide.
      streamSlideProgress(slideEaseAt(elapsed + PLATE_LEAD_MS));
      slideRaf = requestAnimationFrame(slideFrame);
      return;
    }
    const generation = slideGeneration;
    if (revealDebug) {
      console.log(
        `[slide] to=${slideTarget} dur=${slideDuration.toFixed(0)} firstGap=${slideFirstGap.toFixed(1)} ` +
          `frames=${slideFrames} elapsed=${elapsed.toFixed(0)} travel=${slideTravel}`,
      );
    }
    if (slideTarget === 1) {
      // Land the icons first: hold the plate's final value and the finish ack
      // one frame past the final icon frame, so a zero/short-duration reveal
      // cannot present the plate while the icons are still a frame behind
      // (the after-idle "glass with no icons" flash). One frame of icons on
      // glassless backdrop is the quieter failure order. With a real
      // duration the leading streamed values reached 1.0 before this anyway.
      slideRaf = requestAnimationFrame(() => {
        slideRaf = 0;
        if (slideGeneration !== generation || slideTarget !== 1) return;
        streamSlideProgress(1);
        visibilityRevealGeneration = 0;
        toRust({ type: 'revealfinished', generation });
      });
    } else {
      streamSlideProgress(0);
      // applySlideTransform already landed active bounce wrappers at their
      // deeper hidden rest. The root class swap one frame later preserves the
      // original dock transform, so the handoff cannot add an endpoint jump.
      // Let the fully-offscreen frame PRESENT first. The teardown that used to
      // sit in this callback (flushSync's whole-app flush, the hidden-class
      // restyle, the bridge send) delayed the ramp's own last frame, so the
      // final sliver of dock visibly hung at the screen edge for a frame or
      // two. The reveal side already holds its finish one frame past the last
      // icon frame for the same reason — this is the hide-side mirror.
      slideRaf = requestAnimationFrame(() => {
        slideRaf = 0;
        if (slideGeneration !== generation || slideTarget !== 0) return;
        flushSync(() => (dockHidden = true));
        if (dockEl) dockEl.style.transform = '';
        toRust({ type: 'hidefinished', generation });
        // A hide can land mid-ease (slide shorter than the zoom-out): finish
        // normalizing off screen. Deferred — timers still fire unmapped, and
        // rAF may not — so the next reveal always starts from rest.
        if (scales.length > 0 || zoomAmount !== 0) {
          window.setTimeout(() => {
            if (dockHidden && (scales.length > 0 || zoomAmount !== 0)) resetZoomState();
          }, 80);
        }
      });
    }
  }
  function cancelSlideRamp() {
    if (slideRaf) {
      cancelAnimationFrame(slideRaf);
      slideRaf = 0;
    }
  }
  function landSlide(shown) {
    cancelSlideRamp();
    slideProgress = shown ? 1 : 0;
    slideTarget = slideProgress;
    setLaunchVisibilityOffset(shown ? 0 : HIDDEN_BOUNCE_CLEARANCE);
    if (dockEl) dockEl.style.transform = '';
  }
  let windowPreviewSettings = $state({
    thumbnail_width: 280,
    thumbnail_height: 160,
    tile_gap: 16,
    panel_padding: 12,
  });
  // A launch streams many window events (created -> activated -> titled ...),
  // and each host push is its own synchronous JS flush. Coalesce them into one
  // apply per frame so the reconcile/animation work never runs mid-frame against
  // the CSS animations — the anims stay independent of whatever the window does.
  let pendingTasks = null;
  let pendingPins = null;
  let applyRaf = 0;
  function flushIncoming() {
    applyRaf = 0;
    if (pendingTasks !== null) {
      tasks = pendingTasks;
      pendingTasks = null;
    }
    if (pendingPins !== null) {
      pins = pendingPins;
      pendingPins = null;
    }
  }
  function scheduleFlush() {
    if (!applyRaf) applyRaf = requestAnimationFrame(flushIncoming);
  }
  window.__dock = {
    stackState: (state) => {
      stackOpen = Boolean(state.open);
      stackPin = stackControl.update(state);
      stackAnchor.follow(stackPin);
      syncStackAnchor();
      stackZone = stackOpen && Array.isArray(state.zone) ? state.zone : null;
      // Only an opening displaces the popup: a click on a grouped app closes the
      // stack and opens its popup, and the closing report must not undo that.
      if (stackPin) dismissThumbs();
      if (state.error) showPresentationNotice(state.error);
    },
    setTasks: (t) => {
      pendingTasks = t;
      scheduleFlush();
    },
    // additive icon/name map (app_id -> { name, icon }). Applied immediately (not
    // rAF-deferred) and always shipped before the setTasks that references a new
    // app_id, so a tile's meta is present the frame its light task lands.
    setAppMeta: (m) => {
      appMeta = { ...appMeta, ...m };
    },
    setPins: (p) => {
      pendingPins = p;
      scheduleFlush();
    },
    // how a drop resolved: stable ids of newly-created pins, plus app ids that
    // were already pinned, or why the drop was refused.
    dropResult: (addedPinIds, already, notice) => {
      if (Array.isArray(already)) for (const id of already) flashPinned(id);
      if (notice) showPresentationNotice(notice);
      pendingDropPinIds = Array.isArray(addedPinIds) ? addedPinIds : [];
      if (pendingDropPinIds.length === 0) {
        closeDropGap(); // nothing new — release the held gap immediately
      } else if (droppedPinsPresent(displayTiles)) {
        finishDropLanding(displayTiles);
      }
    },
    // a stack's Add to Dock: the app was already pinned, or could not be.
    pinResult: (already, notice) => {
      if (Array.isArray(already)) for (const id of already) flashPinned(id);
      if (notice) showPresentationNotice(notice);
    },
    presentationResult: (result) => finishPresentationSave(result),
    // the native context menu closed: `id` = chosen action ('' if dismissed)
    menuResult: (id, token) => runMenuAction(id, token),
    // the open native menu's surfaces in the tooltip band (lib/tooltip-zones.js)
    menuZone: (zone, token) => {
      const spans = parseMenuZone(zone);
      if (spans && isCurrentMenuResult(menu, token)) menuZone = spans;
    },
    // host restores the persisted dock float mode at startup (ZPR-9)
    setMode: (m) => applyDockMode(m),
    // virtual-desktop list (rare pushes; applied immediately like setAppMeta)
    setDesktops: (d) => {
      desktops = Array.isArray(d) ? d : [];
    },
    // MPRIS player list (rare pushes; applied immediately like setDesktops)
    setPlayers: (p) => {
      players = Array.isArray(p) ? p : [];
    },
    // Places/Devices list (rare pushes; applied immediately like setDesktops)
    setPlaces: (p) => {
      places = Array.isArray(p) ? p : [];
    },
    // the output's FRACTIONAL scale (1.5), from the host. The page cannot see it:
    // WebKitGTK reports only the integer ceiling as devicePixelRatio. Rare push,
    // applied immediately; icon rasters re-grid off it (see rasterScale).
    setOutputScale: (s) => {
      const v = Number(s);
      outputScale = Number.isFinite(v) && v > 0 ? v : null;
    },
    // the icon window is above the plate (the host's startup re-raise is done)
    setIconsStacked: () => markIconsStacked(),
    setRecentFilesConfig: (config) => {
      const limit = Math.max(1, Math.min(10, Number(config?.limit) || 10));
      recentFilesConfig = {
        enabled: config?.enabled !== false,
        limit,
        app_overrides: config?.app_overrides && typeof config.app_overrides === 'object'
          ? config.app_overrides
          : {},
      };
    },
    setMenuSettings: (settings) => {
      if (!settings || typeof settings !== 'object') return;
      menuSettings = {
        arrows: settings.arrows === true,
        media_controls: settings.media_controls !== false,
        places_and_devices: settings.places_and_devices !== false,
      };
    },
    getMenuSettings: () => JSON.parse(JSON.stringify(menuSettings)),
    setStackDefaults: (defaults) => {
      if (!defaults || typeof defaults !== 'object') return;
      const count = (value, fallback) => (Number.isInteger(value) && value >= 1 && value <= 50 ? value : fallback);
      stackDefaults = { fan_limit: count(defaults.fan_limit, 8), grid_limit: count(defaults.grid_limit, 50) };
    },
    updateMenuSettings: (patch = {}) => {
      const next = { ...menuSettings, ...patch };
      toRust({ type: 'setmenusettings', settings: next });
      return next;
    },
    recentFilesResult: (requestId, appId, items) => {
      recentRequests.resolve(requestId, appId, items);
    },
    // NDJSON events from the thumbnail popup helper (hover/pick/unavailable/exit)
    thumbEvent: (e) => onThumbEvent(e),
    setThumbsConfig: (c) => {
      thumbSingleWindow = Boolean(c?.single_window);
      windowPreviewSettings = {
        thumbnail_width: Number(c?.thumbnail_width) || 280,
        thumbnail_height: Number(c?.thumbnail_height) || 160,
        tile_gap: Number.isFinite(Number(c?.tile_gap)) ? Number(c.tile_gap) : 16,
        panel_padding: Number(c?.panel_padding) || 12,
      };
    },
    setSurfaceSettings: (settings) => {
      if (!settings || typeof settings !== 'object') return;
      surfaceSettings = settings;
    },
    getSurfaceSettings: () => JSON.parse(JSON.stringify(surfaceSettings)),
    updateSurfaceSettings: (patch = {}) => {
      const next = {
        plate: { ...surfaceSettings.plate, ...(patch.plate || {}) },
        tooltip: { ...surfaceSettings.tooltip, ...(patch.tooltip || {}) },
        icon_shadow: { ...surfaceSettings.icon_shadow, ...(patch.icon_shadow || {}) },
        counter_badge: { ...surfaceSettings.counter_badge, ...(patch.counter_badge || {}) },
      };
      toRust({ type: 'setsurfacesettings', settings: next });
      return next;
    },
    setLayoutSettings: (settings) => {
      if (!settings || typeof settings !== 'object') return;
      layoutSettings = settings;
    },
    getLayoutSettings: () => JSON.parse(JSON.stringify(layoutSettings)),
    updateLayoutSettings: (patch = {}) => {
      const next = { ...layoutSettings, ...patch };
      toRust({ type: 'setlayoutsettings', settings: next });
      return next;
    },
    setBehaviorSettings: (settings) => {
      if (!settings || typeof settings !== 'object') return;
      behaviorSettings = settings;
    },
    setVisibilityState: (hidden, generation = 0) => {
      const revealGeneration = Math.max(0, Math.trunc(Number(generation) || 0));
      hlog(
        `host visibility hidden=${Boolean(hidden)} generation=${revealGeneration} — ${hoverState()}`,
      );
      if (visibilityRevealRaf) {
        cancelAnimationFrame(visibilityRevealRaf);
        visibilityRevealRaf = 0;
      }
      if (Boolean(hidden)) {
        visibilityRevealGeneration = 0;
        pendingStartupPointer = null;
        hiddenSince = performance.now();
        dismissThumbs();
        if (!revealGeneration || dockHidden || !startupDone) {
          // Cold start, resync, or nothing on screen to animate: land the end
          // state. Acking the generation (when present) releases the host's
          // fallback timer instead of making it wait the timer out.
          resetZoomState();
          landSlide(false);
          flushSync(() => (dockHidden = true));
          if (revealGeneration) toRust({ type: 'hidefinished', generation: revealGeneration });
          return;
        }
        // Streamed hide: dockHidden (and its pointer-events cut) lands when
        // the ramp does; host-side input is already dead. A reveal arriving
        // mid-ramp retargets from the current position. The zoom is NOT
        // hard-reset here (that snapped the icons and plate to rest in one
        // frame while tile positions still eased — the dodge glitch): it gets
        // ordinary leave semantics, so a magnified row eases to rest WITH the
        // slide, exactly like a hover-out in always-visible mode. The zoom
        // loop keeps its own rAF; both animations just composite.
        cancelIconRefine();
        resetZoom();
        startSlideRamp(0, revealGeneration);
        return;
      }
      if (!revealGeneration) {
        // Visible-state resync (normally Ready after a frontend reload), not a
        // new reveal. Do not disturb an in-flight generation.
        if (dockHidden && !visibilityRevealGeneration) {
          landSlide(true);
          flushSync(() => (dockHidden = false));
        }
        return;
      }
      visibilityRevealGeneration = revealGeneration;
      if (slideRaf || (!dockHidden && slideProgress < 1)) {
        // Mid-hide reversal: frames are flowing and the dock is on screen at
        // slideProgress, so there is no WebKit wake to hold a frame boundary
        // for. Keep ramping until the host starts the reveal.
        toRust({ type: 'revealready', generation: revealGeneration });
        return;
      }
      // This is a PREPARE phase. Keep the off-screen state in place while
      // WebKit wakes and crosses a frame boundary; startVisibilityReveal is a
      // separate host call so a delayed rAF cannot consume the slide early.
      landSlide(false);
      flushSync(() => (dockHidden = true));
      visibilityRevealRaf = requestAnimationFrame(() => {
        visibilityRevealRaf = requestAnimationFrame(() => {
          visibilityRevealRaf = 0;
          if (!dockHidden || visibilityRevealGeneration !== revealGeneration) return;
          toRust({ type: 'revealready', generation: revealGeneration });
        });
      });
    },
    startVisibilityReveal: (generation, pointerX = null, pointerY = null) => {
      const revealGeneration = Math.max(0, Math.trunc(Number(generation) || 0));
      if (!revealGeneration || visibilityRevealGeneration !== revealGeneration) {
        return false;
      }
      if (dockHidden) {
        // Replace the deep hidden-class transform with the identical inline
        // start pose in one synchronous flush. The reveal ramp then reverses
        // the per-bounce correction with the same progress as the main path.
        slideProgress = 0;
        slideTravel = measureSlideTravel();
        flushSync(() => {
          dockHidden = false;
          applySlideTransform();
        });
      }
      repaintIconCanvases();
      if (revealDebug) startRevealRecord(hiddenSince ? performance.now() - hiddenSince : 0);
      startSlideRamp(1, revealGeneration);
      if (slideStallMs) {
        const until = performance.now() + slideStallMs;
        while (performance.now() < until);
      }
      // An edge reveal already has a compositor-confirmed pointer position.
      // Arm its ordinary hover ramp with the slide instead of waiting for the
      // post-slide input handoff and a synthetic/real crossing. Physical input
      // remains host-gated until RevealFinished, so this changes presentation
      // timing without reopening the surface handoff race.
      if (
        pointerX !== null &&
        pointerY !== null &&
        Number.isFinite(Number(pointerX)) &&
        Number.isFinite(Number(pointerY))
      ) {
        acceptHostPointerSeed(Number(pointerX), Number(pointerY));
      }
      return true;
    },
    // SURFBOARD_REVEAL_DEBUG=1 host-side: frame timeline across every reveal.
    // TEST SCAFFOLD (SURFBOARD_SLIDE_STALL_MS): block the main thread between
    // scheduling a slide ramp and its first frame — the shape of a WebKit stall.
    setSlideStall: (ms) => {
      slideStallMs = Math.max(0, Math.trunc(Number(ms) || 0));
    },
    setRevealDebug: (on) => {
      revealDebug = Boolean(on);
    },
    // Host-forwarded pointer coords from the GTK enter event: an edge reveal
    // can finish under a stationary pointer, where the compositor replays
    // enter but the page sees no mousemove — magnification would wait for a
    // wiggle. Runs the same path as a real move (hover intent included).
    seedPointer: (x, y) => {
      acceptHostPointerSeed(Number(x) || 0, Number(y) || 0);
    },
    // The pointer left the dock: the host's GDK crossing, or — while a grab holds
    // pointer focus here and the crossing is late — its silhouette test on raw motion.
    // WebKit can sit on the equivalent DOM mouseleave for SECONDS: traced under
    // crossing churn (ZPR-29), eight GDK crossings in 850ms reached the page as one
    // leave 2.6s later, when the next enter finally flushed it — the row stayed
    // magnified the whole time. GDK sees every crossing immediately, so this is the
    // trigger that matters and the DOM one is a fallback.
    pointerLeft: () => {
      pendingStartupPointer = null;
      hostPointerInside = false;
      hostCrossingsSeen = true;
      hlog(`host leave — ${hoverState()}`);
      resetZoom();
    },
    // SURFBOARD_HOVER_DEBUG=1 host-side: trace the hover/ease-out path (ZPR-29)
    setHoverDebug: (on) => {
      if (hoverDebug || !on) return;
      hoverDebug = true;
      startHoverDebug();
      hlog(`tracing armed — ${hoverState()}`);
    },
    getBehaviorSettings: () => JSON.parse(JSON.stringify(behaviorSettings)),
    updateBehaviorSettings: (patch = {}) => {
      const next = { ...behaviorSettings, ...patch };
      toRust({ type: 'setbehaviorsettings', settings: next });
      return next;
    },
  };

  $effect(() => toRust({ type: 'ready' }));

  // Merge pinned apps with running windows into the displayed tile list.
  // With the per-desktop filter on, groups only see windows from the current
  // virtual desktop: pinned tiles keep their slot (they come from pins, so the
  // one-group-per-app_id keying never changes), unpinned groups whose windows
  // are all elsewhere leave the dock, and indicator/count/cycling/previews/menus
  // all read the already-filtered group.
  let currentDesktopId = $derived(desktops.find((d) => d.current)?.id ?? null);
  let visibleTasks = $derived(
    behaviorSettings.current_desktop_only ? tasksOnCurrentDesktop(tasks, currentDesktopId) : tasks,
  );
  let tiles = $derived(buildTaskGroups(visibleTasks, pins, appMeta));

  // Render/animation identity. Window-scoped shell configuration tiles carry
  // their UUID-derived render key. Ordinary app tiles key by app_id (stable across
  // pin/unpin, so pinning a running app doesn't re-key and flip). Explicit-match
  // pinned apps key by id because they may intentionally coexist with an unmatched
  // running group that has the same app_id. Non-app pins also key by stable id.
  // Pin STORAGE + reorder always use `id` (see persistOrder).
  const keyOf = (g) =>
    g.render_key ?? ((g.kind && g.kind !== 'app') || (g.pinned && g.match_spec)
      ? g.id
      : g.app_id || g.id || g.windows[0]?.uuid);
  const initial = (g) => ((g.name || '?').trim()[0] || '?').toUpperCase();
  const isRunning = (g) => g.windows.length > 0;
  const isActive = (g) => g.windows.some((w) => w.active);
  const allMinimized = (g) => isRunning(g) && g.windows.every((w) => w.minimized);
  const isLaunching = (g) => Boolean(launchingKeys[keyOf(g)]);
  const isEntering = (g) => Boolean(g.entering);
  const isExiting = (g) => Boolean(g.exiting);
  const isSeparator = (g) => g?.kind === 'separator'; // ZPR-26

  // --- parabolic magnification (macOS-style, GPU only) ---
  // These are semantic inputs; every surface dimension and anchor is derived.
  let GEOMETRY_OPTIONS = $derived({
    iconSize: layoutSettings.icon_size,
    maxZoom: layoutSettings.max_zoom,
    falloffRadius: layoutSettings.falloff_radius,
    tileGap: layoutSettings.tile_gap,
    padX: layoutSettings.side_padding,
    padTop: layoutSettings.top_padding,
    padBottom: layoutSettings.bottom_padding,
    indicatorSize: layoutSettings.indicator_size,
    indicatorBottomOffset: layoutSettings.indicator_offset,
    marginBottom: layoutSettings.floating_margin,
    reservedTopClearance: layoutSettings.reserved_top_clearance,
  });
  // Auto-fit: a crowded row shrinks its icon size below the configured one so the
  // whole dock — including the magnified envelope, at any cursor position — stays
  // on-screen (see fitIconSize in lib/dock-geometry.js). Counts come from
  // displayTiles (declared later; deriveds evaluate lazily after setup), which
  // never carries the transient external-drop placeholder, so a drag-over cannot
  // oscillate the size; pins/windows coming and going are the only inputs.
  let viewportW = $state(window.innerWidth);
  let fitTileCounts = $derived.by(() => {
    let icons = 0;
    let separators = 0;
    for (const g of displayTiles) isSeparator(g) ? separators++ : icons++;
    return { icons, separators };
  });
  let FIT_ICON_SIZE = $derived.by(() => {
    if (layoutSettings.auto_fit_icons === false) return layoutSettings.icon_size;
    return fitIconSize(GEOMETRY_OPTIONS, {
      iconCount: fitTileCounts.icons,
      separatorCount: fitTileCounts.separators,
      availableWidth: viewportW,
    });
  });
  let GEOMETRY = $derived(dockGeometry({ ...GEOMETRY_OPTIONS, iconSize: FIT_ICON_SIZE }));
  let BASE = $derived(GEOMETRY.base);
  let SEP_W = $derived(GEOMETRY.separatorWidth);
  let GAP = $derived(GEOMETRY.tileGap);
  let PADX = $derived(GEOMETRY.padX);
  let PAD_BOTTOM = $derived(GEOMETRY.padBottom);
  let MARGIN_BOTTOM = $derived(GEOMETRY.marginBottom); // FLOATING-mode dock float above the screen edge.
  let RESERVED_TOP_CLEARANCE = $derived(GEOMETRY.reservedTopClearance);
  let BUMP = $derived(GEOMETRY.zoomBump); // max extra scale directly under the cursor
  let RADIUS = $derived(GEOMETRY.falloffRadius); // px falloff radius
  let PLATE_H = $derived(GEOMETRY.plateHeight); // plate height stays at rest
  let ENVELOPE_H = $derived(PLATE_H + Math.ceil(BUMP * BASE)); // interactive height incl. zoom rise

  // ZPR-26: the row is no longer uniform-pitch. Each tile has its own RESTING base
  // width (icons = BASE, separators = SEP_W), so all geometry — magnify, reorder,
  // drop, plate width, min-geom, menu offset — flows through restRow() instead of a
  // `BASE + GAP` pitch. With icons only, restRow reproduces the old uniform layout
  // exactly (proven: BASE/2 - total/2 + i*(BASE+GAP) == (i-(n-1)/2)*(BASE+GAP)).
  const tileBaseW = (g) => (isSeparator(g) ? SEP_W : BASE);
  // { bw: per-tile base width, centers: cumulative resting centre in ROW coords
  //   (0 = row centre), total: row width excluding side padding }.
  const restRow = (tiles) => {
    const bw = tiles.map(tileBaseW);
    const total = bw.reduce((a, b) => a + b, 0) + Math.max(0, bw.length - 1) * GAP;
    const centers = [];
    let x = -total / 2;
    for (let i = 0; i < bw.length; i++) {
      centers.push(x + bw[i] / 2);
      x += bw[i] + GAP;
    }
    return { bw, centers, total };
  };
  // ZPR-9: dock float mode. Floating = the MARGIN_BOTTOM gap (the icon window sits at
  // the screen edge and the row re-floats via bottom padding — that gap is also the
  // ZPR-10 hit strip). Docked (Catalina) = an exact-size plate flush to the edge with
  // square lower corners. `bottomFill` is the one reactive value every gap-keyed
  // geometry reads: icon float, input region, zone, tooltip/menu bottom, drag rest-Y,
  // edge strip.
  let dockMode = $state('floating'); // 'floating' | 'docked'
  const bottomFill = $derived(dockMode === 'docked' ? 0 : MARGIN_BOTTOM);
  const INPUT_REST_H = $derived(PLATE_H + bottomFill); // rest input reaches the screen edge
  // Gap between the top of the tallest magnified icon and the top of the hover input
  // region. The region is the magnification keep-zone (main.rs pointer_motion tests
  // motion against it), so anything above the icons that it still covers is an
  // invisible strip that holds the zoom on with the pointer visibly off the row.
  const HOVER_TOP_GAP = 3;
  // Keyed to where the icons actually ARE at full zoom, not to the plate envelope:
  // ENVELOPE_H is PLATE_H + the zoom rise, which overshoots the tallest icon by
  // padTop (13px at the shipped defaults). Floored at the rest height so a config
  // with no zoom and deep top padding can't make the hover region SHORTER than the
  // resting one, which would drop the pointer the moment the zoom started.
  const INPUT_HOVER_H = $derived(
    Math.max(
      INPUT_REST_H,
      bottomFill + PAD_BOTTOM + Math.ceil(BASE * (1 + BUMP)) + HOVER_TOP_GAP,
    ),
  );
  // Fixed pixel size the icon image + its drop-shadow are rasterized at (the max-zoom
  // size). Magnification then GPU-scales the icon DOWN from this (factor always <= 1, so
  // it stays crisp) instead of resizing width/height each frame — which re-rasterizes the
  // SVG and, expensively, re-blurs the drop-shadow every frame. See `.ico` in the styles.
  let FACE_MAX = $derived(BASE * (1 + BUMP));
  // The hidden rest stays far enough below the screen for a bounce that is
  // already at maximum magnification. This keeps the live composited animation
  // painted throughout dodge/auto-hide; no opacity/visibility state is involved.
  let HIDDEN_BOUNCE_CLEARANCE = $derived(hiddenLaunchBounceClearance(BASE, FACE_MAX));
  // Hidden config changes can enlarge an icon or its zoom ceiling without a
  // visibility ramp. Refresh only the active bounce tracks; everything is
  // already below the edge, so this worst-case re-park is not presented.
  $effect(() => {
    const clearance = HIDDEN_BOUNCE_CLEARANCE;
    if (dockHidden && slideProgress === 0) setLaunchVisibilityOffset(clearance);
  });
  // Height of the invisible anchor surface KWin animates minimize/restore toward.
  // It's anchored to the true screen bottom, so an icon's y within it is
  // ANCHOR_H - bottomFill - PAD_BOTTOM - BASE. MUST match ANCHOR_H in wl.rs.
  // Tall enough for every normalized combination: max icon 96 + bottom
  // padding 64 + floating margin 48 = 208. The absolute screen target remains
  // unchanged because y is derived from this bottom-anchored surface height.
  const ANCHOR_H = 256;
  // The input-region width used to be quantized to 4px against per-frame churn.
  // Measured with __magProfile (2026-07-26): 87 region pushes over a 237-frame sweep
  // at a 4px quantum vs 89 at 1px — 0.37 per frame either way, frame times identical.
  // There was no churn to suppress: with the cell-averaged kernel (e95bcdd) the total
  // zoom mass is CONSTANT while the falloff window sits fully inside the row, so the
  // envelope only moves near the ends, where it moves faster than any quantum. The
  // region is sent exactly now, which matters because that edge bounds clicks on the
  // plate and is the keep-zone edge the host tests motion against.
  // The context menu is now a separate native (Qt) surface, so the icon window
  // no longer needs extra upward headroom to host a DOM menu.
  const MENU_HEADROOM = 0;
  let HOVER_INTENT_MS = $derived(behaviorSettings.hover_delay_ms); // ignore fast pass-through events
  // Magnification ease-in / ease-out (ms), the whole row and plate together — and now
  // the ONLY thing shaping that motion, so these numbers mean what they say. They were
  // 50/70 while the icons' CSS transition added a ~62ms lag underneath and the felt
  // response was roughly the sum; with that filter gone (see .dock.magnifying) a ramp
  // this short reads as an instant pop. Re-dial by eye with
  // window.__zoomRamp({ in, out, scrub }).
  let ZOOM_IN_MS = 200;
  let ZOOM_OUT_MS = 200;
  // Time constant of the per-icon shape chase (see renderShape). This is the smoothing
  // the 110ms CSS transition provided, at its effective constant, now applied where it
  // cannot distort the ramp or desync the plate. 0 = the row is a pure function of
  // pointer position.
  let CURSOR_SMOOTH_MS = 62;
  // How far ahead the plate is handed the ramp, to cover the cross-process transport
  // (see applyHoverForTiles). ~2 frames at 120Hz. 0 disables the lead.
  let PLATE_LEAD_MS = 16;
  // Thumbnail hover popup (docs/thumbnail-popup.md): its own dwell — the name
  // tooltip is instant (HOVER_INTENT_MS 0), the popup is deliberate.
  let THUMB_DWELL_MS = $derived(behaviorSettings.thumbnail_dwell_ms);
  let THUMB_GRACE_MS = $derived(behaviorSettings.thumbnail_grace_ms); // corridor grace between icon and popup surfaces
  // How long after a hover-opened popup a click still counts as "I wanted this open"
  // rather than "close it" (see primary). Tracks the dwell, because the two describe the
  // same gesture: a longer dwell means the user waited longer before the popup appeared,
  // so a click after it is likelier to be part of that same wait. Floored, because the
  // dwell can be set to 0 — which is the case that needs the grace MOST (the popup is up
  // the instant you touch the icon, so every click is already in flight when it appears)
  // and would otherwise get none. The floor is a reaction time, not a preference.
  const THUMB_CLICK_GRACE_FLOOR_MS = 250;
  let THUMB_CLICK_GRACE_MS = $derived(Math.max(THUMB_CLICK_GRACE_FLOOR_MS, THUMB_DWELL_MS));
  const WHEEL_STEP = 40; // wheel delta accumulated before cycling one window
  const WHEEL_COOLDOWN_MS = 150; // min time between cycles (rate-limits trackpads)
  let TOOLTIP_PAD_X = $derived(surfaceSettings.tooltip.padding_x);
  let TOOLTIP_PAD_Y = $derived(surfaceSettings.tooltip.padding_y);
  let TOOLTIP_H = $derived(20 + TOOLTIP_PAD_Y * 2);
  let TOOLTIP_GAP = $derived(GEOMETRY.tooltipGap);
  const TOOLTIP_MAX_W = 340;
  const TOOLTIP_WIDTH_FUDGE = 4;
  const TOOLTIP_CX_NUDGE = 0; // px: tooltip horizontal centering correction (ZPR-27, calibrated by eye)
  let TOOLTIP_BOTTOM = $derived(PAD_BOTTOM + BASE * (1 + BUMP) + TOOLTIP_GAP);
  // Canonical logical arrow-tip anchor shared by the GTK tooltip and Qt
  // thumbnail popup. The host converts this to a true screen-edge margin for
  // helpers that ignore the plate's exclusive zone (the thumbnailer).
  let TOOLTIP_ANCHOR_BOTTOM = $derived(Math.round(TOOLTIP_BOTTOM + bottomFill));
  const LAUNCH_TIMEOUT_MS = 15000;
  const ENTER_MS = 460;
  const EXIT_MS = 300;
  const STARTUP_ICON_MS = 760;
  const STARTUP_STAGGER_MS = 22;
  const STARTUP_STAGGER_CAP = 100;
  const STARTUP_PLATE_LEAD_MS = 55;
  const STARTUP_DECODE_TIMEOUT_MS = 90;
  const STARTUP_SETTLE_MS = 90;

  let displayTiles = $state([]);
  // resting row layout (widths + cumulative centres), cached per tile-set change so
  // the per-frame magnify path (recompute/view) doesn't rebuild it every frame.
  let rowLayout = $derived(restRow(displayTiles));
  let scales = $state([]);
  // The row is centred by a JS-driven translateX with a CSS transition (--row-cx),
  // so tiles SLIDE — not teleport — when the row grows/shrinks. #app is left-aligned
  // (does NOT centre) so this transform is the SOLE horizontal placement; that
  // avoids double-centring and, unlike animate:flip (which only fires on an index
  // change and so can't slide an appended tile's neighbours), a transitioned
  // transform slides on any width change. `slideReady` holds the transition off
  // until the first fill + window resize settle so startup snaps into place.
  let rowCx = $state(0);
  let slideReady = $state(false);
  let stabilizeTimer = 0;
  let startupReveal = $state(false);
  let startupDone = $state(false);
  // Tell the host once the startup LAYOUT is settled (row at resting width,
  // choreography not yet started): a hidden-mode cold start must not reveal
  // on mid-layout plate sizes (collapsed-width flash), but should reveal
  // before the icon dance so the dance plays on screen. One rAF so this
  // flush's layout/plate pushes reach the host first.
  let startupLayoutSignaled = false;
  function signalStartupLayout() {
    if (startupLayoutSignaled) return;
    startupLayoutSignaled = true;
    requestAnimationFrame(() => toRust({ type: 'startupdone' }));
  }
  let startupCompletionSignaled = false;
  function signalStartupComplete() {
    if (startupCompletionSignaled) return;
    startupCompletionSignaled = true;
    toRust({ type: 'startuprevealdone' });
  }
  function replayStartupPointer() {
    const point = pendingStartupPointer;
    pendingStartupPointer = null;
    if (!point || !hostPointerInside) return;
    requestAnimationFrame(() => {
      if (startupDone && hostPointerInside) magnify(point);
    });
  }
  // The plate maps after the icon window, so the host hides the icon window
  // and maps it again on top once the plate is up (ZPR-25). The icon reveal
  // waits for that, so the re-raise can only ever happen while the icons are
  // still invisible. Without a host there is nothing to wait for, and a plate
  // that never comes up must not hold the icons forever.
  const STARTUP_STACK_TIMEOUT_MS = 2000;
  let iconsStacked = typeof window === 'undefined' || !window.webkit?.messageHandlers?.dock;
  let iconsStackedWaiters = [];
  function markIconsStacked() {
    if (iconsStacked) return;
    iconsStacked = true;
    for (const resolve of iconsStackedWaiters) resolve();
    iconsStackedWaiters = [];
  }
  function whenIconsStacked() {
    if (iconsStacked) return Promise.resolve();
    return new Promise((resolve) => {
      iconsStackedWaiters.push(resolve);
      window.setTimeout(resolve, STARTUP_STACK_TIMEOUT_MS);
    });
  }
  let startupPlateShown = false;
  let startupRevealPending = false;
  let startupRevealTimer = 0;
  let startupRevealRaf = 0;
  let startupDecodeTimer = 0;
  let startupIconAnims = [];
  let startupRevealKeys = $state(null);
  // Mounting 20+ tiles is a ~80ms synchronous render. It used to land inside the
  // reveal slide (the dance is deliberately started after the reveal), which cost
  // the slide most of its frames right where the icons appear. The tiles are
  // invisible until `.dock.startup-done` — `.icon-enter` is opacity 0 and
  // `.icon::after` is suppressed — so they can be mounted early and sit there;
  // the dance then only has to start the springs.
  let startupMounted = $state(false);
  let startupRenderIcons = $derived(startupMounted || startupReveal || startupDone);
  // Arm the slide transition only once rowCx has held steady for a beat. Startup
  // both streams tiles in (the initial fill) and resizes the window to full width
  // — all of which move rowCx; transitioning through that reads as a glitchy
  // fly-in (half slide, then snap). So SNAP until it settles, then slide genuine
  // post-startup enter/exit. Driven by every rowCx change, not just resize.
  function armSlideWhenStable() {
    if (slideReady) return;
    if (stabilizeTimer) clearTimeout(stabilizeTimer);
    stabilizeTimer = window.setTimeout(() => (slideReady = true), 300);
  }
  // Decoding is kicked while the dock is still off screen and awaited again at
  // dance time; memoised so the two callers share one pass (and one timeout).
  // Decode completion lands a texture-upload burst that used to fall inside the
  // reveal slide, one frame before the dance.
  // --- icon pixels the page owns -----------------------------------------
  // WebKit prunes the decoded data of <img> resources that have not been painted
  // for a while, so the first paint after a long hide re-decoded every icon
  // synchronously on the main thread — measured at ~210ms of libpng inflate for
  // 22 icons, which is the reveal stall. `decoding="async"` does not help: the
  // hint governs the image UPDATE path, not a decode forced by painting.
  // So each icon is decoded ONCE into an ImageBitmap we hold ourselves (JS-owned
  // pixels, outside the memory cache and not prunable) and tiles paint from it
  // into a canvas. Nothing to re-decode, at any point.
  // The decoded master is kept at the SOURCE resolution the host hands us
  // (apps.rs ICON_SIZE) — but it is NOT what a tile paints. What a tile paints is
  // a mip of it sized to the icon's current on-screen size; see rasterPxFor.
  //
  // Why not just paint the master and let CSS size it: whatever is in a tile's
  // backing store is uploaded as a texture (`.ico` is a composited layer), and
  // every scale after that is a GPU bilinear sample — four taps, so shrinking by
  // much drops most of the source and speckles thin strokes differently on every
  // subpixel phase. The engine does the same thing INSIDE canvas: `drawImage` is
  // one bilinear resample however far it shrinks, so building the mip is the part
  // that has to be done properly (areaResample in lib/icon-raster.js).
  // Ground truth for "properly" is the same icon in an <img> at the same size:
  // that is the engine's own scaler, and it is what does not shimmer. Measured
  // against it in the running dock (RMSE over the rendered pixels, and mean
  // |laplacian| as a speckle proxy — the <img> reads 17.8):
  //   512 master straight into the tile ...... RMSE 10.9   speckle 20.4
  //   mip built with one drawImage ...........      4.9            17.0
  //   mip area-averaged (this) ...............      1.9            18.0
  // The second half of the shimmer: WebKitGTK has no fractional-scale support,
  // so on a 1.5x output it rasters the page at devicePixelRatio 2 and GTK
  // composites the whole page down by 0.75 — one more bilinear pass, outside the
  // page, on every frame. Rastering icons for the devicePixelRatio grid feeds
  // that pass content finer than the grid it lands on, and it speckles thin
  // strokes exactly the way an oversampled tile texture does — with <img> and
  // <canvas> alike, which is why a browser on the same output (true fractional,
  // no composite downscale) looks clean while the dock did not. The mips
  // therefore stay SIZED on the device grid (1:1 into the page buffer, no
  // resample WebKit-side at rest) but are BUILT with the averaging footprint
  // widened to the output pixel (mipFootprint below): content band-limited to
  // the pixels that actually reach the screen is phase-stable under the
  // composite downscale, without paying a second upsample blur.
  const ICON_RASTER_PX = 512;
  const iconBitmaps = new Map(); // src -> Promise<ImageBitmap | null> (the master)
  const iconMips = new Map(); // `${src}@${px}` -> Promise<ImageBitmap | null>
  const liveIconCanvases = new Set(); // { node, src, i, px } for sizing + the repaint net
  // devicePixelRatio fires no event of its own; a resolution media query does, and
  // re-arms itself because the effect reads the value it matches on. Without this a
  // display-scale change would leave every tile rastered for the old grid.
  let deviceScale = $state(typeof window === 'undefined' ? 1 : window.devicePixelRatio || 1);
  $effect(() => {
    const media = window.matchMedia(`(resolution: ${deviceScale}dppx)`);
    const onChange = () => (deviceScale = window.devicePixelRatio || 1);
    media.addEventListener('change', onChange);
    return () => media.removeEventListener('change', onChange);
  });
  // The output's fractional scale, pushed by the host (null without one — plain
  // browsers already render on the grid they report).
  let outputScale = $state(null);
  // The finest grid our pixels actually land on. min() and not just outputScale:
  // if WebKitGTK ever gains fractional scaling, devicePixelRatio becomes the
  // fractional value itself, the composite downscale disappears, and this folds
  // back to the device grid on its own.
  const rasterScale = $derived(
    outputScale ? Math.min(deviceScale, outputScale) : deviceScale,
  );
  // How much wider than a device pixel each mip pixel's averaging window is —
  // the band-limit for the composite downscale (4/3 on a 1.5x output, 1 when
  // the grids agree and this is a no-op).
  const mipFootprint = $derived(Math.max(1, deviceScale / rasterScale));

  function iconBitmap(src) {
    let entry = iconBitmaps.get(src);
    if (entry) return entry;
    // Rasterise through an <img> so SVG and PNG sources take the same path (an
    // SVG blob is not a valid createImageBitmap source), then snapshot the
    // result into an ImageBitmap and let the <img> go.
    entry = (async () => {
      try {
        const img = new Image();
        img.decoding = 'async';
        img.src = src;
        if (!img.complete) await new Promise((ok, no) => ((img.onload = ok), (img.onerror = no)));
        if (img.decode) await img.decode().catch(() => {});
        const off = document.createElement('canvas');
        off.width = ICON_RASTER_PX;
        off.height = ICON_RASTER_PX;
        const ctx = off.getContext('2d');
        ctx.imageSmoothingEnabled = true;
        ctx.imageSmoothingQuality = 'high';
        const w = img.naturalWidth || ICON_RASTER_PX;
        const h = img.naturalHeight || ICON_RASTER_PX;
        // object-fit: contain, so non-square icons keep their aspect ratio. An SVG
        // source rasterises straight at ICON_RASTER_PX here, so it stays crisp at
        // peak magnification too.
        const k = Math.min(ICON_RASTER_PX / w, ICON_RASTER_PX / h);
        const dw = w * k;
        const dh = h * k;
        // The master is only ever an intermediate — the rungs are area-averaged
        // out of it — but it is still a shrink, so give it the same treatment
        // once it passes 2x. Aspect is preserved, so a non-square icon still
        // lands centred in the square master.
        const fitted = k < 0.5 ? shrinkArea(img, w, h, dw, dh) : img;
        ctx.drawImage(fitted, (ICON_RASTER_PX - dw) / 2, (ICON_RASTER_PX - dh) / 2, dw, dh);
        return await createImageBitmap(off);
      } catch {
        return null;
      }
    })();
    iconBitmaps.set(src, entry);
    return entry;
  }

  /// One resample into a fresh canvas.
  function shrinkStep(source, w, h) {
    const off = document.createElement('canvas');
    off.width = Math.max(1, Math.round(w));
    off.height = Math.max(1, Math.round(h));
    const ctx = off.getContext('2d');
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(source, 0, 0, off.width, off.height);
    return off;
  }

  /// Shrink `source` (`fromW` x `fromH`) to `toW` x `toH` by averaging the source
  /// area behind each destination pixel. See areaResample for why a plain
  /// drawImage cannot be used here — it is the whole reason icons shimmered.
  function shrinkArea(source, fromW, fromH, toW, toH, footprint = 1) {
    const w = Math.max(1, Math.round(toW));
    const h = Math.max(1, Math.round(toH));
    const src = shrinkStep(source, fromW, fromH); // into a canvas we can read
    const data = src.getContext('2d').getImageData(0, 0, src.width, src.height);
    const out = document.createElement('canvas');
    out.width = w;
    out.height = h;
    const pixels = areaResample(data.data, src.width, src.height, w, h, footprint);
    out.getContext('2d').putImageData(new ImageData(pixels, w, h), 0, 0);
    return out;
  }

  let rasterWorkerClient;
  function shrinkIconArea(master, px, footprint) {
    if (rasterWorkerClient === undefined) {
      try {
        rasterWorkerClient = createRasterWorkerClient(
          new Worker(new URL('./lib/icon-raster.worker.js', import.meta.url), { type: 'module' }),
        );
      } catch {
        rasterWorkerClient = null;
      }
    }
    const fallback = () => queueRasterWork(() =>
      shrinkArea(master, ICON_RASTER_PX, ICON_RASTER_PX, px, px, footprint));
    if (!rasterWorkerClient) return fallback();
    return rasterWorkerClient(master, () => {
      const canvas = shrinkStep(master, ICON_RASTER_PX, ICON_RASTER_PX);
      return canvas.getContext('2d').getImageData(0, 0, ICON_RASTER_PX, ICON_RASTER_PX);
    }, px, footprint).then((pixels) => {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = px;
      canvas.getContext('2d').putImageData(new ImageData(pixels, px, px), 0, 0);
      return canvas;
    }).catch(fallback);
  }

  /// A mip of the master: sized to `px` device pixels, band-limited to the
  /// output grid (mipFootprint). Built once per (icon, rung, footprint) and
  /// held like the master is — these are the pixels tiles actually paint.
  //
  // The footprint is part of the key because it is baked into the pixels: the
  // host's output scale lands with the Ready batch, AFTER the startup rasters
  // are built, and those must not be mistaken for the re-gridded ones.
  function iconMip(src, px) {
    // A full-size "mip" is the master itself (only the kill-switch ladder asks:
    // the real ladder tops out at round(FACE_MAX * dpr), far below 512). No
    // band-limit either — a 512 rung is never shown 1:1, and raw mode exists to
    // reproduce the pre-mip path exactly.
    if (px === ICON_RASTER_PX) return iconBitmap(src);
    const key = `${src}@f${mipFootprint}@${px}`;
    let entry = iconMips.get(key);
    if (entry) return entry;
    const footprint = mipFootprint;
    entry = iconBitmap(src).then((master) => {
      if (!master) return null;
      const build = async () => {
        try {
          const canvas = px === rasterLadder[0]
            ? shrinkArea(master, ICON_RASTER_PX, ICON_RASTER_PX, px, px, footprint)
            : await shrinkIconArea(master, px, footprint);
          return await createImageBitmap(canvas);
        } catch {
          return null;
        }
      };
      return build();
    });
    iconMips.set(key, entry);
    return entry;
  }

  // Rungs of the raster ladder, in device pixels: resting size up to full zoom.
  // Recomputed when the icon size, the zoom bump or the display scale changes.
  // (Device pixels, NOT output pixels: at rest the mip then lands 1:1 in the
  // page buffer. The output grid enters as the mips' band-limit, not their size.)
  // Kill switch for the raster pipeline: __iconPipeline(false) pins every tile
  // to the raw 512 master — the pre-mip path — so a suspected frame drop can be
  // A/B'd live in seconds. Deliberately zero steady-state cost: flipping it
  // swaps the ladder $derived ONCE (a single 512 rung makes rasterPxFor return
  // 512 forever, so the per-frame sync early-outs exactly as before, no new
  // branch), the mip sweep then frees the real mips, and the only rawIcons
  // guards sit in event-frequency code (zoom-end relayer, quiet-timer refine,
  // settle-timer snap) — never in the per-frame path. Snap offsets stay applied
  // so raw mode differs in TEXTURES only, keeping the A/B honest.
  let rawIcons = $state(false);
  let rasterLadder = $derived(
    rawIcons
      ? [ICON_RASTER_PX]
      : buildRasterLadder({ base: BASE, faceMax: FACE_MAX, dpr: deviceScale, step: RASTER_STEP }),
  );
  window.__iconPipeline = (on = true) => {
    rawIcons = !on;
    return rawIcons ? 'icon pipeline OFF — raw 512 masters' : 'icon pipeline ON';
  };

  /// Device pixels to raster a tile at, for a magnification factor of `scale`.
  const rasterPxFor = (scale) =>
    rasterRungFor(rasterLadder, { base: BASE, scale, dpr: deviceScale });

  // WebKitGTK composites a 2D canvas on the GPU only when its area exceeds
  // 128x128 device px. Shrinking a GPU canvas to or below that switches it to a
  // software backend but leaves the old GPU layer composited under the new
  // paint until the layer is rebuilt, so translucent icons render doubled for
  // the rest of a zoom-out. Rebuilding that one canvas's layer in the same task
  // as the shrink means no doubled frame is ever painted. GPU canvases stay:
  // forcing software everywhere adds a resample mid-zoom and softens the icons.
  // See docs/high-refresh-rendering.md (2026-09-25).
  const GPU_CANVAS_MIN_AREA = 128 * 128;
  function drawIconBitmap(ctx, bmp, px) {
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.clearRect(0, 0, px, px);
    ctx.drawImage(bmp, 0, 0, px, px);
  }
  function paintIconCanvas(rec, bmp, px) {
    const node = rec.node;
    if (!node || !bmp) return;
    const leavesGpu = node.width * node.height > GPU_CANVAS_MIN_AREA && px * px <= GPU_CANVAS_MIN_AREA;
    if (node.width !== px) node.width = px;
    if (node.height !== px) node.height = px;
    const ctx = node.getContext('2d');
    if (!ctx) return;
    try {
      drawIconBitmap(ctx, bmp, px);
      if (leavesGpu) {
        rebuildCanvasLayers([rec], () => void node.offsetWidth, () => drawIconBitmap(ctx, bmp, px));
      }
    } catch {
      return; // the mip was swept between the await and here; the next sync repaints
    }
    node.dataset.mip = `${px}:${bmp.width}:f${mipFootprint}`;
    rec.px = px;
  }

  /// Paint `rec` at rung `px`. The mip may not exist yet on the very first hover
  /// past a rung; the await lands within a frame or two and the stale-guard drops
  /// it if the tile has moved on (or changed icon) in the meantime.
  function setIconRaster(rec, px) {
    const src = rec.src;
    const request = rec.rasterRequest = (rec.rasterRequest ?? 0) + 1;
    rec.want = px;
    rec.refined = null; // the ladder owns this tile again
    const mip = iconMip(src, px);
    mip.then((bmp) => {
      if (!liveIconCanvases.has(rec) || rec.rasterRequest !== request
          || rec.src !== src || rec.want !== px) return;
      paintIconCanvas(rec, bmp, px);
    });
  }

  const RASTER_SETTLE_MS = 180;
  let rasterSettleTimer = 0;

  /// Keep every tile's raster on the rung its current magnification asks for.
  /// Runs per frame off `scales`; the rung compare is the early-out, so a frame
  /// where nothing crossed a rung costs one multiply per tile.
  //
  // Both directions, immediately. Descending late was tempting — it is only
  // bookkeeping, and it saves repaints — but it breaks the one invariant that
  // stops the shimmer: while the cursor sweeps the row, a tile that was big would
  // keep its big texture all the way back down and get minified the whole time,
  // which is the artifact, not an optimisation. Switching rungs is a canvas resize
  // and one drawImage from a mip that is already built, so it is cheap enough to
  // do the honest thing every frame.
  function syncIconRasters() {
    for (const rec of liveIconCanvases) {
      const scale = scales[rec.i] ?? 1;
      if (rec.refined != null) {
        // a refined (exact-size) raster survives hand tremor and slow drift;
        // only a real move re-enters the ladder (see refineIconRasters)
        const shown = BASE * scale * deviceScale;
        if (magnifying && keepRefinedRaster(rec.refined, shown, rasterLadder[0])) continue;
        rec.refined = null;
      }
      const px = rasterPxFor(scale);
      if (px !== rec.want) setIconRaster(rec, px);
    }
  }

  // --- idle refine: exact-size rasters for a paused magnification -------------
  // A held magnification parks most tiles BETWEEN rungs: the rung is GPU-
  // upsampled by a fractional 1..1.06x, and the leakage of that interpolation is
  // one more thing for the composite downscale to speckle. Invisible while the
  // row moves — but a hand resting on the mouse micro-jitters the subpixel
  // phase, and the strokes boil in place. So when the envelope goes quiet while
  // magnified, every tile re-rasters at its EXACT shown device size: upsample
  // factor 1, the same one-resample chain the resting state gets. The slack
  // keeps that raster through tremor instead of thrashing rung repaints and
  // rebuilds at the tremor rate; crossing it is a real move and rejoins the
  // ladder on the next sync.
  // Resampling runs off-thread, so a settled pose no longer needs a long quiet
  // delay to protect the next animation frame.
  const REFINE_QUIET_MS = 16;
  // keepRefinedRaster shares growth tolerance between sync and refine. Shrinking
  // only permits half-pixel rounding, and reaching rest requires the rest mip.
  let refineTimer = 0;
  let refineGeneration = 0;
  function cancelIconRefine() {
    refineGeneration++;
    if (refineTimer) {
      clearTimeout(refineTimer);
      refineTimer = 0;
    }
  }
  function scheduleIconRefine() {
    cancelIconRefine();
    refineTimer = window.setTimeout(refineIconRasters, REFINE_QUIET_MS);
  }
  async function refineIconRasters() {
    refineTimer = 0;
    if (!magnifying || rawIcons || rasterMotionBusy() || !hoverInside) return;
    const generation = refineGeneration;
    const footprint = mipFootprint;
    const refinements = [];
    for (const rec of liveIconCanvases) {
      const shown = BASE * (scales[rec.i] ?? 1) * deviceScale;
      // floor, not round: rounding up would minify by a fraction of a texel,
      // and upsample-only is the invariant that keeps every resample smooth
      const px = Math.floor(shown);
      if (px <= 0) continue;
      // the same slack the sync uses: a raster refined for (almost) this size
      // already exists — rebuilding it 1px different on every tremor lull IS
      // the boil this pass is here to remove
      if (keepRefinedRaster(rec.refined, shown, rasterLadder[0])) continue;
      if (rec.px === px && rec.want === px) {
        rec.refined = px;
        continue;
      }
      const src = rec.src;
      // Do not claim the target until it paints. Pending exact rasters must
      // neither suppress a ladder update nor be overwritten by an older mip.
      // an exact rung reuses its cached mip (rest and peak zoom land here);
      // anything else is a one-off build straight from the master, uncached —
      // arbitrary hold sizes would silt up the mip cache
      const source = rasterLadder.includes(px)
        ? iconMip(src, px)
        : (async () => {
            const master = await iconBitmap(src);
            if (!master || generation !== refineGeneration) return null;
            return shrinkIconArea(master, px, footprint);
          })();
      refinements.push(source.then((bmp) => ({ rec, src, px, bmp }),
        () => ({ rec, src, px, bmp: null })));
    }
    // Publish a settled pose together instead of visibly sharpening left to right.
    const ready = await Promise.all(refinements);
    if (generation !== refineGeneration || rasterMotionBusy() || !hoverInside
        || !magnifying || footprint !== mipFootprint) return;
    for (const { rec, src, px, bmp } of ready) {
      if (!bmp || !liveIconCanvases.has(rec) || rec.src !== src) continue;
      rec.rasterRequest = (rec.rasterRequest ?? 0) + 1;
      rec.want = px;
      paintIconCanvas(rec, bmp, px);
      rec.refined = px;
    }
  }

  /// Mips no current setting asks for any more — every icon-size change mints a
  /// new ladder (and a settings slider drags through dozens of them), and an
  /// output-scale change re-bakes the band-limit into every key.
  function dropStaleIconMips() {
    const keep = new Set(rasterLadder.map((px) => `@f${mipFootprint}@${px}`));
    for (const [key, entry] of iconMips) {
      const at = key.lastIndexOf('@f');
      if (at >= 0 && keep.has(key.slice(at))) continue;
      iconMips.delete(key);
      entry.then((bmp) => bmp?.close?.());
    }
  }

  $effect(() => {
    scales;
    rasterLadder;
    syncIconRasters();
  });

  // An output-scale push re-bakes the band-limit, which lives in the PIXELS, not
  // the rung size — every tile repaints even though its rung px is unchanged.
  // In practice this runs once, at the first Ready after startup rasters.
  $effect(() => {
    mipFootprint;
    cancelIconRefine();
    for (const rec of liveIconCanvases) {
      rec.want = 0;
      rec.refined = null;
    }
    untrack(syncIconRasters);
  });

  // A new ladder (icon size, zoom bump, display scale) or a new footprint
  // (output scale) leaves the old mips cached. Sweep and re-warm once things
  // stop moving — the Settings slider drags through a ladder per step and none
  // of those are worth building.
  $effect(() => {
    rasterLadder;
    mipFootprint;
    if (rasterSettleTimer) clearTimeout(rasterSettleTimer);
    rasterSettleTimer = window.setTimeout(() => {
      rasterSettleTimer = 0;
      dropStaleIconMips();
      warmZoomRungs();
    }, RASTER_SETTLE_MS);
  });

  // A folder pinned after startup still swaps in the arrow without waiting on an
  // SVG decode. Memoized, so re-runs on later tile updates are a Map lookup.
  $effect(() => {
    if (displayTiles.some((g) => g.kind === 'folder')) iconMip(stackCloseIconUrl, rasterLadder[0]);
  });

  // Keep barely enlarged edge icons on the resting CSS path. The per-button
  // action preserves hysteresis across updates without changing the zoom math.
  function iconRasterMode(node, geometry) {
    let resting = false;
    function update({ base, scale, dpr }) {
      resting = restingRasterMode(resting, base, scale, dpr);
      node.classList.toggle('resting-raster', resting);
    }
    update(geometry);
    return { update };
  }

  /// Tile icon: paints from the owned mips, repaints when the icon changes.
  function iconCanvas(node, param) {
    const rec = { node, src: param.src, i: param.i, px: 0, want: 0, refined: null };
    liveIconCanvases.add(rec);
    setIconRaster(rec, rasterPxFor(scales[rec.i] ?? 1));
    return {
      update(next) {
        rec.i = next.i;
        if (next.src === rec.src) return;
        rec.src = next.src;
        rec.px = 0;
        rec.want = 0;
        setIconRaster(rec, rasterPxFor(scales[rec.i] ?? 1));
      },
      destroy() {
        liveIconCanvases.delete(rec);
      },
    };
  }

  /// Safety net: a canvas backing store can be dropped under memory pressure and
  /// there is no event for it. Repainting from the cached bitmaps is a handful of
  /// drawImage calls, so it is cheap enough to just do on every reveal.
  function repaintIconCanvases() {
    for (const rec of liveIconCanvases) {
      setIconRaster(rec, rasterPxFor(scales[rec.i] ?? 1));
    }
    scheduleRestSnap();
  }

  /// Build the rungs above resting one at a time, in whatever gaps the browser
  /// has. Kicked off behind the startup decode and again whenever the ladder
  /// changes, so a hover never has to build more than it happens to catch.
  const idle =
    typeof requestIdleCallback === 'function'
      ? (fn) => requestIdleCallback(fn, { timeout: 500 })
      : (fn) => window.setTimeout(fn, 32);
  const rasterMotionBusy = () => Boolean(
    raf || zoomAmount !== zoomTarget || shapesSettling
    || slideRaf || slideProgress !== slideTarget,
  );
  const queueRasterWork = createRasterWorkQueue(idle, rasterMotionBusy);
  let warmGeneration = 0;
  function warmZoomRungs(srcs = tileIconSources()) {
    const work = [];
    for (const px of rasterLadder.slice(1)) for (const src of srcs) work.push([src, px]);
    if (work.length === 0) return;
    // A new ladder abandons the pass in flight — its rungs are the old sizes.
    const generation = ++warmGeneration;
    let i = 0;
    const pump = () => {
      if (generation !== warmGeneration || i >= work.length) return;
      const [src, px] = work[i++];
      iconMip(src, px).finally(() => idle(pump));
    };
    idle(pump);
  }

  let startupDecodePromise = null;
  function decodeStartupIcons() {
    return (startupDecodePromise ??= runStartupDecode());
  }
  // Every raster a tile can paint: its own icon, plus the close arrow a folder
  // pin swaps in while its stack is open.
  function tileIconSources() {
    const srcs = displayTiles.map((g) => g.icon).filter(Boolean);
    if (displayTiles.some((g) => g.kind === 'folder')) srcs.push(stackCloseIconUrl);
    return [...new Set(srcs)];
  }
  function runStartupDecode() {
    const srcs = tileIconSources();
    if (srcs.length === 0 || typeof Image === 'undefined') return Promise.resolve();

    // Warms the SAME caches the tiles paint from, so startup pays the decode once
    // and nothing decodes again for the life of the process. Only the RESTING
    // rung is built here — that is what the first paint needs. The zoom rungs are
    // ~1.5ms of area-average each and there are three per icon, which is a
    // reveal's worth of main thread if it all lands at once, so they trickle in
    // afterwards (see warmZoomRungs); until one arrives its tile paints the rung
    // below, upscaled.
    const decodes = Promise.allSettled(
      srcs.map((src) =>
        iconBitmap(src).then((bmp) => (bmp ? iconMip(src, rasterLadder[0]) : null)),
      ),
    );
    warmZoomRungs(srcs);

    return Promise.race([
      decodes,
      new Promise((resolve) => {
        startupDecodeTimer = window.setTimeout(() => {
          startupDecodeTimer = 0;
          resolve();
        }, STARTUP_DECODE_TIMEOUT_MS);
      }),
    ]).finally(() => {
      if (startupDecodeTimer) clearTimeout(startupDecodeTimer), (startupDecodeTimer = 0);
    });
  }

  function startupIconFrames() {
    return springFrames({
      durationMs: STARTUP_ICON_MS,
      steps: 76,
      zeta: 0.43,
      omega: 18.5,
      frame(resp, p) {
        const y = 18 * resp;
        const baseScale = 1 + (0.9 - 1) * resp;
        // Same-slot reorder uses a small spring-driven squash/stretch. Keep that
        // language here, just without x/y travel or skew.
        const stretch = 0.035 * resp;
        const scaleX = 1 + stretch;
        const scaleY = 1 - 0.72 * stretch;
        return {
          opacity: p < 0.18 ? p / 0.18 : 1,
          transform: `translate3d(0, ${y.toFixed(3)}px, 0) scale(${baseScale.toFixed(4)}) scaleX(${scaleX.toFixed(4)}) scaleY(${scaleY.toFixed(4)})`,
        };
      },
    });
  }

  function runStartupIconSprings() {
    if (!dockEl) return;
    for (const anim of startupIconAnims) anim.cancel();
    startupIconAnims = [];
    const frames = startupIconFrames();
    const els = dockEl.querySelectorAll('.startup-reveal-icon');
    els.forEach((el, i) => {
      const anim = el.animate(frames, {
        duration: STARTUP_ICON_MS,
        delay: Math.min(i, STARTUP_STAGGER_CAP) * STARTUP_STAGGER_MS,
        easing: 'linear',
        fill: 'both',
      });
      startupIconAnims.push(anim);
    });
  }

  function showStartupPlate() {
    if (startupPlateShown) return;
    startupPlateShown = true;
    sendPlateW(restingPlateW);
    sendInput(restingPlateW, INPUT_REST_H);
  }

  function scheduleStartupReveal() {
    if (startupReveal || startupDone || startupRevealPending || startupRevealRaf) return;
    startupRevealPending = true;
    decodeStartupIcons().finally(() => {
      if (startupDone || startupReveal || dockHidden) {
        startupRevealPending = false;
        return;
      }
      showStartupPlate();
      Promise.all([
        new Promise((resolve) => window.setTimeout(resolve, STARTUP_PLATE_LEAD_MS)),
        whenIconsStacked(),
      ]).then(() => {
        if (startupDone || startupReveal || dockHidden) {
          startupRevealPending = false;
          return;
        }
        startupRevealRaf = requestAnimationFrame(() => {
          if (startupDone || startupReveal || dockHidden) {
            startupRevealRaf = 0;
            startupRevealPending = false;
            return;
          }
          startupRevealRaf = requestAnimationFrame(async () => {
            startupRevealRaf = 0;
            if (startupDone || startupReveal || dockHidden) {
              startupRevealPending = false;
              return;
            }
            const revealKeys = displayTiles.map(keyOf).filter(Boolean);
            startupRevealPending = false;
            startupRevealKeys = revealKeys;
            toRust({ type: 'startuprevealstarted' });
            const dbgT0 = performance.now();
            startupReveal = true;
            await tick();
            const dbgT1 = performance.now();
            runStartupIconSprings();
            if (revealDebug) {
              console.log(
                `[startup] icons=${revealKeys.length} render=${(dbgT1 - dbgT0).toFixed(1)}ms ` +
                  `springs=${(performance.now() - dbgT1).toFixed(1)}ms ` +
                  `sinceSlide=${(dbgT0 - slideSchedAt).toFixed(0)}ms`,
              );
            }
            const lastDelay =
              Math.min(Math.max(0, revealKeys.length - 1), STARTUP_STAGGER_CAP) *
              STARTUP_STAGGER_MS;
            if (startupRevealTimer) clearTimeout(startupRevealTimer);
            startupRevealTimer = window.setTimeout(() => {
              startupRevealTimer = 0;
              const revealed = new Set(startupRevealKeys ?? []);
              const lateKeys = displayTiles.map(keyOf).filter((key) => key && !revealed.has(key));
              if (lateKeys.length) {
                const late = new Set(lateKeys);
                const next = displayTiles.map((g) =>
                  late.has(keyOf(g)) ? { ...g, entering: true, exiting: false } : g,
                );
                if (!sameDisplayTiles(displayTiles, next)) displayTiles = next;
                for (const key of lateKeys) scheduleEnterDone(key);
              }
              startupDone = true;
              startupReveal = false;
              startupRevealKeys = null;
              signalStartupComplete();
              replayStartupPointer();
              requestAnimationFrame(() => {
                for (const anim of startupIconAnims) anim.cancel();
                startupIconAnims = [];
              });
            }, STARTUP_ICON_MS + lastDelay + STARTUP_SETTLE_MS);
          });
        });
      });
    });
  }
  const recenterRow = () => {
    viewportW = window.innerWidth; // auto-fit re-solves on monitor/size changes
    rowCx = Math.round((window.innerWidth - restingPlateW) / 2);
    armSlideWhenStable();
    sendMinGeom(); // icon x depends on innerWidth
  };
  // The plate itself breathes with hover magnification. Send rounded pixel targets
  // only when they actually change; the native plate process eases between them.
  // The target is the CONTINUOUS zoom envelope (see lib/zoom-envelope.js), so a
  // sliding cursor no longer makes it ripple — no deadband needed here.
  let restingPlateW = 0;
  let lastPlateW = -1;
  let lastPlateH = -1;
  let lastLayoutKey = '';
  let lastInputKey = '';
  let winW = 0; // current icon-window size (from the layout effect), for the menu
  let winH = 0;
  let tooltipName = $state('');
  let tooltipX = $state(0);
  let tooltipVisible = $state(false);
  let menu = $state(null); // current native menu snapshot + session-scoped helper token
  let lastMenuArrowOffsetX = null;
  let menuOpenGeneration = 0;
  let launchingKeys = $state({});
  let bounceLinger = $state({});
  // launch-bounce style: 'a' bounce (default) · 'c' squash & stretch ·
  // 'm' recent-macOS slow single bounce.
  let bounceVariant = $derived(behaviorSettings.launch_animation);
  window.__bounce = (v) => window.__dock.updateBehaviorSettings({ launch_animation: v });
  let iconShadow = $derived(surfaceSettings.icon_shadow);
  const rgba = (color, opacity) => {
    const hex = String(color || '#000000').replace('#', '');
    const channels = hex.length === 6
      ? [hex.slice(0, 2), hex.slice(2, 4), hex.slice(4, 6)].map((part) => parseInt(part, 16))
      : [0, 0, 0];
    return `rgba(${channels[0]}, ${channels[1]}, ${channels[2]}, ${opacity})`;
  };
  const shadowFilterFor = (s, scale = 1) =>
    [
      `drop-shadow(0 ${s.ambient_offset_y * scale}px ${s.ambient_blur * scale}px ${rgba(s.color, s.ambient_opacity)})`,
      `drop-shadow(0 ${s.key_offset_y * scale}px ${s.key_blur * scale}px ${rgba(s.color, s.key_opacity)})`,
    ].join(' ');
  // Follower (rendered at its visual size): unscaled shadow.
  let iconShadowFilter = $derived(iconShadow.enabled ? shadowFilterFor(iconShadow) : 'none');
  // Magnified dock icons are rasterized at FACE_MAX then GPU-scaled by 1/(1+BUMP) at
  // rest, so pre-multiply the shadow lengths by (1+BUMP) to keep the resting shadow
  // visually identical to before (it now grows with the icon on zoom, which is desired).
  let iconShadowFilterMag = $derived(
    iconShadow.enabled ? shadowFilterFor(iconShadow, 1 + BUMP) : 'none',
  );
  let dragFollowerLiftFilter = $derived.by(() =>
    iconShadow.enabled ? 'none' : 'drop-shadow(0 10px 18px rgba(0, 0, 0, 0.5))',
  );
  window.__iconShadow = (patch = {}) => {
    if (typeof patch === 'boolean') {
      return window.__dock.updateSurfaceSettings({ icon_shadow: { enabled: patch } }).icon_shadow;
    } else {
      return window.__dock.updateSurfaceSettings({ icon_shadow: patch }).icon_shadow;
    }
  };
  let hoverInside = false;
  let hoverActive = false;
  // True exactly while recompute is driving the row per frame — which is exactly when
  // `scales` is populated, so it is DERIVED from that rather than tracked alongside it.
  // It was a separate flag, and the five teardown paths that clear `scales` had to
  // remember to clear it too; three of them didn't, which left the class stuck on
  // through a reorder drag and killed the very transition the drag depends on.
  //
  // What it gates: the icons' CSS transitions, which are retargeted every frame while
  // magnifying and so act as a ~62ms lag on top of the JS envelope rather than a 110ms
  // ease — smearing the ramp and desyncing the plate, which never had them. They stay ON
  // everywhere else, where the transform IS the animation: the reorder drag-shift, and
  // the resting-position slide when a tile enters or leaves the row.
  let magnifying = $derived(scales.length > 0);
  // A magnification leaves every tile canvas in the composited-layer state the
  // animated transform promoted it into, and WebKit renders that path visibly
  // differently from the cold-boot one: identical DOM, identical canvas bytes
  // (verified by content hash), yet the on-screen tile comes out crisper — its
  // thin strokes alias under the GTK fractional-scale downscale again (the
  // milder post-zoom shimmer). A display toggle inside a single style pass
  // rebuilds the element's layer without one hidden frame ever being painted,
  // and returns the tile to the cold path — measured pixel-exact against a
  // never-zoomed dock. WebKit may discard larger canvas textures during that
  // display toggle, so every restored canvas is explicitly repainted from its
  // cached resting mip. One batched reflow, one rAF after the ramp hands the row
  // back to rest (so the last transform write of the ramp is already behind us).
  let relayerRaf = 0;
  $effect(() => {
    if (relayerRaf) {
      cancelAnimationFrame(relayerRaf);
      relayerRaf = 0;
    }
    if (magnifying || rawIcons) return;
    relayerRaf = requestAnimationFrame(() => {
      relayerRaf = 0;
      rebuildCanvasLayers(
        liveIconCanvases,
        () => void document.body.offsetWidth, // one forced reflow for the whole batch
        (rec) => setIconRaster(rec, rasterPxFor(1)),
      );
    });
  });

  // --- rest phase snap ---------------------------------------------------------
  // A resting tile's raster is 1:1 with the device grid in SIZE (the resting rung
  // is exactly round(BASE * dpr)), but not in PHASE: the centring chain above it
  // (--tx to two decimals, two left:50% + translate(-50%) hops of fractional
  // widths) sums to a fractional device offset, different per tile. A texel
  // bilinear-sampled at phase 0.5 lands half-bright on two pixels — thin strokes
  // read chunky on one icon and soft on its neighbour, from content that is
  // byte-identical. So once the row settles at rest, measure each canvas's real
  // corner, and cancel the leftover fraction with a compensating translate
  // (--snap-x/y). BOTH .ico transforms carry the vars: only the resting state
  // needs the phase, but if the magnifying transform dropped them the
  // rest<->zoom handoff would be a one-frame sub-pixel jump, per tile, in a
  // random direction — visible as a snap at the end of the ramp. Constant
  // through the ramp, the offset reads as nothing while the row moves.
  // Corrections are at most half a device pixel.
  const REST_SNAP_DELAY_MS = 160; // outlast the 110ms return-to-rest transform ease
  let restSnapTimer = 0;
  function scheduleRestSnap() {
    if (restSnapTimer) clearTimeout(restSnapTimer);
    restSnapTimer = window.setTimeout(snapRestPhase, REST_SNAP_DELAY_MS);
  }
  function snapRestPhase() {
    restSnapTimer = 0;
    // rawIcons: hold the LAST measured offsets rather than clearing them, so the
    // kill switch changes textures only — geometry-identical A/B.
    if (magnifying || rawIcons) return;
    // Mid-slide the dock carries an in-flight transform (a reveal is ~220ms and
    // this timer fires at 160): any rect read now is a moving target. Re-arm
    // and measure once the slide has landed.
    if (slideRaf || slideProgress !== slideTarget) {
      scheduleRestSnap();
      return;
    }
    const dpr = window.devicePixelRatio || 1;
    // read every rect first, then write every style: one reflow for the batch
    const seen = [];
    for (const rec of liveIconCanvases) {
      const node = rec.node;
      if (!node?.isConnected) continue;
      if (node.closest('.bouncing')) continue; // mid-bounce rects are transient
      seen.push({ node, rect: node.getBoundingClientRect() });
    }
    for (const { node, rect } of seen) {
      const sx = parseFloat(node.style.getPropertyValue('--snap-x')) || 0;
      const sy = parseFloat(node.style.getPropertyValue('--snap-y')) || 0;
      // ABSOLUTE correction, derived from the UN-snapped geometry (the rect
      // minus the snap it already carries). Each measurement fully replaces
      // the previous one, so the stored offset is bounded to half a device
      // pixel forever — a reading taken at a bad moment costs at most that,
      // once, and the next settle replaces it. The first version corrected on
      // top of prior corrections; with occasional mid-animation reads, hours
      // of zoom/reveal cycles random-walked the offsets whole pixels and the
      // row visibly drifted off the plate and indicators.
      const bx = (rect.left - sx) * dpr;
      const by = (rect.bottom - sy) * dpr;
      const nx = (Math.round(bx) - bx) / dpr;
      const ny = (Math.round(by) - by) / dpr;
      if (Math.abs(nx - sx) < 1e-3 && Math.abs(ny - sy) < 1e-3) continue;
      node.style.setProperty('--snap-x', `${nx.toFixed(4)}px`);
      node.style.setProperty('--snap-y', `${ny.toFixed(4)}px`);
      // The counter badge is a sibling box with the same left:50%/bottom:0 anchor
      // and the same resting size, so it lands on the same fractional phase and
      // wants the same correction — without it the pill's 1px ring straddles two
      // device pixels on exactly the tiles whose icon we just snapped.
      const badge = node.parentElement?.querySelector('.count-scale');
      if (badge) {
        badge.style.setProperty('--snap-x', `${nx.toFixed(4)}px`);
        badge.style.setProperty('--snap-y', `${ny.toFixed(4)}px`);
      }
    }
  }
  // Re-measure whenever the resting geometry can have moved: the end of a
  // magnification, a tile entering/leaving/reordering, or a size change. Each
  // trigger just re-arms the settle timer; the snap itself bails while magnified.
  $effect(() => {
    magnifying;
    displayTiles;
    GEOMETRY;
    scheduleRestSnap();
  });
  let hoverIntentTimer = 0;
  // thumbnail popup session (native surface, no DOM): { g, key, token } | null
  let thumbs = null;
  let thumbsAvailable = true; // latched off on the helper's 'unavailable' event
  let thumbSingleWindow = false; // popup also on single-window tiles (persisted toggle)
  let thumbHoverKey = null; // key of the tile the cursor is nearest to (null off-dock)
  let thumbPopupHovered = false; // pointer is inside the popup surface (helper events)
  let lastPressAt = 0; // when the current click's press landed — the moment intent is fixed
  let thumbDwellTimer = 0;
  let thumbGraceTimer = 0;
  let lastThumbSpecJson = '';
  // Current icon centres in screen-centred coordinates. The popup body uses
  // restRow; only its arrow consumes this live magnified geometry.
  let thumbVisualCenterOffsets = new Map();
  let lastThumbArrowOffsetX = null;
  let wheelAccum = 0;
  let wheelKey = null;
  let lastWheelAt = 0;
  let displayTilesReady = false;
  let dockEl;
  let tooltipEl;
  let tooltipPlateRaf = 0;
  let lastTooltipPlateKey = '';
  const launchTimers = new Map();
  const enterTimers = new Map();
  const exitTimers = new Map();

  // rAF-throttled: compute a scale per tile from cursor x vs a FIXED grid
  // (the pill is viewport-centred in a fixed window, centre = innerWidth/2).
  let raf = 0;
  // The pointer, raw. Selection and geometry both read this: a filtered cursor SHIFTS
  // the whole profile, which is positional lag no matter how it is shaped, and slow
  // deliberate moves are exactly when the eye can see the row sitting behind the pointer.
  let cursorX = 0;
  // What the old CSS transition actually smoothed: each icon's own zoom FACTOR chasing
  // its target, which blends recent profiles rather than displacing the current one. That
  // is why it read as smooth without reading as lag. It is reproduced here, in JS, on the
  // falloff SHAPE only — the 0..1 cursor-distance term, before the envelope multiplies
  // it — so ZOOM_IN_MS/ZOOM_OUT_MS keep their exact timing and the plate, whose width is
  // the sum of these same values, cannot drift from the icons.
  let renderShape = [];
  let shapesSettling = false;
  let lastShapeAt = 0;
  function seedCursor(x) {
    cursorX = x;
    lastShapeAt = 0;
    renderShape = [];
  }
  // Advance every icon's rendered shape toward its target. Returns whether any is still
  // moving, so the frame loop keeps running after the pointer stops.
  function advanceShapes(target) {
    if (renderShape.length !== target.length) {
      renderShape = target.slice(); // tile count changed: no history to carry
      return false;
    }
    const now = performance.now();
    const dt = lastShapeAt ? Math.min(64, now - lastShapeAt) : 0;
    lastShapeAt = now;
    if (CURSOR_SMOOTH_MS <= 0 || dt <= 0) {
      renderShape = target.slice();
      return false;
    }
    const alpha = 1 - Math.exp(-dt / CURSOR_SMOOTH_MS);
    let moving = false;
    for (let i = 0; i < target.length; i++) {
      const next = renderShape[i] + (target[i] - renderShape[i]) * alpha;
      // 1/1000 of a zoom step is well under a pixel of icon; land it so the loop can stop
      renderShape[i] = Math.abs(target[i] - next) < 0.001 ? target[i] : next;
      if (renderShape[i] !== target[i]) moving = true;
    }
    return moving;
  }
  // ZPR-10 debug: window.__dockDebug(true) outlines the hit bounds (row strip, icon
  // faces, slots) and the last input-region rect + the routable edge strip.
  let debug = $state(false);
  let dbgInputW = $state(0);
  let dbgInputH = $state(0);
  // Magnification envelope: a 0..1 factor on BUMP that eases in when the pointer
  // arrives and out after it leaves, so the row doesn't snap between rest and full
  // zoom. Cursor tracking WITHIN the dock stays 1:1 (only the envelope is timed), and
  // because the factor is linear in the zoom the plate keeps matching the icons
  // exactly — one curve moves both, instead of the icons' CSS transition racing
  // the native plate's own faster ease.
  let zoomAmount = 0; // current envelope value
  let zoomTarget = 0; // 1 while hovering, 0 once the pointer is gone
  let zoomFrom = 0; // envelope when the current ramp started
  let zoomStart = 0; // performance.now() of that moment
  // Quadratic, not cubic, on the way in: cubic's long tail plus the CSS transition's
  // own tail reads as the zoom creeping to a stop.
  const easeOutQuad = (t) => 1 - (1 - t) ** 2;
  const smoothstep = (t) => t * t * (3 - 2 * t);
  // The exit used smoothstep, which is flat at both ends: it spends its first ~15ms of a
  // 150ms ramp moving under 3%, so the shrink reads as starting late — the "lagging
  // shrink". easeOutQuad leaves immediately and decelerates in, mirroring the entry, so
  // both directions now have the same shape. `__zoomRamp({ outCurve: 'smooth' })` puts
  // the old one back for comparison.
  // linear is the "no character" reference: constant velocity, so any springiness you
  // still feel against it is coming from somewhere other than the ramp's shape.
  const ZOOM_CURVES = { quad: easeOutQuad, smooth: smoothstep, linear: (t) => t };
  let ZOOM_IN_CURVE = 'quad';
  let ZOOM_OUT_CURVE = 'quad';
  function setZoomTarget(target) {
    if (zoomTarget === target) return;
    hlog(`ramp ${zoomAmount.toFixed(3)} -> ${target}`);
    // Opening from rest: start centred on the pointer. Without this the row would zoom
    // up at wherever the cursor last was and slide over. A reversal mid-ramp keeps its
    // chase, which is what makes leave-then-return continuous.
    if (target === 1 && zoomAmount === 0) seedCursor(cursorX); // open under the pointer
    zoomFrom = zoomAmount;
    // A reveal handoff can reach this callback between frame-clock turns. Do
    // not let time spent waiting for the first rAF count as invisible zoom
    // progress, or that first presented frame can jump straight to the peak.
    zoomStart = target === 1 && zoomAmount === 0 && ZOOM_IN_MS > 0 ? 0 : performance.now();
    zoomTarget = target;
    if (target === 0) armZoomWatchdog();
    else if (zoomWatchdog) clearTimeout(zoomWatchdog), (zoomWatchdog = 0);
    scheduleRecompute();
  }
  // Advance the envelope on the frame clock (not per-frame steps) so it lands in the
  // same wall time on a 60Hz and a 120Hz panel. Ease-out on the way in keeps the
  // response immediate; smoothstep on the way out leaves no visible stop.
  // The ramp as a function of wall time, so the plate can be handed a value from
  // slightly in the future (see PLATE_LEAD_MS).
  function zoomAmountAt(at) {
    if (zoomAmount === zoomTarget) return zoomTarget;
    const rising = zoomTarget > zoomFrom;
    const duration = rising ? ZOOM_IN_MS : ZOOM_OUT_MS;
    if (duration <= 0) return zoomTarget;
    const t = Math.min(1, Math.max(0, (at - zoomStart) / duration));
    const ease = ZOOM_CURVES[rising ? ZOOM_IN_CURVE : ZOOM_OUT_CURVE] ?? easeOutQuad;
    return zoomFrom + (zoomTarget - zoomFrom) * ease(t);
  }
  function advanceZoom() {
    if (zoomAmount === zoomTarget) return;
    if (zoomStart === 0) {
      zoomStart = performance.now();
      return;
    }
    zoomAmount = zoomAmountAt(performance.now());
  }
  function cancelZoomRamp() {
    zoomAmount = 0;
    zoomTarget = 0;
    zoomFrom = 0;
    zoomStart = 0;
    if (zoomWatchdog) clearTimeout(zoomWatchdog), (zoomWatchdog = 0);
  }
  // The ease-out is driven by rAF, and a surface the compositor isn't presenting gets
  // no frames at all (measured: 0 rAF ticks while unmapped, timers still firing). The
  // teardown runs at the END of that ramp, so without a timer the row could sit
  // half-magnified with the plate and input region stuck mid-ease. Timers survive, so
  // this closes the gap; it is insurance, not the ZPR-29 bug (frames were healthy there).
  let zoomWatchdog = 0;
  function armZoomWatchdog() {
    if (zoomWatchdog) clearTimeout(zoomWatchdog);
    zoomWatchdog = window.setTimeout(() => {
      zoomWatchdog = 0;
      if (zoomTarget === 0 && zoomAmount !== 0 && !hoverInside) {
        hlog(`watchdog finished a starved ease-out at ${zoomAmount.toFixed(3)}`);
        resetZoomState();
      }
    }, ZOOM_OUT_MS + 250);
  }
  // ZPR-29 diagnosis: armed by the host when SURFBOARD_HOVER_DEBUG=1 (it also routes
  // console output to its stdout), so these lines interleave with the GTK crossings it
  // logs itself. Answers the three questions in one stream: did the DOM see the leave
  // GDK saw, did the ease-out get frames, and where did the envelope stop.
  let hoverDebug = false;
  let hoverDebugFrames = 0;
  let lastOutsideMoveLog = 0;
  let lastDomMove = 0; // when the page last got a mousemove it acted on
  const hlog = (message) => {
    if (hoverDebug) console.log(`[hover js] ${message}`);
  };
  const hoverState = () =>
    `amount=${zoomAmount.toFixed(3)} target=${zoomTarget} inside=${hoverInside} active=${hoverActive} tip=${tooltipVisible}`;
  function startHoverDebug() {
    // An independent rAF counter. A run of zeroes means animation callbacks stopped;
    // it does not by itself distinguish WebKit throttling from compositor scheduling.
    const tick = () => {
      hoverDebugFrames++;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    let seen = 0;
    let stalled = 0;
    window.setInterval(() => {
      const frames = hoverDebugFrames - seen;
      seen = hoverDebugFrames;
      if (zoomAmount === 0 && zoomTarget === 0) {
        stalled = 0;
        return; // at rest: nothing to watch
      }
      stalled = frames === 0 ? stalled + 1 : 0;
      // domMoveAgo shows whether DOM pointer updates also stopped while the row remained
      // off rest. It is a correlation aid, not proof of which process caused the gap.
      const moveAge = lastDomMove ? Math.round(performance.now() - lastDomMove) : -1;
      hlog(
        `${hoverState()} frames/250ms=${frames} domMoveAgo=${moveAge}ms cursorX=${Math.round(cursorX)}` +
          `${stalled ? ` STALLED x${stalled}` : ''}`,
      );
    }, 250);
  }
  // --- reveal profiler: the stutter on the first frames after a long hide ---------
  // Armed by the host under SURFBOARD_REVEAL_DEBUG=1 (which also routes console output
  // to its stdout). Each hide -> reveal cycle records the frame timeline that follows
  // the reveal: rAF `dt` shows delayed animation callbacks, while `recompute` records
  // only the synchronous dock-zoom handler cost. Neither metric identifies the paint,
  // GPU, compositor, or presentation stage by itself. `hidden=` stamps how long the
  // dock was off screen, because the symptom is time-dependent.
  let revealDebug = false;
  let hiddenSince = 0;
  let revealRun = null;
  const REVEAL_RECORD_MS = 2500;
  function startRevealRecord(hiddenMs) {
    if (revealRun) revealRun.done = true;
    const run = {
      dts: [],
      rc: [],
      tim: [],
      t0: performance.now(),
      first: 0,
      last: 0,
      hiddenMs,
      done: false,
    };
    revealRun = run;
    // A 0ms timer chain runs beside rAF. Large timer gaps mean the web-process main
    // thread was unavailable; rAF can still be delayed for other reasons when timers
    // continue. This comparison narrows the search but does not identify a subsystem.
    let timerLast = performance.now();
    const timerTick = () => {
      if (run.done) return;
      const now = performance.now();
      run.tim.push(now - timerLast);
      timerLast = now;
      setTimeout(timerTick, 0);
    };
    setTimeout(timerTick, 0);
    const tick = (ts) => {
      if (run.done || revealRun !== run) return;
      if (run.last) run.dts.push(ts - run.last);
      else run.first = performance.now() - run.t0;
      run.last = ts;
      if (performance.now() - run.t0 < REVEAL_RECORD_MS) {
        requestAnimationFrame(tick);
      } else {
        run.done = true;
        revealRun = null;
        reportRevealRun(run);
      }
    };
    requestAnimationFrame(tick);
  }
  function recomputeTimed() {
    const t0 = performance.now();
    recompute();
    if (revealRun) revealRun.rc.push(performance.now() - t0);
  }
  function reportRevealRun(run) {
    const one = (v) => (v ?? 0).toFixed(1);
    const pct = (sorted, p) =>
      sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))] : 0;
    const dts = run.dts;
    const sorted = [...dts].sort((a, b) => a - b);
    const rc = [...run.rc].sort((a, b) => a - b);
    const tim = [...run.tim].sort((a, b) => a - b);
    // Same window, three ages: the slide itself, the first scrub, and settled.
    const bucket = (from, to) => {
      const slice = [];
      let t = 0;
      for (const dt of dts) {
        t += dt;
        if (t >= from && t < to) slice.push(dt);
      }
      slice.sort((a, b) => a - b);
      return `${from}-${to} p50=${one(pct(slice, 0.5))} max=${one(slice.at(-1))} n=${slice.length}`;
    };
    console.log(
      `[reveal] hidden=${(run.hiddenMs / 1000).toFixed(1)}s firstFrame=${one(run.first)}ms frames=${dts.length} ` +
        `dt p50=${one(pct(sorted, 0.5))} p95=${one(pct(sorted, 0.95))} max=${one(sorted.at(-1))} ` +
        `slow>12=${dts.filter((d) => d > 12).length} slow>20=${dts.filter((d) => d > 20).length} ` +
        `rc n=${rc.length} p50=${one(pct(rc, 0.5))} max=${one(rc.at(-1))} ` +
        `timer p50=${one(pct(tim, 0.5))} p95=${one(pct(tim, 0.95))} max=${one(tim.at(-1))} | ` +
        `${bucket(0, 300)} | ${bucket(300, 1200)} | ${bucket(1200, REVEAL_RECORD_MS)}`,
    );
    // Worst frames WITH their offset from the reveal: separates a hitch in the slide
    // itself from one that lands mid-scrub, seconds later.
    let at = 0;
    const stamped = dts.map((d) => ({ d, at: (at += d) }));
    const worst = stamped
      .sort((a, b) => b.d - a.d)
      .slice(0, 6)
      .map((f) => `${Math.round(f.d)}@${Math.round(f.at)}ms`)
      .join(' ');
    console.log(`[reveal] worst=${worst}`);
    console.log(`[reveal] dts=${dts.slice(0, 40).map((d) => Math.round(d)).join(',')}`);
  }
  window.__revealProfile = () => startRevealRecord(0);
  // dev: dial the motion by eye, e.g. __zoomRamp({ out: 400 }) or { scrub: 0 } to pin
  // the row rigidly to the pointer. Milliseconds.
  window.__zoomRamp = (patch = {}) => {
    if (Number.isFinite(Number(patch.in))) ZOOM_IN_MS = Math.max(0, Math.round(Number(patch.in)));
    if (Number.isFinite(Number(patch.out))) ZOOM_OUT_MS = Math.max(0, Math.round(Number(patch.out)));
    if (Number.isFinite(Number(patch.scrub)))
      CURSOR_SMOOTH_MS = Math.max(0, Math.round(Number(patch.scrub)));
    if (Number.isFinite(Number(patch.lead)))
      PLATE_LEAD_MS = Math.max(0, Math.round(Number(patch.lead)));
    if (patch.inCurve in ZOOM_CURVES) ZOOM_IN_CURVE = patch.inCurve;
    if (patch.outCurve in ZOOM_CURVES) ZOOM_OUT_CURVE = patch.outCurve;
    if (patch.curve in ZOOM_CURVES) ZOOM_IN_CURVE = ZOOM_OUT_CURVE = patch.curve;
    if (Number.isFinite(Number(patch.both))) {
      ZOOM_IN_MS = ZOOM_OUT_MS = Math.max(0, Math.round(Number(patch.both)));
    }
    return {
      in: ZOOM_IN_MS,
      out: ZOOM_OUT_MS,
      scrub: CURSOR_SMOOTH_MS,
      lead: PLATE_LEAD_MS,
      inCurve: ZOOM_IN_CURVE,
      outCurve: ZOOM_OUT_CURVE,
    };
  };
  function suppressStartupHover(e = null) {
    if (e) seedCursor(e.clientX);
    if (hoverIntentTimer) {
      clearTimeout(hoverIntentTimer);
      hoverIntentTimer = 0;
    }
    hoverInside = false;
    hoverActive = false;
    if (raf) cancelAnimationFrame(raf), (raf = 0);
    tooltipVisible = false;
    scales = [];
    cancelZoomRamp();
    noteThumbHover(null);
  }
  function acceptHostPointerSeed(x, y) {
    const point = { clientX: x, clientY: y };
    hostPointerInside = true;
    hostCrossingsSeen = true;
    hlog(`host enter ${x},${y} — ${hoverState()}`);
    if (!startupDone) {
      pendingStartupPointer = point;
      suppressStartupHover(point);
      return;
    }
    magnify(point);
  }
  function magnify(e) {
    if (profiling) return; // __magProfile owns the cursor for the length of a sweep
    if (!startupDone) {
      suppressStartupHover(e);
      return;
    }
    if (dragKey || dropActive || dropSettling) return; // frozen while drag/ext-drop
    // A move the host has already ruled out of the dock. This is not a stale event:
    // under a pointer grab (a context menu is one) the compositor keeps feeding this
    // surface motion from wherever the pointer went, and `.dock`'s box is the whole
    // window while the dock silhouette is only the plate — so travel beside the plate
    // still lands here and would re-magnify a row the host just eased out. The host
    // re-seeds the moment the pointer is back inside the silhouette, so nothing here
    // has to guess when that happens. Only trusted once the host has actually spoken:
    // a harness that drives the page without one (the headless repro) keeps the DOM path.
    if (hostCrossingsSeen && !hostPointerInside) {
      if (hoverDebug && performance.now() - lastOutsideMoveLog > 250) {
        lastOutsideMoveLog = performance.now();
        hlog(`dom move ignored, host says outside — ${leaveCoords(e)} — ${hoverState()}`);
      }
      return;
    }
    if (hoverDebug) lastDomMove = performance.now();
    cursorX = e.clientX;
    hoverInside = true;
    if (!hoverActive) {
      scheduleHoverIntent();
      return;
    }
    setZoomTarget(1); // re-entering mid-ramp-out reverses it from where it got to
    scheduleRecompute();
  }
  function scheduleHoverIntent() {
    if (hoverIntentTimer || hoverActive) return;
    hoverIntentTimer = window.setTimeout(() => {
      hoverIntentTimer = 0;
      if (!startupDone || !hoverInside || dragKey != null || dropActive || dropSettling || displayTiles.length === 0) return;
      hoverActive = true;
      setZoomTarget(1);
      scheduleRecompute();
    }, HOVER_INTENT_MS);
  }
  function scheduleRecompute() {
    cancelIconRefine();
    if (!raf) raf = requestAnimationFrame(revealRun ? recomputeTimed : recompute);
  }
  // Immediate teardown, no ramp: drag/edit/hide paths that must freeze the row now,
  // and the tail of an eased leave (where the envelope is already 0).
  /// Stop every live zoom input and loop WITHOUT touching the pose: scales and
  /// the last streamed plate width hold. The streamed hide uses this to carry
  /// the visible pose off screen as-is — clearing the pose at hide start
  /// snapped icons and plate to rest one frame before the slide while tile
  /// positions still eased 110ms, i.e. rest-size icons at zoom spacing (the
  /// dodge glitch). slideFrame normalizes the pose once the dock is off screen.
  function stopZoomActivity() {
    cancelIconRefine();
    if (hoverIntentTimer) {
      clearTimeout(hoverIntentTimer);
      hoverIntentTimer = 0;
    }
    hoverInside = false;
    hoverActive = false;
    if (raf) cancelAnimationFrame(raf), (raf = 0);
    tooltipVisible = false;
    // pointer left the dock: the popup (if any) survives on the corridor grace
    // timer — the helper's hover events keep it alive if the pointer lands on it
    noteThumbHover(null);
  }
  function resetZoomState() {
    hlog(`teardown — ${hoverState()}`);
    stopZoomActivity();
    scales = [];
    cancelZoomRamp();
    sendPlateW(restingPlateW);
    sendDragAwareInput();
  }
  // `snap` (default: whatever the envelope is doing) tells the plate to take this width
  // as-is instead of easing to it. Its ease is for step changes — a pin landing, a
  // preset switch; over the per-frame magnification stream it is a second filter, and
  // since the icons' own transition is now off while magnifying, an eased plate would
  // be the one lagging. One curve, one clock, both surfaces.
  function sendPlateW(w, snap = magnifying) {
    const iw = Math.max(1, Math.round(w));
    const ih = Math.max(1, Math.round(PLATE_H));
    if (iw === lastPlateW && ih === lastPlateH) return;
    lastPlateW = iw;
    lastPlateH = ih;
    toRust({ type: 'plate', w: iw, h: ih, snap });
  }
  // Restrict the icon window's clickable region to the dock silhouette so the
  // transparent margins fall through. Quantized + deduped to avoid churn.
  function sendInput(w, h) {
    // Ceil, never round: the region must not sit inside the visible pill, or it clips
    // a column of clickable plate and a strip of magnification off each edge.
    const iw = Math.max(1, Math.ceil(w));
    const ih = Math.max(1, Math.round(h));
    if (debug) ((dbgInputW = iw), (dbgInputH = ih));
    const key = `${iw}:${ih}`;
    if (key === lastInputKey) return;
    lastInputKey = key;
    toRust({ type: 'input', w: iw, h: ih });
  }
  // Tell the host each window's RESTING dock-icon rect (anchor-surface coords: x ==
  // screen x since the anchor is full-width; y measured from its top) so KWin
  // animates minimize/restore toward our icon via set_minimized_geometry. Deduped;
  // skipped mid-drag (positions are shuffling — resent on drop).
  let lastMinGeomKey = '';
  function sendMinGeom() {
    if (dragKey != null) return;
    const n = displayTiles.length;
    const { centers } = restRow(displayTiles);
    const y = ANCHOR_H - bottomFill - PAD_BOTTOM - BASE;
    const rects = [];
    for (let i = 0; i < n; i++) {
      const g = displayTiles[i];
      const cx = window.innerWidth / 2 + centers[i];
      for (const window of g.windows) {
        rects.push({ uuid: window.uuid, x: Math.round(cx - BASE / 2), y, w: BASE, h: BASE });
      }
    }
    const key = JSON.stringify(rects);
    if (key === lastMinGeomKey) return;
    lastMinGeomKey = key;
    toRust({ type: 'mingeom', rects });
  }
  function recompute() {
    raf = 0;
    if (!startupDone) {
      suppressStartupHover();
      return;
    }
    if (dragKey != null || dragFalling || dragCommitting || dropActive || dropSettling) {
      tooltipVisible = false;
      scales = [];
      cancelZoomRamp();
      return;
    }
    advanceZoom();
    applyHoverForTiles(displayTiles, rowLayout);
    if (zoomAmount === zoomTarget && zoomTarget === 0 && !hoverInside) {
      resetZoomState(); // ramp reached rest: hand the row back to its resting state
    } else if (zoomAmount !== zoomTarget || shapesSettling) {
      // the envelope OR the per-icon shapes keep moving without further pointer input
      scheduleRecompute();
    } else if (zoomTarget === 1) {
      // magnified and fully settled: the cursor is parked. Exact-size rasters
      // for the held pose (see refineIconRasters).
      scheduleIconRefine();
    }
  }
  function applyHoverForTiles(nextTiles, layout = restRow(nextTiles)) {
    const center = window.innerWidth / 2;
    const n = nextTiles.length;
    if (n === 0) {
      scales = [];
      thumbVisualCenterOffsets = new Map();
      setTooltipForTiles(nextTiles, -1);
      sendPlateW(2 * PADX);
      sendInput(2 * PADX, INPUT_REST_H);
      return;
    }

    const { bw, centers: restCenters, total: rest } = layout;
    const zoomable = Array.from({ length: n }, (_, i) => !isSeparator(nextTiles[i]));
    const shapeTarget = Array.from({ length: n }, (_, i) =>
      zoomable[i] ? hoverShapeForRestCenter(restCenters[i]) : 0,
    );
    shapesSettling = advanceShapes(shapeTarget);
    const s = Array.from({ length: n }, (_, i) => 1 + BUMP * zoomAmount * renderShape[i]);
    const widths = s.map((scale, i) => bw[i] * scale);
    const total = widths.reduce((a, v) => a + v, 0) + Math.max(0, n - 1) * GAP;
    // The plate is the sum of the icons' own rendered widths, plus padding — the same
    // numbers, not a parallel formula, so it cannot drift from them by construction (the
    // analytic mass this used to call is equal to sum(shape) anyway, verified numerically;
    // going through the rendered values means the SMOOTHED shapes are what the plate
    // sees too). Still smooth in the cursor: cell-averaged shapes sum to the integral.
    const shapeMass = renderShape.reduce((a, v) => a + v, 0);
    const envelope = total + 2 * PADX;
    // The plate is a different process: JS -> host -> pipe -> its main loop -> its frame
    // clock -> a commit the compositor then presents. That transport is a couple of
    // frames, and during a ramp a couple of frames of width is enough for the outermost
    // icons to reach the pill's edge — which is exactly what the plate "lagging the
    // magnification" looks like. So hand it the envelope evaluated slightly AHEAD, from
    // the same analytic curve. Max, not replace: leading applies while expanding, and on
    // the way out the plate holds the icon-accurate width rather than closing in on
    // icons that have not shrunk yet.
    // The first post-enter frame deliberately establishes the shared resting
    // state. Do not pre-roll only the plate on that frame; transport lead
    // begins once the icon envelope has made its first non-zero step.
    const plateAmount =
      zoomAmount === 0 && zoomTarget === 1
        ? 0
        : Math.max(zoomAmount, zoomAmountAt(performance.now() + PLATE_LEAD_MS));
    const plateEnvelope = Math.max(rest + BASE * BUMP * plateAmount * shapeMass + 2 * PADX, envelope);
    const dockLeft = center - (rest + 2 * PADX) / 2;
    let nearest = -1;
    let nearestDistance = Infinity;
    let nearestX = 0;
    const nextVisualCenterOffsets = new Map();
    let x = -total / 2;
    for (let i = 0; i < n; i++) {
      const visualCenter = center + x + widths[i] / 2;
      nextVisualCenterOffsets.set(keyOf(nextTiles[i]), visualCenter - center);
      if (!isSeparator(nextTiles[i])) {
        // RAW cursor, not the smoothed one: which icon you are pointing at is a
        // decision, not a motion. Routing it through the same filter as the geometry is
        // what made a smoothed cursor read as input lag — the tooltip's name and the
        // popup's target arrived late, which the eye reads as the system responding
        // late, while a trailing icon just reads as weight. The old CSS transition got
        // this right by accident: it lagged the rendered transforms and nothing else.
        const distance = Math.abs(cursorX - visualCenter); // separators get no tooltip
        if (distance < nearestDistance) {
          nearest = i;
          nearestDistance = distance;
          nearestX = visualCenter - dockLeft;
        }
      }
      x += widths[i] + GAP;
    }
    thumbVisualCenterOffsets = nextVisualCenterOffsets;
    scales = s;
    syncThumbArrowAnchor();
    syncMenuArrowAnchor();
    syncStackAnchor();
    setTooltipForTiles(nextTiles, nearest, nearestX);
    noteThumbHover(nearest >= 0 ? nextTiles[nearest] : null);
    sendPlateW(plateEnvelope);
    sendInput(envelope, INPUT_HOVER_H); // zoom envelope while hovering, to the edge
  }
  // ZPR-29: the zoom factor is the falloff kernel averaged over the icon's pitch-wide
  // cell, not sampled at its centre. Cells tile the row, so every cumulative width sum
  // below (icon positions, row total, plate width) telescopes into one integral and is
  // smooth in the cursor. Point-sampling made those sums ripple ~5px per icon at the
  // tile pitch — the icon jitter and the plate pumping were the same defect. The cell
  // average is renormalized, so an icon under the cursor still reaches max_zoom.
  // The cursor-distance term alone, 0..1, WITHOUT the envelope. Splitting it out is what
  // lets the smoothing sit on the shape while zoomAmount stays exact.
  function hoverShapeForRestCenter(rowCenter) {
    const restingCenter = window.innerWidth / 2 + rowCenter;
    return cellZoomFalloff(cursorX - restingCenter, RADIUS, BASE + GAP);
  }
  function setTooltip(index, x = 0) {
    setTooltipForTiles(displayTiles, index, x);
  }
  function setTooltipForTiles(nextTiles, index, x = 0) {
    // the popup carries per-window titles; the name tooltip stays out of its way.
    // !hoverInside covers the ease-out: the pointer is already gone but the hover math
    // still runs a few frames to shrink the row, and it must not re-show the tooltip
    // resetZoom just hid (that flickered the native surface hide/show/hide).
    if (thumbs || !startupDone || !hoverInside || index < 0 || !nextTiles[index]) {
      tooltipVisible = false;
      return;
    }

    const g = nextTiles[index];
    tooltipName = g?.name ?? '';
    tooltipX = x;
    tooltipVisible = Boolean(tooltipName);
  }
  // The pointer left the dock. Ease the magnification out and let recompute do the
  // teardown at the end; hoverActive stays on meanwhile so a quick re-entry reverses
  // the ramp from where it got to rather than snapping back up from rest.
  // Two sources say so. `.dock` is full-window WIDE but only envelope-tall, so its DOM
  // mouseleave fires on the way up out of the row — the boundary the user actually
  // sees — while the host's silhouette covers both axes and beats WebKit to it.
  // What the HOST last said about the pointer: its GDK crossings, plus the silhouette
  // test it runs on raw motion for the case where a grab holds pointer focus here and
  // the crossing is seconds late (main.rs pointer_motion). Starts false, and is only
  // allowed to veto the DOM path once the host has actually spoken, so a page driven
  // without one (the headless repro) still hovers off DOM events alone.
  let hostPointerInside = false;
  let hostCrossingsSeen = false;
  // Debug: where the pointer was when WebKit dispatched the event, and how old the
  // event is (its own timestamp vs now) — a WebKit flush of held events reads as old,
  // a live one as ~0ms.
  const leaveCoords = (e) =>
    e
      ? `at=${Math.round(e.clientX)},${Math.round(e.clientY)} viewport=${window.innerWidth}x${window.innerHeight}` +
        ` age=${Number.isFinite(e.timeStamp) ? (performance.now() - e.timeStamp).toFixed(0) : 'n/a'}ms`
      : 'at=n/a';
  // The DOM leave, kept as a fallback but no longer trusted over the host: it can be
  // delivered so late that the pointer is already back on the dock, which used to
  // ease the row out and straight back in (a visible hiccup on re-entry).
  function onDockMouseLeave(e) {
    if (hostPointerInside) {
      hlog(`dom mouseleave ignored, host says inside — ${leaveCoords(e)} — ${hoverState()}`);
      return;
    }
    hlog(`dom mouseleave accepted — ${leaveCoords(e)} — ${hoverState()}`);
    resetZoom();
  }
  function resetZoom() {
    if (profiling) return; // a leave mid-sweep would retarget the pinned envelope
    hlog(`leave — ${hoverState()}`);
    if (hoverIntentTimer) {
      clearTimeout(hoverIntentTimer);
      hoverIntentTimer = 0;
    }
    hoverInside = false;
    tooltipVisible = false;
    noteThumbHover(null); // popup lives on its corridor grace timer, as before
    if (!hoverActive || zoomAmount === 0 || ZOOM_OUT_MS <= 0) {
      resetZoomState(); // nothing to ease away
      return;
    }
    setZoomTarget(0);
  }

  // --- dev: magnification frame profiler --------------------------------------
  // A synthetic cursor sweep across the dock that drives the REAL magnify path
  // (recompute -> scales -> Svelte flush -> eventual rendering) and measures rAF
  // callback cadence. A long rAF interval is evidence of delayed visual work, but it
  // does not prove which presentation slot or rendering stage was responsible.
  // `recompute` self-time covers only the synchronous handler; a small value rules out
  // that function as the direct long task, not all JavaScript or layout work.
  // Isolation knobs:
  //   __magProfile()                 full path (IPC on)
  //   __magProfile({ ipc:false })    webview render only (plate/input/tooltip muted)
  //   __iconShadow(false)            drop the drop-shadow filter, then re-run
  // Run from the icon-webview inspector console (right-click a gap -> Inspect). The
  // console has no top-level await, so chain it: __magProfile().then(console.log) —
  // `await __magProfile(...)` there parses `await` as an identifier and throws.
  // Returns a Promise that resolves with the stats object once the 2s sweep finishes.
  function magProfile({ durationMs = 2000, passes = 4, ipc = true, label = '' } = {}) {
    return new Promise((resolve) => {
      if (!startupDone || displayTiles.length === 0) {
        console.warn('[magprofile] dock not ready (need startupDone + tiles)');
        resolve(null);
        return;
      }
      if (raf) cancelAnimationFrame(raf), (raf = 0);
      const center = window.innerWidth / 2;
      const span = Math.max(2 * RADIUS, restingPlateW * 0.92);
      const prev = { hoverActive, hoverInside };
      // Real pointer traffic has to stay out of the sweep: a stray mousemove would
      // overwrite the synthetic cursorX, and a leave (host or DOM) would retarget the
      // envelope to 0 mid-measurement. Both paths check this flag.
      profiling = true;
      hoverInside = true;
      hoverActive = true;
      // Pin the envelope at full zoom for the sweep. The scale is
      // 1 + BUMP * zoomAmount * falloff, and advanceZoom() is a no-op once amount ==
      // target — so a profile that only set hoverInside/hoverActive swept at zero
      // magnification: scales all 1, plate width constant, nothing but the tooltip
      // moving. Equal values also keep the ramp out of the measurement, which is the
      // point: this profiles the magnified steady state, not the ease.
      zoomFrom = 1;
      zoomAmount = 1;
      zoomTarget = 1;
      bridgeMuted = !ipc;

      const dts = [];
      const rcs = [];
      const pushesBefore = { ...pushCounts };
      let start = null;
      let last = null;

      const step = (now) => {
        if (start == null) {
          start = now;
          last = now;
          requestAnimationFrame(step);
          return;
        }
        dts.push(now - last);
        last = now;
        const p = (now - start) / durationMs;
        const ph = (p * passes) % 1; // 0..1 within each out-and-back pass
        const tri = 1 - Math.abs(ph * 2 - 1); // triangle sweep 0 -> 1 -> 0
        cursorX = center - span / 2 + tri * span;
        const t0 = performance.now();
        recompute(); // drive the real path; sets scales -> Svelte flush -> layout
        rcs.push(performance.now() - t0);
        if (now - start < durationMs) {
          requestAnimationFrame(step);
        } else {
          bridgeMuted = false;
          profiling = false;
          hoverActive = prev.hoverActive;
          hoverInside = prev.hoverInside;
          resetZoomState();
          resolve(
            magProfileReport(
              label || (ipc ? 'full' : 'render-only'),
              dts,
              rcs,
              pushesBefore,
            ),
          );
        }
      };
      requestAnimationFrame(step);
    });
  }

  function magProfileReport(label, dts, rcs, before = {}) {
    const f = dts.slice(1); // drop the warmup interval
    if (!f.length) return null;
    const sorted = [...f].sort((a, b) => a - b);
    const rcSorted = [...rcs].sort((a, b) => a - b);
    const pct = (arr, p) => arr[Math.min(arr.length - 1, Math.floor(p * arr.length))];
    const mean = (arr) => arr.reduce((a, b) => a + b, 0) / arr.length;
    const dropped = f.filter((d) => d > 12.5).length; // missed a 120Hz slot
    const pushes = {};
    for (const [type, count] of Object.entries(pushCounts)) {
      const delta = count - (before[type] ?? 0);
      if (delta > 0) pushes[type] = delta;
    }
    const stats = {
      label,
      frames: f.length,
      avgFps: +(1000 / mean(f)).toFixed(1),
      p50: +pct(sorted, 0.5).toFixed(2),
      p95: +pct(sorted, 0.95).toFixed(2),
      p99: +pct(sorted, 0.99).toFixed(2),
      max: +sorted[sorted.length - 1].toFixed(2),
      'dropped%': +((100 * dropped) / f.length).toFixed(1),
      rcP50: +pct(rcSorted, 0.5).toFixed(3),
      rcMax: +rcSorted[rcSorted.length - 1].toFixed(3),
      shadow: iconShadow.enabled,
      // Host pushes over the sweep, per channel and per frame: which surface stream
      // is actually churning, without having to mute them one at a time. The plate and
      // input widths are flat through the row interior (the cell-averaged envelope is
      // constant there), so anything near 1.0/frame stands out.
      platePush: pushes.plate ?? 0,
      inputPush: pushes.input ?? 0,
      tooltipPush: pushes.tooltip ?? 0,
      'tooltipPush/frame': +((pushes.tooltip ?? 0) / f.length).toFixed(2),
    };
    console.log(`%c[magprofile] ${label}`, 'font-weight:bold', stats);
    return stats;
  }
  window.__magProfile = magProfile;

  // dev: the magnify path's cost breakdown, run as a matrix instead of by hand.
  // IPC off mutes the plate/input/tooltip pushes (webview render only); shadow off
  // drops the icons' drop-shadow filter. Comparing the four corners separates the
  // per-frame surface traffic from the raster/composite cost.
  //
  // Two things this handles that hand-running does not. Sweeps contaminate the next
  // one — a profile started right after another reports inflated p99/max — so each
  // gets a quiet gap. And run order shows up in the numbers, so the conditions rotate
  // between repeats and the summary is a MEDIAN across them: drift lands on every
  // condition instead of on whichever went last.
  //   __magMatrix().then(console.table)     // ~6.5min at the defaults
  //   __magMatrix({ repeats: 1, cooldownMs: 15000 })  // a quick look, noisier
  // Leave the pointer off the dock for the duration; the sweep ignores real pointer
  // events (see `profiling`), but the dock still reacts to enter/leave around them.
  async function magMatrix({ repeats = 3, cooldownMs = 30000, durationMs = 2000 } = {}) {
    const conditions = [
      { key: 'full', ipc: true, shadow: true },
      { key: 'no-ipc', ipc: false, shadow: true },
      { key: 'no-shadow', ipc: true, shadow: false },
      { key: 'neither', ipc: false, shadow: false },
    ];
    const restoreShadow = iconShadow.enabled;
    const runs = [];
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const total = repeats * conditions.length;
    const eta = Math.round((total * (durationMs + cooldownMs)) / 1000);
    console.log(`[magmatrix] ${total} sweeps, ~${eta}s. Keep the pointer off the dock.`);

    let done = 0;
    for (let r = 0; r < repeats; r++) {
      // rotate the order each repeat so no condition always follows the same one
      const order = conditions.slice(r % conditions.length).concat(conditions.slice(0, r % conditions.length));
      for (const c of order) {
        window.__iconShadow(c.shadow);
        await tick();
        await sleep(500); // the shadow toggle round-trips through the host settings
        const stats = await magProfile({ durationMs, ipc: c.ipc, label: `${c.key}#${r + 1}` });
        if (stats) runs.push({ ...stats, key: c.key });
        done++;
        if (done < total) {
          console.log(`[magmatrix] ${done}/${total} done, cooling down ${cooldownMs}ms`);
          await sleep(cooldownMs);
        }
      }
    }

    window.__iconShadow(restoreShadow);
    const median = (values) => {
      const s = [...values].sort((a, b) => a - b);
      return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
    };
    const summary = conditions.map((c) => {
      const rs = runs.filter((run) => run.key === c.key);
      const pick = (field) => (rs.length ? +median(rs.map((run) => run[field])).toFixed(2) : null);
      return {
        condition: c.key,
        runs: rs.length,
        avgFps: pick('avgFps'),
        p50: pick('p50'),
        p95: pick('p95'),
        p99: pick('p99'),
        max: pick('max'),
        'dropped%': pick('dropped%'),
        rcP50: pick('rcP50'),
        platePush: pick('platePush'),
        inputPush: pick('inputPush'),
        tooltipPush: pick('tooltipPush'),
      };
    });
    console.table(summary);
    return { summary, runs };
  }
  window.__magMatrix = magMatrix;

  function sendTooltipPlateHidden() {
    if (lastTooltipPlateKey === '0') return;
    lastTooltipPlateKey = '0';
    toRust({ type: 'tooltip', visible: false, cx: 0, w: 1, h: 1, bottom: 0, name: '' });
  }

  function sendTooltipPlate() {
    if (!startupDone || !tooltipVisible || !tooltipName || !dockEl || !tooltipEl) {
      sendTooltipPlateHidden();
      return;
    }

    // tooltipX is the icon centre relative to the (logical) pill left; the pill is
    // centred on screen, so its offset from screen centre is tooltipX - pillW/2.
    // Keyed off the pill — NOT dockEl's box — since #app no longer centres the dock
    // (the row is placed by transform), so dockEl.left no longer tracks the icons.
    // + ttNudge: small correction for the tooltip's horizontal centering. The cx math
    // is symmetric, but the tooltip is an independent layer-shell surface positioned by
    // an integer logical margin while the icon/plate surfaces are compositor-centered,
    // so fractional scaling can round them a couple px apart (ZPR-27). Calibrated by eye
    // via window.__ttNudge; TOOLTIP_CX_NUDGE holds the baked-in default.
    const cx = Math.round(tooltipX - restingPlateW / 2) + ttNudge;
    const w = Math.min(TOOLTIP_MAX_W, Math.max(1, Math.ceil(tooltipEl.offsetWidth + TOOLTIP_WIDTH_FUDGE)));
    const h = Math.max(1, Math.ceil(tooltipEl.offsetHeight));
    const bottom = TOOLTIP_ANCHOR_BOTTOM;
    if (tooltipOverlapsSpan(cx, w, stackZone) || tooltipObstructed(cx, w, menuZone)) {
      sendTooltipPlateHidden();
      return;
    }
    const key = `1:${cx}:${w}:${h}:${bottom}:${tooltipName}`;
    if (key === lastTooltipPlateKey) return;

    lastTooltipPlateKey = key;
    toRust({ type: 'tooltip', visible: true, cx, w, h, bottom, name: tooltipName });
  }
  // dev: dial the tooltip horizontal centering by eye, then bake the value into
  // TOOLTIP_CX_NUDGE. e.g. __ttNudge(-2) nudges it 2px left.
  let ttNudge = TOOLTIP_CX_NUDGE;
  window.__ttNudge = (v = 0) => {
    ttNudge = Math.round(v);
    lastTooltipPlateKey = '';
    scheduleTooltipPlate();
    return ttNudge;
  };
  window.__dockDebug = (on = true) => (debug = Boolean(on));

  function scheduleTooltipPlate() {
    if (tooltipPlateRaf) return;
    tooltipPlateRaf = requestAnimationFrame(async () => {
      tooltipPlateRaf = 0;
      await tick();
      sendTooltipPlate();
    });
  }

  $effect(() => {
    tooltipVisible;
    tooltipName;
    tooltipX;
    stackZone;
    menuZone;
    surfaceSettings.tooltip.padding_x;
    surfaceSettings.tooltip.padding_y;
    scheduleTooltipPlate();
  });

  function setKeyFlag(map, key, value) {
    if (!key) return map;
    if (value) return map[key] ? map : { ...map, [key]: true };
    if (!map[key]) return map;
    const next = { ...map };
    delete next[key];
    return next;
  }

  function markLaunching(g) {
    const key = keyOf(g);
    if (!key) return;
    const next = setKeyFlag(launchingKeys, key, true);
    if (next !== launchingKeys) launchingKeys = next;

    if (launchTimers.has(key)) clearTimeout(launchTimers.get(key));
    const timeout = Number.isFinite(g.launch_timeout_ms)
      ? g.launch_timeout_ms
      : LAUNCH_TIMEOUT_MS;
    launchTimers.set(
      key,
      window.setTimeout(() => {
        launchTimers.delete(key);
        const next = setKeyFlag(launchingKeys, key, false);
        if (next !== launchingKeys) launchingKeys = next;
      }, timeout),
    );
  }

  function clearLaunching(key, linger = false) {
    if (!key) return;
    if (launchTimers.has(key)) {
      clearTimeout(launchTimers.get(key));
      launchTimers.delete(key);
    }
    const wasLaunching = Boolean(launchingKeys[key]);
    const next = setKeyFlag(launchingKeys, key, false);
    if (next !== launchingKeys) launchingKeys = next;
    // app appeared while bouncing: keep bouncing until the cycle finishes
    if (linger && wasLaunching) bounceLinger = setKeyFlag(bounceLinger, key, true);
  }

  function windowSignature(w) {
    // includes the window-control state + desktops so a toggle from the menu
    // (or any other client) refreshes the tile the next menu open reads
    const bits =
      (w.maximized ? 1 : 0) |
      ((w.fullscreen ? 1 : 0) << 1) |
      ((w.keep_above ? 1 : 0) << 2) |
      ((w.keep_below ? 1 : 0) << 3) |
      ((w.on_all_desktops ? 1 : 0) << 4);
    const caps =
      (w.closeable ? 1 : 0) |
      ((w.minimizable ? 1 : 0) << 1) |
      ((w.maximizable ? 1 : 0) << 2) |
      ((w.fullscreenable ? 1 : 0) << 3) |
      ((w.movable ? 1 : 0) << 4) |
      ((w.resizable ? 1 : 0) << 5) |
      ((w.vd_changeable ? 1 : 0) << 6);
    return `${w.uuid}:${w.active ? 1 : 0}:${w.minimized ? 1 : 0}:${bits}:${caps}:${(w.desktops ?? []).join(',')}`;
  }

  function sameIconOverride(a, b) {
    if (a == null || b == null) return a == null && b == null;
    return a.src === b.src && a.value === b.value;
  }

  function sameDisplayTile(a, b) {
    if (keyOf(a) !== keyOf(b)) return false;
    if (!sameFolderState(a, b)) return false;
    if (a.name !== b.name || a.icon !== b.icon || a.pinned !== b.pinned) return false;
    if (JSON.stringify(a.desktop_actions) !== JSON.stringify(b.desktop_actions)) return false;
    if (Boolean(a.is_file_manager) !== Boolean(b.is_file_manager)) return false;
    if (a.name_override !== b.name_override || !sameIconOverride(a.icon_override, b.icon_override)) return false;
    if (a.icon_error !== b.icon_error) return false;
    if (a.launch_timeout_ms !== b.launch_timeout_ms) return false;
    if (a.launch_exec !== b.launch_exec) return false;
    if (JSON.stringify(a.match_spec) !== JSON.stringify(b.match_spec)) return false;
    if (Boolean(a.entering) !== Boolean(b.entering)) return false;
    if (Boolean(a.exiting) !== Boolean(b.exiting)) return false;
    if (a.windows.length !== b.windows.length) return false;
    for (let i = 0; i < a.windows.length; i++) {
      if (windowSignature(a.windows[i]) !== windowSignature(b.windows[i])) return false;
    }
    return true;
  }

  function sameDisplayTiles(a, b) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
      if (!sameDisplayTile(a[i], b[i])) return false;
    }
    return true;
  }

  function clearEnterTimer(key) {
    if (!enterTimers.has(key)) return;
    clearTimeout(enterTimers.get(key));
    enterTimers.delete(key);
  }

  function clearExitTimer(key) {
    if (!exitTimers.has(key)) return;
    clearTimeout(exitTimers.get(key));
    exitTimers.delete(key);
  }

  function scheduleEnterDone(key) {
    clearEnterTimer(key);
    enterTimers.set(
      key,
      window.setTimeout(() => {
        enterTimers.delete(key);
        const next = displayTiles.map((g) =>
          keyOf(g) === key ? { ...g, entering: false } : g,
        );
        if (!sameDisplayTiles(displayTiles, next)) displayTiles = next;
      }, ENTER_MS),
    );
  }

  function scheduleExitRemoval(key) {
    if (exitTimers.has(key)) return;
    clearEnterTimer(key);
    exitTimers.set(
      key,
      window.setTimeout(() => {
        exitTimers.delete(key);
        clearLaunching(key);
        if (bounceLinger[key]) bounceLinger = setKeyFlag(bounceLinger, key, false);
        const next = displayTiles.filter((g) => keyOf(g) !== key);
        if (!sameDisplayTiles(displayTiles, next)) displayTiles = next;
      }, EXIT_MS),
    );
  }

  $effect(() => {
    const animateNewTiles = displayTilesReady && startupDone;
    const incoming = new Map(tiles.map((g) => [keyOf(g), g]).filter(([key]) => Boolean(key)));
    const sourceKeys = new Set(incoming.keys());

    // Mid-drag: hold the user's in-progress arrangement, only refresh tile data.
    // Task/pin churn must not resort the row while an icon is being dragged.
    if (dragKey != null) {
      const next = displayTiles.map((old) => {
        const fresh = incoming.get(keyOf(old));
        return fresh ? { ...fresh, entering: old.entering, exiting: old.exiting } : old;
      });
      if (!sameDisplayTiles(displayTiles, next)) displayTiles = next;
      return;
    }

    // Otherwise the canonical `tiles` order is authoritative: pins order for
    // pinned tiles, window order for the unpinned tail. Following it — rather
    // than preserving the previous on-screen order — is what makes a saved
    // reorder actually stick for RUNNING apps across a restart (their windows
    // stream in creation order, which must NOT override pins.json).
    const prevTiles = displayTiles;
    const prev = new Map(prevTiles.map((g) => [keyOf(g), g]));
    const next = [];

    for (const fresh of tiles) {
      const key = keyOf(fresh);
      if (!key) continue;
      const old = prev.get(key);
      clearExitTimer(key);
      if (old && !old.exiting) {
        next.push({ ...fresh, entering: Boolean(old.entering), exiting: false });
      } else {
        next.push({ ...fresh, entering: animateNewTiles, exiting: false });
        if (animateNewTiles) scheduleEnterDone(key);
      }
    }

    // Tiles that vanished from `tiles` keep animating out near their old slot.
    for (let i = 0; i < prevTiles.length; i++) {
      const old = prevTiles[i];
      const key = keyOf(old);
      if (sourceKeys.has(key)) continue;
      const exiting = old.exiting ? old : { ...old, entering: false, exiting: true };
      if (!old.exiting) scheduleExitRemoval(key);
      next.splice(Math.min(i, next.length), 0, exiting);
    }

    for (const g of tiles) {
      if (isRunning(g)) clearLaunching(keyOf(g), true);
    }
    for (const key of Object.keys(launchingKeys)) {
      const launched = tiles.find((group) => keyOf(group) === key);
      if (launchSatisfiedByRunningSibling(launched, tiles)) clearLaunching(key, true);
      else if (!sourceKeys.has(key)) clearLaunching(key);
    }

    // An external drop is settling and the exact pins created for it just arrived.
    // Drop the placeholder in this SAME update so the row doesn't close then reopen.
    const dropLanded = dropSettling && droppedPinsPresent(next);
    if (dropLanded) {
      untrack(() => finishDropLanding(next));
    }

    const changed = !sameDisplayTiles(prevTiles, next);
    if (changed) {
      untrack(() => {
        if (!dropLanded && startupDone && hoverActive && dragKey == null && !dragFalling && !dragCommitting && !dropActive && !dropSettling) {
          applyHoverForTiles(next);
          scheduleRecompute();
        }
      });
      displayTiles = next;
    }
    displayTilesReady = true;
  });

  // Derive each icon's translateX (spread) from the scales. Button layout boxes
  // stay fixed while the inner icon face renders at its current visual size, so
  // SVG icons stay sharp instead of being enlarged as a composited texture.
  // Gaps stay rigid and the row stays centred on its magnified total; both partial
  // sums here are smooth because the scales are cell averages (see
  // hoverScaleForRestCenter), which is what stopped the icons jittering.
  let view = $derived.by(() => {
    const n = displayTiles.length;
    const { bw, centers: restCenters } = rowLayout;
    const s = (i) => scales[i] ?? 1;
    const w = Array.from({ length: n }, (_, i) => bw[i] * s(i));
    const total = w.reduce((a, b) => a + b, 0) + Math.max(0, n - 1) * GAP;
    const tx = [];
    let x = -total / 2;
    for (let i = 0; i < n; i++) {
      const c = x + w[i] / 2; // magnified centre (row coords, 0 = centre)
      tx[i] = c - restCenters[i]; // displacement from resting centre
      x += w[i] + GAP;
    }
    return { tx };
  });

  const iconStyle = (i, g = null) => {
    const scale = scales[i] ?? 1;
    // --icon-size: visual box size (drives .icon-face width/height and bounce math).
    // --ico-scale: factor to scale the fixed FACE_MAX-rasterized icon down to that
    //   size. The counter badge rides the same two vars, so magnifying costs no
    //   extra per-frame string work and no second envelope sample.
    return `--tx: ${(view.tx[i] ?? 0).toFixed(2)}px; --drag-shift: ${dragShiftFor(i, g).toFixed(2)}px; --icon-size: ${(BASE * scale).toFixed(2)}px; --bounce-rise: ${launchBounceRise(scale).toFixed(2)}px; --ico-scale: ${(scale / (1 + BUMP)).toFixed(4)};`;
  };

  // Reserve a fixed window big enough for full zoom and reorder-drag headroom;
  // exclusive zone = resting height only. Recomputed on tile-count changes only
  // (never while hovering).
  $effect(() => {
    // sized off the visual tile count (including an external drop gap) so the
    // window + plate grow for incoming pins, but do not recalc while an internal
    // reorder gap moves through an unchanged row.
    const restingH = PLATE_H;

    // exact pill width — sum of the visible tiles' base widths (icons + separators),
    // read as a NUMBER (layoutRestW) so a reorder, which changes tile order but not
    // total width, doesn't re-run this effect and reflow the window.
    const plateRestingW = layoutRestW + 2 * PADX;
    restingPlateW = plateRestingW;
    if (hoverActive && dragKey == null && !dropActive && !dropSettling) {
      // Task/menu/app-focus churn can refresh renderTiles without changing the
      // visible row. Do not force the native plate back to rest while the icons
      // are still magnified; recompute against the current cursor instead.
      scheduleRecompute();
    } else {
      if (startupDone || startupPlateShown) sendPlateW(restingPlateW);
      sendDragAwareInput();
    }

    // centre the row on the live viewport (== window centre == screen centre, where
    // the plate + magnification grid sit). A CSS transition on this makes tiles
    // slide when the row width changes.
    rowCx = Math.round((window.innerWidth - plateRestingW) / 2);
    armSlideWhenStable();
    // This effect owns structural row-width changes. Refresh the popup anchor
    // explicitly here; relying only on task-state reconciliation can miss an
    // unrelated transient tile that shifts this group's resting center.
    refreshThumbSpec();

    // FIXED full-monitor-width window, sized ONCE — never resized as tiles come
    // and go (a resize would shift the viewport under animate:flip and jitter it).
    const maxW = Math.round(window.screen?.width || 1920);

    // extra headroom above the dock so context menus have room to open upward
    const hoverHeadroomH = restingH + Math.ceil(BUMP * BASE) + TOOLTIP_H + TOOLTIP_GAP + 8 + MENU_HEADROOM;
    // The lifted follower is larger than its resting icon. Reserve the requested
    // arc height above the resting centre PLUS its actual lifted half-height, so
    // the surface never crops it at the top of a valid reorder path.
    const dragSafeH =
      DRAG_SAFE_UP + PAD_BOTTOM + BASE / 2 + (BASE * DRAG_FOLLOWER_SCALE) / 2 + DRAG_EDGE_SLACK;
    // + bottomFill extends the window DOWN to the screen edge (the icon window's Rust
    // margin is 0). The window top is unchanged, so top-anchored content doesn't move
    // (ZPR-10). The row is re-floated by .dock's padding-bottom.
    const bounceSafeH = PAD_BOTTOM + BASE + hiddenLaunchBounceClearance(BASE, FACE_MAX);
    const maxH = Math.ceil(Math.max(hoverHeadroomH, dragSafeH, bounceSafeH)) + bottomFill;
    winW = maxW;
    winH = maxH;
    // The native plate's layer-shell margin also contributes to the effective
    // work-area boundary. Offset it here so zero top clearance is truly flush
    // with the visible plate top while the plate keeps its floating margin.
    const zone = dockExclusiveZone({
      restingHeight: restingH,
      bottomFill,
      floatingMargin: MARGIN_BOTTOM,
      topClearance: RESERVED_TOP_CLEARANCE,
    });
    const layoutKey = `${maxW}:${maxH}:${zone}:${MARGIN_BOTTOM}`;
    if (layoutKey === lastLayoutKey) return;
    lastLayoutKey = layoutKey;
    toRust({ type: 'layout', w: maxW, h: maxH, zone, margin: MARGIN_BOTTOM });
    lastInputKey = ''; // window sized; re-centre the input rect for the new width
    if (hoverActive && dragKey == null && !dropActive && !dropSettling) {
      scheduleRecompute();
    } else {
      sendDragAwareInput();
    }
  });

  // Resend minimize-geometry whenever the resting row changes (tile add/remove/
  // reorder). The x also depends on innerWidth — that path is covered by
  // recenterRow on resize. Deduped in sendMinGeom, so redundant fires are cheap.
  $effect(() => {
    displayTiles; // track any reassignment
    sendMinGeom();
  });

  $effect(() => {
    displayTiles.length;
    displayTilesReady;
    slideReady;
    if (!displayTilesReady || !slideReady) return;
    if (displayTiles.length === 0) {
      startupDone = true;
      signalStartupLayout();
      signalStartupComplete();
      return;
    }
    // Pay the tile render BEFORE the host hears that layout is settled: that
    // message is what starts the reveal slide, and Svelte flushes this state
    // change before signalStartupLayout's rAF runs.
    startupMounted = true;
    signalStartupLayout();
    // While the host keeps the dock hidden (dodge/auto-hide cold start),
    // hold the choreography — this effect re-runs when dockHidden flips, so
    // the icon dance plays on screen right after the reveal slide. Ship the
    // plate's resting geometry now though: without it the host would reveal
    // the padding-only early width and snap-expand on screen (regular plate
    // sends stay gated behind startupPlateShown).
    if (dockHidden) {
      showStartupPlate();
      // Warm the icons now rather than after the reveal starts: the burst that
      // follows decode is what stalled a frame mid-slide.
      decodeStartupIcons();
      return;
    }
    scheduleStartupReveal();
  });

  // left-click: launch when not running; single windows keep the classic
  // minimize/restore toggle; multi-window groups toggle the thumbnail popup
  // instead (bulk restore/minimize-all retired — the popup is the precise
  // per-window surface, docs/thumbnail-popup.md redesign #1).
  function primary(g) {
    if (stackControl.takeClose(g.kind === 'folder' ? g.id : null)) {
      stackPin = null; // the arrow reverts now; a further click reopens (reversal)
      toRust({ type: 'closestack' });
      return;
    }
    if (g.kind === 'folder') {
      const index = displayTiles.findIndex(tile => tile.id === g.id);
      if (index < 0) return;
      dismissThumbs();
      toRust({ type: 'stack', id: g.id,
        offset_x: restRow(displayTiles).centers[index] ?? 0,
        bottom: TOOLTIP_ANCHOR_BOTTOM });
      // The body opens at rest; its pointer starts at the live centre.
      stackAnchor.follow(g.id);
      syncStackAnchor();
      return;
    }
    if (!isRunning(g)) {
      if (g.app_id) {
        markLaunching(g);
        toRust({ type: 'launch', app_id: g.app_id });
      }
      return;
    }
    if (g.windows.length >= 2) {
      // pointerdown spared the popup when the press was on its own icon, so
      // this click can toggle it; any other icon's popup died at pointerdown
      if (thumbs?.key === keyOf(g)) {
        // ...unless the dwell only just opened it. Hovering a grouped icon and clicking
        // it is one gesture, and the dwell can fire in the middle of it: the press was a
        // request to SEE the popup, and by the time the click arrives the hover has
        // already granted it. Toggling then closes something the user just asked for and
        // reads as the click killing the popup. A press that pre-dates the popup, or
        // lands within a reaction time of it, leaves it open; a later one still closes.
        const sawItFirst = lastPressAt - thumbs.openedAt >= THUMB_CLICK_GRACE_MS;
        if (!thumbs.viaHover || sawItFirst) dismissThumbs();
      } else {
        openThumbsNow(g);
      }
      return;
    }
    const w = g.windows[0];
    if (w.active) toRust({ type: 'minimize', uuid: w.uuid });
    else toRust({ type: 'activate', uuid: w.uuid });
    // the click completed the action; a single-window popup (opt-in toggle)
    // lingering above it is noise — consistent with activate-picks dismissing
    dismissThumbs();
  }
  function togglePin(g, e) {
    e.preventDefault();
    if (!g.app_id || g.window_scoped) return;
    if (g.pinned && g.id) {
      toRust({ type: 'removepin', id: g.id });
    } else {
      toRust({ type: 'pin', app_id: g.app_id });
    }
  }
  // middle-click an icon: open a NEW window (platform taskbar convention).
  // Closing individual windows lives on the popup tiles (middle-click / ✕).
  function auxclick(g, e) {
    if (e.button !== 1) return;
    e.preventDefault();
    if (g.kind === 'folder') { toRust({ type: 'openfolder', id: g.id }); return; }
    if (g.app_id && g.app_id !== SETTINGS_APP_ID && !g.window_scoped) {
      toRust({ type: 'launch', app_id: g.app_id });
    }
  }

  // --- right-click context menu (native Qt/Kvantum via the surfboard-menu
  // helper). A DOM menu clips at the plate boundary, so we hand a spec to the
  // host, which pops a real QMenu and reports back the chosen action id.
  // The dock keeps handling hover/tooltip/magnification while the menu is open,
  // showing only the tooltips beside it (menuZone); clicks back into the dock
  // surface dismiss the native menu first. ---
  function menuAnchor(index) {
    return {
      // icon centre as px offset from the (screen-centred) icon window centre
      offsetX: restRow(displayTiles).centers[index] ?? 0,
      // menu bottom sits just above the raised icon
      bottom: bottomFill + ENVELOPE_H + 8,
    };
  }

  async function openMenu(g, e) {
    e.preventDefault();
    if (dragKey != null || dragFalling || dropActive) return;
    // pointerdown spares the popup when pressing its own icon (click-toggle);
    // a right-click there must still yield to the menu
    dismissThumbs();
    if (!displayTiles.some((tile) => keyOf(tile) === keyOf(g))) return;
    const key = keyOf(g);
    const requestedAppId = g.app_id;
    const token = nextMenuToken();
    const generation = ++menuOpenGeneration;
    recentRequests.cancelAll();
    menu = { g, key, token, pending: true };
    menuZone = [WHOLE_BAND];
    lastMenuArrowOffsetX = null;
    hlog(`menu open ${key} token=${token} — ${hoverState()}`);

    let recents = [];
    if (g.app_id && recentsEnabledFor(recentFilesConfig, g.app_id)) {
      recents = await recentRequests.request(g.app_id);
      // Task pushes are deliberately coalesced to animation frames. Let any
      // task/MPRIS changes that arrived during the provider wait settle before
      // taking the immutable native-menu snapshot.
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
    // Another click, dismiss, reload-session response, or tile removal may have
    // won the race while the worker was querying. Re-resolve both the group and
    // its position so menu contents, dispatch state, and anchoring agree with
    // the latest dock snapshot.
    if (generation !== menuOpenGeneration || menu?.token !== token) return;
    const currentIdx = displayTiles.findIndex((tile) => keyOf(tile) === key);
    if (currentIdx < 0) {
      closeMenu();
      return;
    }
    const currentGroup = displayTiles[currentIdx];
    if (currentGroup.app_id !== requestedAppId) recents = [];
    menu = { ...menu, g: currentGroup, pending: false };

    toRust({
      type: 'menu',
      spec: {
        token,
        ...menuAnchor(currentIdx),
        kind: 'icon',
        tooltipBottom: TOOLTIP_ANCHOR_BOTTOM,
        tooltipHeight: tooltipBodyHeight(),
        arrowOffsetX: thumbVisualCenterOffsets.get(key) ?? menuAnchor(currentIdx).offsetX,
        name: currentGroup.name,
        items: appMenuItems(currentGroup, { desktops, players, places, recents, menuSettings, stackDefaults }), // composed in lib/menu-spec.js
      },
    });
  }

  // The label body sendTooltipPlate() measures; the host adds the arrow and
  // tells the menu helper where the tooltip band ends.
  function tooltipBodyHeight() {
    return Math.max(1, Math.ceil(tooltipEl?.offsetHeight || TOOLTIP_H));
  }

  function closeMenu() {
    if (!menu) return;
    hlog(`menu close token=${menu.token} — ${hoverState()}`);
    menuOpenGeneration++;
    recentRequests.cancelAll();
    menu = null;
    menuZone = null;
    lastMenuArrowOffsetX = null;
    // don't force a zoom reset: if the cursor is still on an icon (e.g. Escape),
    // leave it magnified; the normal hover/leave handlers keep the dock in sync.
    // re-arm the thumbnail dwell: with the cursor parked on a grouped icon the
    // hover key wouldn't change again, so the popup could never dwell-open
    thumbHoverKey = null;
  }

  function dismissNativeMenu() {
    closeMenu();
    toRust({ type: 'closemenu' });
  }

  // --- task thumbnail hover popup (native surface via surfboard-thumbnailer;
  // docs/thumbnail-popup.md). The dock owns the whole lifecycle: dwell on a
  // grouped icon opens it, a corridor grace timer plus the helper's own hover
  // events keep it alive between the icon and the popup, and clicks / scroll /
  // menus / drags / drops hard-dismiss it. Picks come back through
  // window.__dock.thumbEvent with the session token echoed; dispatch re-resolves
  // the live group exactly like menu picks do. ---
  const thumbEligible = (g) =>
    isThumbnailEligible(g, {
      available: thumbsAvailable,
      singleWindow: thumbSingleWindow,
      isSeparator,
    });

  // Called from the hover walk with the tile nearest the cursor (null = off-dock).
  function noteThumbHover(g) {
    const key = g ? keyOf(g) : null;
    if (key === thumbHoverKey) return;
    thumbHoverKey = key;
    if (thumbDwellTimer) {
      clearTimeout(thumbDwellTimer);
      thumbDwellTimer = 0;
    }
    if (thumbs) {
      // off the popup's own icon -> grace countdown; back on it -> keep alive
      if (key === thumbs.key) cancelThumbGrace();
      else startThumbGrace();
      if (key === thumbs.key) return; // already showing this group
    }
    if (!thumbEligible(g)) return;
    if (menu || dragKey != null || dropActive || dropSettling) return;
    thumbDwellTimer = window.setTimeout(() => {
      thumbDwellTimer = 0;
      openThumbs(key, true);
    }, THUMB_DWELL_MS);
  }

  // Click-open (multi-window primary action): immediate, no dwell.
  function openThumbsNow(g) {
    if (thumbDwellTimer) {
      clearTimeout(thumbDwellTimer);
      thumbDwellTimer = 0;
    }
    thumbHoverKey = keyOf(g); // the pointer is on it — that's what the click says
    openThumbs(thumbHoverKey, false);
  }

  function openThumbs(key, viaHover = true) {
    // One popup at a time: a dwell or click that opens this popup closes an open
    // stack first, as a menu and this popup already dismiss each other. The host
    // drops popup requests while a stack still shows.
    if (!startupDone || menu || dragKey != null || dropActive || dropSettling) return;
    if (thumbHoverKey !== key) return; // cursor moved on during the dwell
    const idx = displayTiles.findIndex((t) => keyOf(t) === key);
    const g = idx >= 0 ? displayTiles[idx] : null;
    if (!thumbEligible(g)) return;
    if (stackPin && stackControl.takeClose(stackPin)) {
      stackPin = null;
      toRust({ type: 'closestack' });
    }
    // viaHover/openedAt let the click toggle tell "close the popup I have been looking
    // at" from "my click was already in flight when the dwell opened it" — see primary().
    thumbs = { g, key, token: nextMenuToken(), viaHover, openedAt: performance.now() };
    cancelThumbGrace();
    thumbPopupHovered = false;
    tooltipVisible = false; // the popup replaces the name tooltip
    const spec = thumbSpec(g, idx);
    lastThumbArrowOffsetX = spec.arrowOffsetX;
    lastThumbSpecJson = thumbSpecCacheKey(spec);
    toRust({ type: 'thumbs', spec });
  }

  function thumbSpec(g, idx) {
    const restOffsetX = restRow(displayTiles).centers[idx] ?? 0;
    const anchors = thumbnailAnchors(restOffsetX, thumbVisualCenterOffsets.get(keyOf(g)));
    return {
      token: thumbs.token,
      // The body is stable at rest; the arrow independently follows the live
      // magnified icon centre and relaxes back with it on the way to the popup.
      ...anchors,
      // Same logical arrow-tip anchor as sendTooltipPlate(); the host accounts
      // for the helpers' different layer-shell exclusive-zone semantics.
      bottom: TOOLTIP_ANCHOR_BOTTOM,
      icon: g.icon || '',
      thumbnailWidth: windowPreviewSettings.thumbnail_width,
      thumbnailHeight: windowPreviewSettings.thumbnail_height,
      tileGap: windowPreviewSettings.tile_gap,
      panelPadding: windowPreviewSettings.panel_padding,
      windows: buildThumbnailWindows(g),
    };
  }

  // `bottom` is the shared logical anchor, but the host's physical conversion
  // also depends on these settings. Include them in the local dedupe key so an
  // open popup receives a fresh normalized spec when that conversion changes.
  function thumbSpecCacheKey(spec) {
    return `${MARGIN_BOTTOM}:${BUMP > 0 ? 1 : 0}:${behaviorSettings.tooltip_offset_px}:${thumbnailSpecKey(spec)}`;
  }

  function syncThumbArrowAnchor() {
    if (!thumbs) return;
    const raw = thumbVisualCenterOffsets.get(thumbs.key);
    if (!Number.isFinite(raw)) return;
    // The compositor metadata is integer-region based; quarter-pixel logical
    // steps keep the QML path smooth without shipping numerically distinct
    // no-op updates on every tiny tail of the easing curve.
    const arrowOffsetX = Math.round(raw * 4) / 4;
    if (arrowOffsetX === lastThumbArrowOffsetX) return;
    lastThumbArrowOffsetX = arrowOffsetX;
    toRust({ type: 'thumbanchor', offset_x: arrowOffsetX });
  }

  function syncStackAnchor() {
    const offsetX = stackAnchor.next(thumbVisualCenterOffsets);
    if (offsetX !== null) toRust({ type: 'stackanchor', id: stackAnchor.key, offset_x: offsetX });
  }

  // The stacks helper runs only while a folder is pinned: started once the
  // startup choreography is over (or when the first folder is pinned), so a
  // first opening skips the helper's startup, and stopped when the last folder
  // pin goes. Every pin change, from any source, arrives here through setPins.
  let stackHelperWarm = null;
  $effect(() => {
    if (!startupDone) return;
    const warm = pins.some((pin) => pin.kind === 'folder');
    if (warm === stackHelperWarm) return;
    stackHelperWarm = warm;
    toRust({ type: 'stackhelper', warm });
  });

  function syncMenuArrowAnchor() {
    if (!menuSettings.arrows || !menu || menu.pending || menu.dock) return;
    const raw = thumbVisualCenterOffsets.get(menu.key);
    if (!Number.isFinite(raw)) return;
    const offsetX = Math.round(raw * 4) / 4;
    if (offsetX === lastMenuArrowOffsetX) return;
    lastMenuArrowOffsetX = offsetX;
    toRust({ type: 'menuanchor', token: menu.token, offset_x: offsetX });
  }

  function startThumbGrace() {
    if (!thumbs || thumbGraceTimer || thumbPopupHovered) return;
    thumbGraceTimer = window.setTimeout(() => {
      thumbGraceTimer = 0;
      // close ONLY the popup: a dwell timer armed for another group must
      // survive this expiry, or hover-retargeting can never complete
      if (!thumbPopupHovered && thumbHoverKey !== thumbs?.key) closeThumbPopup();
    }, THUMB_GRACE_MS);
  }

  function cancelThumbGrace() {
    if (thumbGraceTimer) {
      clearTimeout(thumbGraceTimer);
      thumbGraceTimer = 0;
    }
  }

  // Close the popup itself (grace expiry / group gone). Pending dwells survive.
  function closeThumbPopup() {
    cancelThumbGrace();
    thumbPopupHovered = false;
    if (!thumbs) return;
    thumbs = null;
    lastThumbArrowOffsetX = null;
    toRust({ type: 'closethumbs' });
  }

  // Hard dismissal (click, scroll, menu, drag, drop, reload): popup AND dwell die.
  function dismissThumbs() {
    if (thumbDwellTimer) {
      clearTimeout(thumbDwellTimer);
      thumbDwellTimer = 0;
    }
    closeThumbPopup();
  }

  function onThumbEvent(e) {
    if (!e || typeof e !== 'object') return;
    if (e.event === 'unavailable') {
      // whitelist missing / not KWin / QML stack broken: feature off this session
      thumbsAvailable = false;
      thumbs = null;
      lastThumbArrowOffsetX = null;
      return;
    }
    if (e.event === 'exit') {
      // helper exited on its own while still current (crash / empty spec)
      if (thumbs) {
        thumbs = null;
        lastThumbArrowOffsetX = null;
      }
      return;
    }
    if (!thumbs || e.token !== thumbs.token) return; // stale session
    if (e.event === 'hover') {
      thumbPopupHovered = Boolean(e.inside);
      if (thumbPopupHovered) cancelThumbGrace();
      else startThumbGrace();
    } else if (e.event === 'pick' && typeof e.id === 'string') {
      runThumbAction(e.id, e.token);
    }
  }

  function runThumbAction(id, token) {
    const action = resolveThumbnailPick(thumbs, token, id, displayTiles, keyOf);
    if (action?.type === 'activate') {
      toRust(action);
      dismissThumbs(); // a window was picked: the popup's job is done
    } else if (action?.type === 'close') {
      toRust(action);
      // popup stays open; the task stream prunes the tile via updatethumbs
    }
  }

  function refreshThumbSpec() {
    const tiles = displayTiles;
    if (!thumbs) return;
    const idx = tiles.findIndex((t) => keyOf(t) === thumbs.key);
    const g = idx >= 0 ? tiles[idx] : null;
    if (!g || g.app_id !== thumbs.g.app_id || g.windows.length === 0) {
      closeThumbPopup();
      return;
    }
    const spec = thumbSpec(g, idx);
    const json = thumbSpecCacheKey(spec);
    if (json === lastThumbSpecJson) return;
    lastThumbSpecJson = json;
    lastThumbArrowOffsetX = spec.arrowOffsetX;
    thumbs = { ...thumbs, g };
    toRust({ type: 'updatethumbs', spec });
  }

  // Task-state/presentation changes can alter the popup without changing row
  // width. Structural width changes also call refreshThumbSpec() directly from
  // the layout owner above; the full-spec key deduplicates both paths.
  $effect(() => {
    displayTiles;
    bottomFill;
    windowPreviewSettings;
    refreshThumbSpec();
  });

  // ZPR-9: switch dock float mode. The reactive `bottomFill` re-drives the icon
  // window/input/zone via the layout effect; the plate is told directly so it can
  // reposition and switch its lower-corner geometry.
  function setDockMode(m) {
    if ((m !== 'floating' && m !== 'docked') || m === dockMode) return;
    dockMode = m;
    lastInputKey = ''; // force the input region to resend for the new float
    toRust({ type: 'dockmode', mode: m }); // host persists it + tells the plate
  }
  // Restore path (host -> frontend at startup): geometry only, no persist/plate echo
  // — the host already saved it and told the plate directly.
  function applyDockMode(m) {
    if ((m !== 'floating' && m !== 'docked') || m === dockMode) return;
    dockMode = m;
    lastInputKey = '';
  }
  function openDockMenu(e, separator = null) {
    e.preventDefault();
    if (!startupDone || dragKey != null || dropActive) return;
    const sepId = separator?.id ?? null;
    const token = nextMenuToken();
    menu = { dock: true, at: dropIndex(e.clientX), sepId, token }; // add at cursor; remove the clicked separator
    menuZone = [WHOLE_BAND];
    toRust({
      type: 'menu',
      spec: {
        token,
        offsetX: e.clientX - window.innerWidth / 2,
        bottom: bottomFill + ENVELOPE_H + 8,
        kind: 'dock',
        tooltipBottom: TOOLTIP_ANCHOR_BOTTOM,
        tooltipHeight: tooltipBodyHeight(),
        items: dockMenuItems({
          dockMode,
          debug,
          bounceVariant,
          recentFilesEnabled: recentFilesConfig.enabled,
          thumbSingleWindow,
          removableSeparator: Boolean(sepId),
          appIcon: appIconMenuUri,
        }),
      },
    });
  }

  function onDockPointerDown(e) {
    lastPressAt = performance.now();
    dismissNativeMenu();
    // any dock press outranks the hover popup — EXCEPT a press on the open
    // popup's own icon, which must survive to let the click toggle it closed
    if (thumbs) {
      const hit = e ? iconColumnAt(e.clientX) : null;
      if (!(hit?.onColumn && keyOf(hit.g) === thumbs.key)) dismissThumbs();
    } else {
      dismissThumbs(); // no popup: still clear any pending dwell
    }
    // ZPR-10 strip presses never land on the icon button, so dim the routed
    // column's icon here (icon presses handle their own dim and return null)
    const strip = edgeStripTarget(e);
    if (!e.target.closest('.icon')) {
      stackControl.press(e.button === 0 && strip?.g.kind === 'folder' ? strip.g.id : null);
    }
    if (e.button === 0 && strip && !isSeparator(strip.g) && isRunning(strip.g)) {
      pressedKey = keyOf(strip.g);
    }
  }

  // ZPR-10: which icon column a screen-x falls in, using the CURRENT magnified widths
  // (so it matches what the cursor sees). `onColumn` is false in the gaps between
  // icons, so a click there stays a no-op like the rest of the dock. Mirrors the
  // center/width/visualCenter geometry in recompute().
  function iconColumnAt(x) {
    const n = displayTiles.length;
    if (!n) return null;
    const center = window.innerWidth / 2;
    const widths = Array.from({ length: n }, (_, i) => (isSeparator(displayTiles[i]) ? SEP_W : BASE * (scales[i] ?? 1)));
    const total = widths.reduce((a, v) => a + v, 0) + Math.max(0, n - 1) * GAP;
    let px = -total / 2;
    let best = -1;
    let bestDist = Infinity;
    let bestHalf = 0;
    for (let i = 0; i < n; i++) {
      const visualCenter = center + px + widths[i] / 2;
      const dist = Math.abs(x - visualCenter);
      if (dist < bestDist) {
        best = i;
        bestDist = dist;
        bestHalf = widths[i] / 2;
      }
      px += widths[i] + GAP;
    }
    if (best < 0) return null;
    return { g: displayTiles[best], onColumn: bestDist <= bestHalf };
  }

  // ZPR-10: a pointer event in the interactive strip below an icon (the plate's
  // bottom padding + the floating gap down to the screen edge) isn't on any icon
  // button, so resolve which icon it belongs to. Returns the icon directly above the
  // cursor, or null when off an icon column, up on the plate, or on a real icon
  // (which handles its own events). Callers decide whether separator columns apply.
  function edgeStripTarget(e) {
    if (!startupDone || dragKey != null || dropActive) return null;
    if (e.target.closest('.icon')) return null; // the icon handles its own events
    if (e.clientY < window.innerHeight - (PAD_BOTTOM + bottomFill)) return null; // strip only
    const hit = iconColumnAt(e.clientX);
    return hit?.onColumn ? hit : null;
  }
  function onDockClick(e) {
    if (e.button != null && e.button !== 0) return;
    const hit = edgeStripTarget(e);
    if (hit && !isSeparator(hit.g)) onIconClick(hit.g);
  }
  function onDockWheel(e) {
    const hit = edgeStripTarget(e);
    if (hit && !isSeparator(hit.g)) cycleWindows(hit.g, e);
  }
  function onDockContextMenu(e) {
    if (!startupDone || dragKey != null || dropActive) return;
    if (e.target.closest('.icon')) return; // the icon's own oncontextmenu handles it
    const hit = edgeStripTarget(e);
    if (hit && !isSeparator(hit.g)) {
      openMenu(hit.g, e);
      return;
    }
    openDockMenu(e, hit && isSeparator(hit.g) ? hit.g : null);
  }

  // Dispatch only results from the exact helper still represented by `menu`.
  // App actions use the latest matching group, while single-window controls
  // retain the UUID they were composed for so freshness cannot retarget them.
  function runMenuAction(id, token) {
    const openedMenu = menu;
    if (!isCurrentMenuResult(openedMenu, token)) return;
    const snapshotG = openedMenu.g;
    const g = resolveCurrentMenuGroup(openedMenu, displayTiles, keyOf);
    const currentWindows = resolveOriginalWindows(openedMenu, g);
    const currentWindow = resolveOriginalWindow(openedMenu, g);
    const currentPinG = snapshotG?.id && g?.id === snapshotG.id ? g : null;
    const sepAt = openedMenu.at; // dock menu: where a new separator lands
    const sepId = openedMenu.sepId; // separator-origin dock menu: which one to remove
    closeMenu();
    if (!id) return; // dismissed
    // dock / dev actions (no icon group needed) — ZPR-11 / ZPR-26
    switch (id) {
      case 'dock:addseparator':
        toRust({ type: 'addseparator', at: sepAt ?? null });
        return;
      case 'sep:remove':
        if (sepId && displayTiles.some((tile) => tile.id === sepId && isSeparator(tile))) {
          toRust({ type: 'removepin', id: sepId });
        }
        return;
      case 'dev:inspector':
        toRust({ type: 'inspector' });
        return;
      case 'dev:reload':
        toRust({ type: 'reloaddock' });
        return;
      case 'dev:restart':
        toRust({ type: 'restartsurfboard' });
        return;
      case 'dev:debug':
        debug = !debug;
        return;
      case 'dev:bounce:a':
        window.__dock.updateBehaviorSettings({ launch_animation: 'a' });
        return;
      case 'dev:bounce:c':
        window.__dock.updateBehaviorSettings({ launch_animation: 'c' });
        return;
      case 'dev:bounce:m':
        window.__dock.updateBehaviorSettings({ launch_animation: 'm' });
        return;
      case 'dock:mode:floating':
        setDockMode('floating');
        return;
      case 'dock:mode:docked':
        setDockMode('docked');
        return;
      case 'dock:settings':
        toRust({ type: 'opensettings' });
        return;
      case 'dock:recents': {
        const enabled = !recentFilesConfig.enabled;
        recentFilesConfig = { ...recentFilesConfig, enabled };
        toRust({ type: 'setrecentsenabled', enabled });
        return;
      }
      case 'dock:thumbsingle':
        thumbSingleWindow = !thumbSingleWindow;
        toRust({ type: 'setthumbssingle', enabled: thumbSingleWindow });
        return;
    }
    if (!g) return; // dock menu dismissed / unknown id
    const preference = folderPreferenceCommand(id, currentPinG);
    if (preference) { toRust(preference); return; }
    if (id === 'folder:open') {
      if (currentPinG) toRust({ type: 'openfolder', id: currentPinG.id });
    } else if (id === 'folder:stack') {
      if (currentPinG) primary(currentPinG);
    } else if (id.startsWith('activate:')) {
      toRust({ type: 'activate', uuid: id.slice('activate:'.length) });
    } else if (id === 'newwindow') {
      if (g.app_id) {
        if (!isRunning(g)) markLaunching(g);
        toRust({ type: 'launch', app_id: g.app_id });
      }
    } else if (id.startsWith('desktopaction:')) {
      if (g.app_id) {
        const actionId = id.slice('desktopaction:'.length);
        const action = (g.desktop_actions ?? []).find((candidate) => candidate.id === actionId);
        if (!isRunning(g) && desktopActionUsesLaunchFeedback(action)) markLaunching(g);
        toRust({ type: 'launchaction', app_id: g.app_id, action: actionId });
      }
    } else if (id === 'togglepin') {
      // Preserve the explicit Pin/Unpin command the user saw. Re-evaluating it
      // as a generic toggle could invert intent if pin state changed meanwhile.
      if (snapshotG?.pinned && snapshotG.id) {
        toRust({ type: 'removepin', id: snapshotG.id });
      } else if (snapshotG?.app_id) {
        toRust({ type: 'pin', app_id: snapshotG.app_id });
      }
    } else if (id.startsWith('place:')) {
      // the rest of the id IS the URI (URIs contain colons)
      if (g.app_id) toRust({ type: 'openuri', app_id: g.app_id, uri: id.slice('place:'.length) });
    } else if (id.startsWith('recent:')) {
      if (g.app_id) toRust({ type: 'openuri', app_id: g.app_id, uri: id.slice('recent:'.length) });
    } else if (id.startsWith('mpris:')) {
      // mpris:<verb>:<busName> — bus names contain dots but no colons, so the
      // verb ends at the next colon and the rest is the player bus name
      const rest = id.slice('mpris:'.length);
      const cut = rest.indexOf(':');
      if (cut > 0) toRust({ type: 'mpris', verb: rest.slice(0, cut), player: rest.slice(cut + 1) });
    } else if (id === 'minimize') {
      for (const w of currentWindows) if (!w.minimized && w.minimizable !== false) toRust({ type: 'minimize', uuid: w.uuid });
    } else if (id === 'close') {
      for (const w of currentWindows) if (w.closeable !== false) toRust({ type: 'close', uuid: w.uuid });
    } else if (id.startsWith('vd:') || id.startsWith('win:')) {
      // window controls / move-to-desktop (slice 2): single-window tiles only,
      // matching the sections menu-spec.js emits.
      const w = currentWindow;
      if (!w) return;
      if (id === 'vd:all') {
        const currentDesktop = desktops.find((d) => d.current)?.id ?? null;
        toRust({
          type: 'windowalldesktops',
          uuid: w.uuid,
          on: !w.on_all_desktops,
          desktop: currentDesktop,
          leave: w.desktops ?? [],
        });
      } else if (id === 'vd:new') {
        toRust({ type: 'windownewdesktop', uuid: w.uuid });
      } else if (id.startsWith('vd:')) {
        const desktop = id.slice('vd:'.length);
        // leave every desktop the window is on now; the host enters the target
        const leave = (w.desktops ?? []).filter((d) => d !== desktop);
        toRust({ type: 'windowdesktop', uuid: w.uuid, desktop, leave });
      } else if (id === 'win:move') {
        toRust({ type: 'windowmove', uuid: w.uuid });
      } else if (id === 'win:resize') {
        toRust({ type: 'windowresize', uuid: w.uuid });
      } else {
        // checkable state toggles: menu shows current state, pick flips it
        const toggle = {
          'win:maximize': ['maximized', w.maximized],
          'win:minimize': ['minimized', w.minimized],
          'win:fullscreen': ['fullscreen', w.fullscreen],
          'win:above': ['above', w.keep_above],
          'win:below': ['below', w.keep_below],
        }[id];
        if (toggle) toRust({ type: 'windowstate', uuid: w.uuid, state: toggle[0], on: !toggle[1] });
      }
    } else if (id === 'pin:rename') {
      if (currentPinG) {
        const currentPinIdx = displayTiles.findIndex((tile) => keyOf(tile) === keyOf(currentPinG));
        if (currentPinIdx >= 0) {
          const { offsetX, bottom } = menuAnchor(currentPinIdx);
          toRust({ type: 'editpin', id: currentPinG.id, offset_x: offsetX, bottom, focus: 'name' });
        }
      }
    } else if (id === 'pin:icon') {
      if (currentPinG) {
        const currentPinIdx = displayTiles.findIndex((tile) => keyOf(tile) === keyOf(currentPinG));
        if (currentPinIdx >= 0) {
          const { offsetX, bottom } = menuAnchor(currentPinIdx);
          toRust({ type: 'editpin', id: currentPinG.id, offset_x: offsetX, bottom, focus: 'icon' });
        }
      }
    } else if (id === 'pin:reset-name') {
      if (currentPinG) savePresentation(currentPinG, { name: null });
    } else if (id === 'pin:reload-icon') {
      if (currentPinG) toRust({ type: 'reloadpresentationicon', id: currentPinG.id });
    } else if (id === 'pin:reset-icon') {
      if (currentPinG) savePresentation(currentPinG, { icon: null });
    }
  }

  let presentationNotice = $state('');
  let presentationNoticeTimer = 0;

  function savePresentation(g, patch = {}) {
    if (!g?.id) return;
    const name = Object.prototype.hasOwnProperty.call(patch, 'name')
      ? patch.name
      : g.name_override ?? null;
    const icon = Object.prototype.hasOwnProperty.call(patch, 'icon')
      ? patch.icon
      : g.icon_override ?? null;
    toRust({ type: 'setpresentation', id: g.id, name, icon, validate_icon: false });
  }

  function finishPresentationSave(result) {
    if (result?.error) showPresentationNotice(result.error);
  }

  function showPresentationNotice(message) {
    presentationNotice = message;
    if (presentationNoticeTimer) clearTimeout(presentationNoticeTimer);
    presentationNoticeTimer = window.setTimeout(() => {
      presentationNoticeTimer = 0;
      presentationNotice = '';
    }, 3200);
  }

  // --- drag to reorder pinned icons (pointer drag + compositor slot shifts) ---
  // Native HTML5 drag images don't composite over the transparent layer-shell
  // surface, so we run our own pointer drag: hide the source tile, float a
  // follower under the cursor, preview neighbour slots with transforms, and
  // splice once on release. Only pinned tiles drag (they own a persisted slot);
  // unpinned stay to the right.
  // No pointer capture — capture behaves like a grab (keeps routing events off
  // the surface, so the drag never releases). Instead the drag is driven by
  // window-level listeners, and leaving the dock zone abandons it (drops home).
  const DRAG_THRESHOLD = 6; // px of travel before a press becomes a drag
  const DRAG_EDGE_SLACK = 4; // px past the icon half-width before an edge abandon
  const DRAG_SAFE_SIDE = 120; // extra horizontal px beyond the resting pill while reordering
  const DRAG_SAFE_UP = 150; // upward px above the resting icon centre before surface leave
  const DRAG_FOLLOWER_SCALE = 1.25; // lifted visual size while dragging
  const DRAG_REST_SCALE = 1; // final follower size matches the real resting icon
  // abandon spring (under-damped): lower zeta = more settling bounce
  const DRAG_SPRING_ZETA = 0.45;
  const DRAG_SPRING_OMEGA = 20; // rad/s natural frequency (settle speed)
  let dragKey = $state(null); // key of the tile being dragged (null = idle)
  let dragIcon = $state(null); // { icon, initial } for the follower
  let dragX = $state(0); // follower position (clientX / clientY)
  let dragY = $state(0);
  let dragScale = $state(1); // follower scale (1.25 while dragging -> 1 landed)
  let dragFalling = $state(false); // follower is spring-settling home after abandon
  let dragCommitting = $state(false); // follower is spring-settling into the committed slot
  let dragPending = null; // { key, g, startX, startY }
  let pressedKey = $state(null); // icon face dimmed while a primary press is down on it
  let dragHomeIndex = -1; // the dragged tile's index at drag start (for revert)
  let dragTargetIndex = $state(-1); // live slot where the dragged tile would land
  let dragHandoff = $state(false); // disables icon transform transition during release layout handoff
  let dragFallAnim = null; // WAAPI spring-settle animation (runs on the compositor)
  let followerEl = $state(null); // the drag-follower element (for element.animate)
  let justDragged = false; // swallow the click that trails a drag
  let dragRaf = 0; // rAF handle: coalesce pointermove to one apply per frame
  let dragPX = 0; // latest pointer position awaiting apply
  let dragPY = 0;
  let lastDragX = 0; // latest follower position, updated outside Svelte renders
  let lastDragY = 0;
  let dragHandoffRaf1 = 0;
  let dragHandoffRaf2 = 0;
  let reorderDragHeld = false;

  function setReorderDragHeld(on) {
    if (reorderDragHeld === on) return;
    reorderDragHeld = on;
    toRust({ type: 'reorderdrag', on });
  }

  function dragOwnsInput() {
    return dragKey != null || dragFalling || dragCommitting;
  }

  // Reorder is a complete input-region lease, not a one-shot expansion. The
  // structural layout effect also runs when drag state changes; routing its writes
  // through here prevents it from immediately replacing the full drag region with
  // the resting pill. Keep the lease through the landing/fall spring as well.
  function sendDragAwareInput() {
    if (dragOwnsInput()) sendInput(winW, winH);
    else sendInput(restingPlateW, INPUT_REST_H);
  }

  const tileIndex = (key) => displayTiles.findIndex((g) => keyOf(g) === key);
  const pinnedCount = () => displayTiles.reduce((a, g) => a + (g.pinned ? 1 : 0), 0);

  function dragShiftFor(i, g) {
    if (dragKey == null || dragCommitting || g?.placeholder) return 0;
    if (keyOf(g) === dragKey) return 0;
    const from = dragHomeIndex;
    const to = dragTargetIndex;
    if (from < 0 || to < 0 || from === to) return 0;

    // neighbours shift by the gap the dragged tile leaves behind (its own footprint),
    // not a uniform pitch — so icons slide correctly past a narrower separator.
    const shift = tileBaseW(displayTiles[from]) + GAP;
    if (to > from && i > from && i <= to) return -shift;
    if (to < from && i >= to && i < from) return shift;
    return 0;
  }

  function reorderDisplayTile(key, target) {
    const from = tileIndex(key);
    if (from < 0) return -1;
    const to = Math.max(0, Math.min(pinnedCount() - 1, target));
    if (to === from) return to;

    const next = displayTiles.slice();
    const [moved] = next.splice(from, 1);
    next.splice(Math.min(to, next.length), 0, moved);
    displayTiles = next;
    return to;
  }

  function beginDragHandoff() {
    dragHandoff = true;
    if (dragHandoffRaf1) cancelAnimationFrame(dragHandoffRaf1);
    if (dragHandoffRaf2) cancelAnimationFrame(dragHandoffRaf2);
    dragHandoffRaf1 = requestAnimationFrame(() => {
      dragHandoffRaf1 = 0;
      dragHandoffRaf2 = requestAnimationFrame(() => {
        dragHandoffRaf2 = 0;
        dragHandoff = false;
      });
    });
  }

  function dampedSpring(t, zeta, omega) {
    const wd = omega * Math.sqrt(1 - zeta * zeta);
    const env = Math.exp(-zeta * omega * t);
    return env * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t));
  }

  function onIconPointerDown(g, e) {
    justDragged = false;
    if (stackControl.press(e.button === 0 && g.kind === 'folder' ? g.id : null)) {
      e.preventDefault();
      return;
    }
    if (dragCommitting) endCommit();
    if (dragFalling) endFall(); // interrupt an in-flight fall so the press is clean
    // press dim for running apps only — a launch press gets the bounce instead
    if (e.button === 0 && !isSeparator(g) && isRunning(g)) pressedKey = keyOf(g);
    if (e.button !== 0 || !g.pinned) return; // left-drag pinned tiles only
    e.preventDefault(); // suppress WebKit's native image/button drag ghost
    dragPending = { key: keyOf(g), g, startX: e.clientX, startY: e.clientY };
  }

  function followerTransform(x, y, scale = dragScale) {
    return `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%) scale(${scale})`;
  }

  function boundedFollowerPoint(x, y, scale = dragScale) {
    const halfW = ((dragIcon?.separator ? SEP_W : BASE) * scale) / 2;
    const halfH = (BASE * scale) / 2;
    return {
      x: Math.max(halfW, Math.min(window.innerWidth - halfW, x)),
      y: Math.max(halfH, Math.min(window.innerHeight - halfH, y)),
    };
  }

  function placeFollower(x, y, scale = dragScale) {
    const point = boundedFollowerPoint(x, y, scale);
    lastDragX = point.x;
    lastDragY = point.y;
    if (followerEl) followerEl.style.transform = followerTransform(point.x, point.y, scale);
  }

  function startDrag(p, e) {
    dismissThumbs(); // a press on the popup's own icon is spared; a drag is not
    pressedKey = null; // the follower takes over; the hidden face shouldn't stay dimmed
    dragKey = p.key;
    dragHomeIndex = tileIndex(p.key);
    dragTargetIndex = dragHomeIndex;
    dragIcon = isSeparator(p.g) ? { separator: true } : { icon: p.g.icon, initial: initial(p.g) };
    dragFalling = false;
    dragScale = DRAG_FOLLOWER_SCALE;
    const start = boundedFollowerPoint(e.clientX, e.clientY, DRAG_FOLLOWER_SCALE);
    dragX = start.x;
    dragY = start.y;
    placeFollower(e.clientX, e.clientY, DRAG_FOLLOWER_SCALE);
    setReorderDragHeld(true);
    // still the row: freeze magnification + tooltip, plate back to rest
    if (hoverIntentTimer) {
      clearTimeout(hoverIntentTimer);
      hoverIntentTimer = 0;
    }
    hoverInside = false;
    hoverActive = false;
    tooltipVisible = false;
    scales = [];
    cancelZoomRamp();
    if (raf) cancelAnimationFrame(raf), (raf = 0);
    sendPlateW(restingPlateW);
    // full-window input so the drag survives lifting the icon off the pill
    lastInputKey = '';
    sendInput(winW, winH);
  }

  // Abandon before the cursor leaves the enlarged icon-window surface. The top
  // threshold uses the lifted footprint, not the resting size, so a valid drag
  // never presents a follower cropped by the surface boundary.
  function outsideDragZone(x, y) {
    const m = (BASE * DRAG_FOLLOWER_SCALE) / 2 + DRAG_EDGE_SLACK;
    // the interactive dock is the CENTRED pill, not the full-width window — abandon
    // once the cursor leaves the pill band (+ slack) or lifts above it.
    const center = window.innerWidth / 2;
    const half = restingPlateW / 2 + m + DRAG_SAFE_SIDE;
    return y < m || x < center - half || x > center + half;
  }

  function onWinPointerMove(e) {
    const p = dragPending;
    if (!p) return;
    if (dragKey == null) {
      if (Math.hypot(e.clientX - p.startX, e.clientY - p.startY) < DRAG_THRESHOLD) return;
      startDrag(p, e);
    }
    if (outsideDragZone(e.clientX, e.clientY)) {
      abandonDrag(); // cursor left the dock — release instead of click-locking
      return;
    }
    // coalesce: pointermove fires many times per frame — apply once in rAF so
    // the follower moves and the target slot retargets at most once per frame
    dragPX = e.clientX;
    dragPY = e.clientY;
    if (!dragRaf) dragRaf = requestAnimationFrame(applyDrag);
  }

  function applyDrag() {
    dragRaf = 0;
    if (dragKey == null) return;
    placeFollower(dragPX, dragPY);

    const n = displayTiles.length;
    if (n === 0) return;
    const from = dragHomeIndex >= 0 ? dragHomeIndex : tileIndex(dragKey);
    if (from < 0) return;
    // nearest resting slot centre to the cursor, within the pinned range. Variable
    // widths -> a cumulative-centre search instead of a uniform-pitch division.
    const { centers } = restRow(displayTiles);
    const rowX = dragPX - window.innerWidth / 2;
    const maxIdx = Math.min(pinnedCount() - 1, n - 1);
    const current = dragTargetIndex >= 0 ? dragTargetIndex : from;
    let nearest = current;
    let nd = Math.abs(rowX - centers[current]);
    for (let i = 0; i <= maxIdx; i++) {
      const dd = Math.abs(rowX - centers[i]);
      if (dd < nd) {
        nd = dd;
        nearest = i;
      }
    }
    // deadzone: only switch once the new slot is clearly closer (avoids boundary thrash)
    if (nearest !== current && Math.abs(rowX - centers[current]) - nd > 6) {
      dragTargetIndex = nearest;
    }
  }

  // persist the pinned order reached during the drag (Rust rewrites pins.json). Keyed
  // by stable pin `id`, not app_id, so non-app / duplicate pins reorder correctly.
  function persistOrder() {
    const order = displayTiles.filter((g) => g.pinned && g.id).map((g) => g.id);
    // optimistically adopt the new order locally so the reconcile (now driven by
    // canonical `tiles` order) doesn't snap back in the frame before Rust echoes
    const byId = new Map(pins.map((p) => [p.id, p]));
    const reordered = order.map((id) => byId.get(id)).filter(Boolean);
    for (const p of pins) if (!order.includes(p.id)) reordered.push(p);
    pins = reordered;
    toRust({ type: 'reorder', order });
  }

  function springFrames({ durationMs, steps, zeta, omega, frame }) {
    const frames = [];
    for (let i = 0; i <= steps; i++) {
      const p = i / steps;
      const t = p * (durationMs / 1000);
      frames.push({ offset: p, ...frame(dampedSpring(t, zeta, omega), p) });
    }
    return frames;
  }

  function finalSlotCenter(index) {
    // displayTiles is already reordered when this runs (reorderDisplayTile ran first),
    // so restRow gives the tile's true resting centre in the committed layout.
    const centers = restRow(displayTiles).centers;
    return {
      x: window.innerWidth / 2 + (centers[index] ?? 0),
      y: window.innerHeight - PAD_BOTTOM - bottomFill - BASE / 2,
    };
  }

  function commitFrames({ variant, startX, startY, endX, endY, startScale, dir }) {
    const moved = variant === 'moved';
    const durationMs = moved ? 680 : 540;
    const pull = Math.min(1, Math.hypot(startX - endX, startY - endY) / 110);
    const intensity = moved ? Math.max(0.45, pull) : Math.max(0.22, pull);
    const snapDir = dir || Math.sign(startX - endX) || 1;

    return {
      durationMs,
      frames: springFrames({
        durationMs,
        steps: moved ? 82 : 66,
        zeta: moved ? 0.38 : 0.46,
        omega: moved ? 18.5 : 19,
        frame(resp) {
          const x = endX + (startX - endX) * resp;
          const y = endY + (startY - endY) * resp;
          const baseScale = DRAG_REST_SCALE + (startScale - DRAG_REST_SCALE) * resp;
          const stretch = (moved ? 0.14 : 0.055) * intensity * resp;
          const scaleX = 1 + stretch;
          const scaleY = 1 - 0.72 * stretch;
          const skew = (moved ? 5.5 : 1.5) * snapDir * intensity * resp;
          return {
            transform: `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%) scale(${baseScale}) scaleX(${scaleX}) scaleY(${scaleY}) skewX(${skew}deg)`,
          };
        },
      }),
    };
  }

  function onWinPointerUp(e) {
    pressedKey = null;
    if (dragFalling || dragCommitting) return; // a settle is completing — don't hijack it
    const wasDragging = dragKey != null;
    const landedKey = dragKey;
    const requestedIndex = landedKey && dragTargetIndex >= 0 ? dragTargetIndex : -1;
    const homeIndex = dragHomeIndex;
    dragPending = null;
    if (wasDragging && dragRaf) {
      cancelAnimationFrame(dragRaf);
      dragRaf = 0;
      placeFollower(dragPX, dragPY);
    }
    const startX = lastDragX;
    const startY = lastDragY;
    const startScale = dragScale;
    if (!wasDragging) return; // was a click/press, not a drag
    justDragged = true;
    beginDragHandoff();
    const landedIndex = landedKey && requestedIndex >= 0 ? reorderDisplayTile(landedKey, requestedIndex) : -1;
    dragTargetIndex = -1;
    persistOrder();
    const slot = landedIndex >= 0 ? finalSlotCenter(landedIndex) : { x: e.clientX, y: e.clientY };
    const moved = landedIndex !== homeIndex;
    const dir = moved ? (landedIndex > homeIndex ? 1 : -1) : Math.sign(e.clientX - slot.x) || 1;
    commitDrag({
      variant: moved ? 'moved' : 'same',
      startX,
      startY,
      endX: slot.x,
      endY: slot.y,
      startScale,
      dir,
    });
    // Let the row settle at rest after release; normal hover resumes from the
    // next real pointer move instead of jumping in immediately.
    seedCursor(e.clientX);
    hoverInside = true;
    hoverActive = false;
    if (hoverIntentTimer) clearTimeout(hoverIntentTimer), (hoverIntentTimer = 0);
    tooltipVisible = false;
    scales = [];
    cancelZoomRamp();
    sendPlateW(restingPlateW);
    // Keep the full drag region until commitDrag's spring hands the visual back
    // to the real icon. Shrinking here can produce a compositor leave under an
    // elevated release point, which lets auto-hide retract during the landing.
    sendDragAwareInput();
  }

  function commitDrag(options) {
    const el = followerEl;
    if (!el) {
      endCommit();
      return;
    }

    dragCommitting = true;
    const { durationMs, frames } = commitFrames(options);
    if (dragFallAnim) dragFallAnim.cancel();
    dragFallAnim = el.animate(frames, { duration: durationMs, easing: 'linear', fill: 'forwards' });
    dragFallAnim.onfinish = endCommit;
  }

  function endCommit() {
    if (dragFallAnim) {
      const anim = dragFallAnim;
      dragFallAnim = null;
      anim.cancel();
    }
    dragKey = null; // real icon reappears in the committed slot
    dragIcon = null;
    dragCommitting = false;
    dragScale = DRAG_REST_SCALE;
    dragHomeIndex = -1;
    dragTargetIndex = -1;
    lastInputKey = '';
    sendInput(restingPlateW, INPUT_REST_H);
    setReorderDragHeld(false);
    sendMinGeom();
  }

  // Abandon a drag without committing: revert to the pre-drag order and let the
  // follower fall into its home slot, then hand off to the real icon.
  function abandonDrag() {
    if (dragFalling) return; // already falling home
    dragPending = null;
    if (dragRaf) {
      cancelAnimationFrame(dragRaf);
      dragRaf = 0;
      placeFollower(dragPX, dragPY);
    }
    if (dragKey == null) return;

    const from = tileIndex(dragKey);
    dragTargetIndex = dragHomeIndex; // shifted neighbours slide back home

    const idx = dragHomeIndex >= 0 ? dragHomeIndex : Math.max(0, from);
    const homeX = window.innerWidth / 2 + (restRow(displayTiles).centers[idx] ?? 0);
    const homeY = window.innerHeight - PAD_BOTTOM - bottomFill - BASE / 2; // resting icon centre
    const startX = lastDragX;
    const startY = lastDragY;
    const startScale = dragScale;

    dragFalling = true; // enables the shadow-fade CSS

    // Under-damped spring settle sampled into keyframes and run via the Web
    // Animations API, so the transform animates on the compositor (immune to the
    // main-thread flip/reconcile work) instead of a stuttery rAF loop. `resp` is
    // the normalized displacement from home (1 at release -> 0 settled,
    // overshooting/oscillating on the way); a lower zeta leaves more settle bounce.
    const el = followerEl;
    if (!el) {
      endFall();
      return;
    }
    const zeta = DRAG_SPRING_ZETA;
    const omega = DRAG_SPRING_OMEGA;
    const durMs = 650;
    const steps = 60;
    const frames = [];
    for (let i = 0; i <= steps; i++) {
      const t = (i / steps) * (durMs / 1000);
      const resp = dampedSpring(t, zeta, omega);
      const x = homeX + (startX - homeX) * resp;
      const y = homeY + (startY - homeY) * resp;
      const s = DRAG_REST_SCALE + (startScale - DRAG_REST_SCALE) * resp;
      frames.push({ transform: `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%) scale(${s})` });
    }
    if (dragFallAnim) dragFallAnim.cancel();
    dragFallAnim = el.animate(frames, { duration: durMs, easing: 'linear', fill: 'forwards' });
    dragFallAnim.onfinish = endFall;
  }

  function endFall() {
    if (dragFallAnim) {
      dragFallAnim.cancel();
      dragFallAnim = null;
    }
    dragKey = null; // real icon reappears in its home slot; row is already reverted
    dragIcon = null;
    dragFalling = false;
    dragScale = DRAG_REST_SCALE;
    dragHomeIndex = -1;
    dragTargetIndex = -1;
    lastInputKey = '';
    sendInput(restingPlateW, INPUT_REST_H);
    setReorderDragHeld(false);
  }

  function onWinPointerLeave() {
    stackControl.cancelPress();
    pressedKey = null;
    if (menu?.pending) dismissNativeMenu();
    if (dragKey != null && !dragCommitting) abandonDrag(); // cursor left the whole surface
  }

  function onIconClick(g) {
    if (justDragged) {
      justDragged = false;
      return;
    }
    dismissNativeMenu();
    if (!isExiting(g)) primary(g);
  }

  function preventNativeDrag(e) {
    e.preventDefault();
  }

  function onKeydown(e) {
    if (e.key !== 'Escape') return;
    if (stackOpen) { toRust({ type: 'closestack' }); return; }
    if (menu?.pending) {
      e.preventDefault();
      dismissNativeMenu();
      return;
    }
    // the native menu owns its own Escape/dismiss; only drag is ours to abandon
    if (dragKey != null && !dragCommitting) abandonDrag();
  }

  // --- drop-to-pin: an external .desktop dragged onto the dock from the desktop
  // or a file manager. WebKit surfaces cross-app file drops as HTML5 drop events;
  // we forward the URIs to Rust, which validates + pins the installed ones.
  let dropActive = $state(false);
  let dropGapIndex = $state(null); // where the incoming icon lands (row parts here)
  let dropDepth = 0; // dragenter/leave depth so the glow persists while held still
  let dropSettling = false; // holding the gap open until the dropped tile arrives
  let dropSettleTimer = 0;
  let pendingDropPinIds = [];
  let pendingDropHoverX = null; // cursor x to resolve once the real pinned tile lands
  let flashKeys = $state({}); // render keys to zoom-flash (already-pinned feedback)
  const flashTimers = new Map();

  // Quick zoom-flash on an already-pinned icon so a redundant drop is acknowledged.
  function flashPinned(appId) {
    if (!appId) return;
    const candidates = displayTiles.filter((g) => g.pinned && (g.app_id === appId || g.folder_path === appId));
    const targets = candidates.filter((g) => !g.match_spec);
    const keys = (targets.length ? targets : candidates)
      .map(keyOf)
      .filter(Boolean);
    for (const key of keys.length ? keys : [appId]) {
      flashKeys = setKeyFlag(flashKeys, key, false); // restart if mid-flash
      requestAnimationFrame(() => {
        flashKeys = setKeyFlag(flashKeys, key, true);
        if (flashTimers.has(key)) clearTimeout(flashTimers.get(key));
        flashTimers.set(
          key,
          window.setTimeout(() => {
            flashTimers.delete(key);
            flashKeys = setKeyFlag(flashKeys, key, false);
          }, 460),
        );
      });
    }
  }

  const plateWidthOf = (tiles) => restRow(tiles).total + 2 * PADX;
  let visualTiles = $derived.by(() => {
    if (startupDone || !startupRevealKeys) return displayTiles;
    const byKey = new Map(displayTiles.map((g) => [keyOf(g), g]));
    return startupRevealKeys.map((key) => byKey.get(key)).filter(Boolean);
  });
  // External drops add a real placeholder slot. Internal reorders keep this row
  // stable and preview the target with compositor transforms, then commit the
  // actual display order once on release.
  let renderTiles = $derived.by(() => {
    if (dropGapIndex == null) return visualTiles;
    const list = visualTiles.slice();
    list.splice(Math.max(0, Math.min(list.length, dropGapIndex)), 0, { placeholder: true });
    return list;
  });
  const renderKey = (g) => (g.placeholder ? '__dropgap__' : keyOf(g));
  let dropRingW = $derived(plateWidthOf(renderTiles));
  // resting row width (sum of base widths, incl. any drop placeholder) as a number,
  // so the layout effect re-runs on add/remove but not on a same-width reorder.
  let layoutRestW = $derived(restRow(renderTiles).total);

  function freezeForDrop() {
    tooltipVisible = false;
    scales = []; // no cursor magnification during an external drag
    cancelZoomRamp();
    if (raf) cancelAnimationFrame(raf), (raf = 0);
  }

  function openDropGap(clientX) {
    // the layout effect (keyed on visual tile count) grows the window + plate to
    // fit the opening slot, so we only track where the gap goes.
    dropGapIndex = dropIndex(clientX);
  }

  function closeDropGap() {
    if (dropSettleTimer) clearTimeout(dropSettleTimer), (dropSettleTimer = 0);
    dropSettling = false;
    pendingDropPinIds = [];
    pendingDropHoverX = null;
    dropGapIndex = null; // layout effect shrinks the window + plate back
  }

  function droppedPinsPresent(nextTiles) {
    return pendingDropPinIds.length > 0 &&
      pendingDropPinIds.every((id) => nextTiles.some((g) => g.id === id));
  }

  function finishDropLanding(nextTiles) {
    dropSettling = false;
    if (dropSettleTimer) clearTimeout(dropSettleTimer), (dropSettleTimer = 0);
    pendingDropPinIds = [];
    dropGapIndex = null;
    if (pendingDropHoverX == null) return;
    seedCursor(pendingDropHoverX);
    pendingDropHoverX = null;
    hoverInside = true;
    hoverActive = true;
    setZoomTarget(1); // the drop zeroed the envelope; ease it back in under the cursor
    applyHoverForTiles(nextTiles);
  }

  // Hold the gap open (as an empty reserved slot) after a drop until the pinned
  // tile arrives to fill it; a fallback closes it if nothing pins.
  function beginDropSettle() {
    dropSettling = true;
    pendingDropPinIds = [];
    if (dropSettleTimer) clearTimeout(dropSettleTimer);
    dropSettleTimer = window.setTimeout(() => {
      dropSettleTimer = 0;
      dropSettling = false;
      closeDropGap();
    }, 400);
  }

  function onExtDragEnter(e) {
    e.preventDefault();
    dropDepth += 1;
    dropActive = true;
    dismissThumbs(); // an external drop owns the row geometry now
    freezeForDrop();
    openDropGap(e.clientX);
  }
  function onExtDragOver(e) {
    // must preventDefault to allow the drop (and stop WebKit navigating to it)
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    openDropGap(e.clientX);
  }
  function onExtDragLeave() {
    dropDepth = Math.max(0, dropDepth - 1);
    if (dropDepth === 0) {
      dropActive = false;
      closeDropGap();
    }
  }

  // Pull file:// URIs out of a uri-list / plain / html payload.
  function extractUris(text) {
    const out = new Set();
    if (text) {
      for (const line of text.split(/\r?\n/)) {
        const s = line.trim();
        if (s && !s.startsWith('#') && /^[a-z][a-z0-9+.-]*:\/\//i.test(s)) out.add(s);
      }
      // html representation (Dolphin/Plasma include <a href="file://...">); the
      // uri can appear as link text too, so stop at < and > (not just >)
      const re = /file:\/\/[^"'\s<>)]+/gi;
      let m;
      while ((m = re.exec(text))) out.add(m[0]);
    }
    return [...out];
  }

  // insert position among the pinned tiles for a drop at clientX (0..pinnedCount).
  // While dragging, the row shows n+1 slots (the gap included) centred in the
  // grown window, so the centre index is n/2 — using (n-1)/2 would land the gap
  // half a slot left of the cursor.
  function dropIndex(clientX) {
    // insertion index among the pinned tiles = how many pinned resting centres sit
    // left of the cursor (cumulative-centre aware, so separators count correctly).
    const { centers } = restRow(displayTiles);
    const pc = pinnedCount();
    let idx = 0;
    for (let i = 0; i < pc && i < centers.length; i++) {
      if (window.innerWidth / 2 + centers[i] < clientX) idx = i + 1;
      else break;
    }
    return Math.max(0, Math.min(pc, idx));
  }

  function submitDrop(uris, clientX) {
    if (!uris.length) return;
    toRust({ type: 'pindrop', uris, at: dropIndex(clientX) });
  }

  function onExtDrop(e) {
    e.preventDefault();
    dropDepth = 0;
    dropActive = false; // glow/mark off, but hold the reserved slot till the tile lands
    const x = e.clientX; // captured now; the getAsString callbacks fire later
    // Hold hover until the real pinned tile replaces the placeholder. Otherwise the
    // old slot that made room for the drop gets one stale tooltip/scale frame.
    seedCursor(x);
    pendingDropHoverX = x;
    hoverInside = true;
    hoverActive = false;
    tooltipVisible = false;
    scales = [];
    cancelZoomRamp();
    if (raf) cancelAnimationFrame(raf), (raf = 0);
    const dt = e.dataTransfer;
    if (!dt) {
      closeDropGap();
      return;
    }
    beginDropSettle();

    // WebKitGTK frequently returns '' from getData() for external uri-list drops
    // even though the type is advertised. Read the string items asynchronously —
    // a different path that does deliver the data.
    const items = Array.from(dt.items || []).filter((it) => it.kind === 'string');
    if (items.length === 0) {
      const raw =
        dt.getData('text/uri-list') || dt.getData('text/html') || dt.getData('text/plain') || '';
      submitDrop(extractUris(raw), x);
      return;
    }
    let pending = items.length;
    let combined = '';
    for (const it of items) {
      it.getAsString((s) => {
        if (s) combined += s + '\n';
        if (--pending === 0) submitDrop(extractUris(combined), x);
      });
    }
  }

  // Scroll over a grouped icon to cycle through its windows. Accumulate wheel
  // delta so one notch = one step (and trackpad jitter doesn't over-cycle).
  function cycleWindows(g, e) {
    const ws = g.windows;
    if (ws.length < 2) return;
    e.preventDefault();
    // scrolling the popup's own group keeps it up — the active outline tracks
    // the cycle live via spec updates; any other group's popup is stale
    if (thumbs && thumbs.key !== keyOf(g)) dismissThumbs();
    const key = keyOf(g);
    if (key !== wheelKey) {
      wheelKey = key;
      wheelAccum = 0;
    }
    // cap so one fast trackpad flick can't queue up several steps
    wheelAccum += e.deltaY;
    wheelAccum = Math.max(-WHEEL_STEP * 1.5, Math.min(WHEEL_STEP * 1.5, wheelAccum));
    if (Math.abs(wheelAccum) < WHEEL_STEP) return;
    const now = performance.now();
    if (now - lastWheelAt < WHEEL_COOLDOWN_MS) return; // rate-limit
    lastWheelAt = now;
    const dir = wheelAccum > 0 ? 1 : -1;
    wheelAccum = 0;
    const active = ws.findIndex((w) => w.active);
    const from = active === -1 ? 0 : active;
    const target = ws[(from + dir + ws.length) % ws.length];
    toRust({ type: 'activate', uuid: target.uuid });
  }

  function dockPointer(node) {
    // Hover coordinates come from the whole document, not this element's box. The
    // compositor's input region — the silhouette the host now tests motion against —
    // is INPUT_HOVER_H tall, which is `bottomFill` taller than `.dock` (both are
    // bottom-anchored, so the extra height is headroom at the TOP). A pointer in that
    // band is still on the dock to the compositor and to the host, but `.dock` has
    // already fired its mouseleave and receives no further moves: cursorX froze and
    // the row stayed magnified at a stale position until the pointer left the region
    // entirely (measured 4.2s, `domMoveAgo` climbing while the host still had live
    // coordinates). Listening at the root keeps both halves talking about one area.
    // Only the hover pair moves — press/click/wheel/contextmenu stay on the dock.
    const root = node.ownerDocument.documentElement;
    root.addEventListener('mousemove', magnify, { passive: true });
    root.addEventListener('mouseleave', onDockMouseLeave);
    node.addEventListener('pointerdown', onDockPointerDown);
    node.addEventListener('click', onDockClick);
    node.addEventListener('wheel', onDockWheel, { passive: false });
    node.addEventListener('contextmenu', onDockContextMenu);
    node.addEventListener('dragstart', preventNativeDrag);

    return {
      destroy() {
        root.removeEventListener('mousemove', magnify);
        root.removeEventListener('mouseleave', onDockMouseLeave);
        node.removeEventListener('pointerdown', onDockPointerDown);
        node.removeEventListener('click', onDockClick);
        node.removeEventListener('wheel', onDockWheel);
        node.removeEventListener('contextmenu', onDockContextMenu);
        node.removeEventListener('dragstart', preventNativeDrag);
      },
    };
  }

  // Launch bounce that finishes its current cycle before stopping. When the app
  // appears mid-bounce, `bounceLinger` keeps the class on until the next
  // animation-iteration boundary (the rest pose), so it never snaps mid-air.
  const shouldBounce = (g) =>
    (isLaunching(g) || Boolean(bounceLinger[keyOf(g)])) &&
    !isExiting(g) &&
    dragKey !== keyOf(g);

  function onBounceIteration(g) {
    const key = keyOf(g);
    if (key && bounceLinger[key]) bounceLinger = setKeyFlag(bounceLinger, key, false);
  }
</script>

<svelte:window
  onkeydown={onKeydown}
  onpointermove={onWinPointerMove}
  onpointerup={onWinPointerUp}
  onpointercancel={onWinPointerLeave}
  onpointerleave={onWinPointerLeave}
  onresize={recenterRow}
  ondragenter={onExtDragEnter}
  ondragover={onExtDragOver}
  ondragleave={onExtDragLeave}
  ondrop={onExtDrop}
/>

<div
  bind:this={dockEl}
  class={`dock b-${bounceVariant}`}
  class:startup-done={startupDone}
  class:magnifying
  class:startup-reveal={startupReveal}
  class:visibility-hidden={dockHidden}
  class:debug
  style={`--base: ${BASE}px; --face-max: ${FACE_MAX}px; --gap: ${GAP}px; --pad-x: ${PADX}px; --pad-bottom: ${PAD_BOTTOM}px; --indicator-size: ${GEOMETRY.indicatorSize}px; --indicator-bottom: ${GEOMETRY.indicatorBottom}px; --zoom-mul: ${(1 + BUMP).toFixed(4)}; --counter-badge-size: ${surfaceSettings.counter_badge.size}px; --counter-badge-font-size: ${surfaceSettings.counter_badge.font_size}px; --counter-badge-background: ${surfaceSettings.counter_badge.background_color}; --counter-badge-text: ${surfaceSettings.counter_badge.text_color}; --counter-badge-outline: ${surfaceSettings.counter_badge.outline_color}; --tooltip-bottom: ${TOOLTIP_BOTTOM + bottomFill}px; --tooltip-pad-x: ${TOOLTIP_PAD_X}px; --tooltip-pad-y: ${TOOLTIP_PAD_Y}px; --icon-shadow-filter: ${iconShadowFilter}; --ico-shadow-filter: ${iconShadowFilterMag}; --drag-follower-lift-filter: ${dragFollowerLiftFilter}; --bottom-fill: ${bottomFill}px; --sep-w: ${SEP_W}px; --visibility-edge-gap: ${VISIBILITY_EDGE_GAP}px; --visibility-duration: ${behaviorSettings.visibility?.animation_ms ?? 220}ms;`}
  use:dockPointer
  style:--counter-badge-asterisk-size={`${surfaceSettings.counter_badge.asterisk_size}px`}
>
  <div
    class="row"
    class:sliding={slideReady}
    class:handoff={dragHandoff}
    role="list"
    style={`--row-cx: ${rowCx}px;`}
  >
    {#each renderTiles as g, i (renderKey(g))}
      <span
        class="icon-slot"
        class:drop-gap={g.placeholder}
        class:separator={isSeparator(g)}
        role="listitem"
        animate:flip={{ duration: startupDone && dragKey == null ? 180 : 0 }}
      >
        {#if g.placeholder}
          {#if dropActive}<span class="drop-gap-mark"></span>{/if}
        {:else if isSeparator(g)}
          <!-- ZPR-26: narrow divider; reuses .icon's transform (spread/reorder/drag)
               and the icon startup-reveal path, but renders a line and has no
               click/launch/tooltip/window binding -->
          {#if startupRenderIcons}
          <button
            class="icon sep"
            class:dragging={dragKey === keyOf(g)}
            aria-label="Separator"
            style={iconStyle(i, g)}
            oncontextmenu={(e) => openDockMenu(e, g)}
            onpointerdown={(e) => onIconPointerDown(g, e)}
          >
            <span class="icon-enter startup-reveal-icon">
              <span class="sep-line" aria-hidden="true"></span>
            </span>
          </button>
          {:else}
            <span class="startup-slot" aria-hidden="true"></span>
          {/if}
        {:else if startupRenderIcons}
        <button
          class="icon"
          use:iconRasterMode={{ base: BASE, scale: scales[i] ?? 1, dpr: deviceScale }}
          class:active={isActive(g)}
          class:running={isRunning(g)}
          class:minimized={allMinimized(g)}
          class:idle={!isRunning(g)}
          class:stack-close={g.kind === 'folder' && stackPin === g.id}
          class:launching={isLaunching(g)}
          class:entering={isEntering(g)}
          class:exiting={isExiting(g)}
          class:dragging={dragKey === keyOf(g)}
          class:pressed={pressedKey === keyOf(g)}
          aria-label={g.kind === 'folder' && stackPin === g.id ? `Close ${g.stack?.view === 'grid' ? 'Grid' : 'Fan'} — ${g.name}` : g.name}
          style={iconStyle(i, g)}
          onclick={() => onIconClick(g)}
          oncontextmenu={(e) => openMenu(g, e)}
          onauxclick={(e) => auxclick(g, e)}
          onwheel={(e) => cycleWindows(g, e)}
          onpointerdown={(e) => onIconPointerDown(g, e)}
        >
          <span class="icon-face">
            <span class="icon-enter startup-reveal-icon">
                <span
                  class="launch-visibility-track"
                  class:compensating={shouldBounce(g)}
                  use:launchVisibilityTrack={shouldBounce(g)}
                >
                  <span
                    class="icon-bounce"
                    class:bouncing={shouldBounce(g)}
                    class:flashing={flashKeys[keyOf(g)]}
                    onanimationiteration={() => onBounceIteration(g)}
                  >
                    {#if g.icon}
                      <!-- canvas, not <img>: the pixels come from an ImageBitmap this
                           page owns, so WebKit never re-decodes the icon on a repaint
                           (see iconBitmap — that decode was the reveal stall). -->
                      <canvas
                        class="ico"
                        class:stack-base={g.kind === 'folder'}
                        role="img"
                        aria-label={g.name}
                        use:iconCanvas={{ src: g.icon, i }}
                      ></canvas>
                    {:else}
                      <span class="fallback" class:stack-base={g.kind === 'folder'}>{initial(g)}</span>
                    {/if}
                    {#if g.kind === 'folder'}
                      <!-- The close arrow, always rastered so opening its stack
                           cross-fades instead of waiting on a paint. -->
                      <canvas
                        class="ico stack-arrow"
                        aria-hidden="true"
                        use:iconCanvas={{ src: stackCloseIconUrl, i }}
                      ></canvas>
                    {/if}
                    {#if g.windows.length > 1}
                      {@const badgeLabel = counterBadgeLabel(g.windows.length, surfaceSettings.counter_badge)}
                      <!-- Keep the wrapper's pixel-snap offsets while hidden. -->
                      <span class="count-scale" hidden={badgeLabel === null} aria-hidden="true">
                        <span class="count" class:asterisk={badgeLabel === '*'}>
                          {#if badgeLabel === '*'}
                            <svg class="count-asterisk" xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                              <path d="M12 5v14" />
                              <path d="m18.065 8.496-12.125 7" />
                              <path d="m5.94 8.504 12.125 7" />
                            </svg>
                          {:else}
                            <span class="count-label">{badgeLabel ?? ''}</span>
                          {/if}
                        </span>
                      </span>
                    {/if}
                  </span>
                </span>
            </span>
          </span>
        </button>
        {:else}
          <span class="startup-slot" aria-hidden="true"></span>
        {/if}
      </span>
    {/each}
    {#if displayTiles.length === 0 && startupDone}
      <span class="empty">no windows</span>
    {/if}
  </div>
  <div class="tooltip-track" style={`--tooltip-x: ${tooltipX.toFixed(2)}px;`} aria-hidden="true">
    <div class="tooltip" class:visible={tooltipVisible} bind:this={tooltipEl}>
      <span class="tooltip-label">{tooltipName}</span>
    </div>
  </div>
  {#if presentationNotice}
    <div class="presentation-notice-overlay" aria-live="polite">
      <div class="presentation-notice">{presentationNotice}</div>
    </div>
  {/if}
  {#if debug}
    <!-- ZPR-10 debug: red = last input region (captured pixels); blue = the strip
         where a pointer routes to the icon column above it. -->
    <div class="dbg dbg-input" style={`width: ${dbgInputW}px; height: ${dbgInputH}px;`} aria-hidden="true"></div>
    <div class="dbg dbg-strip" style={`width: ${dbgInputW}px; height: ${PAD_BOTTOM + bottomFill}px;`} aria-hidden="true"></div>
  {/if}
</div>

<!-- Keep the follower OUTSIDE .dock. The streamed visibility slide permanently
     promotes .dock with will-change:transform, which makes it a containing block for
     fixed descendants even while its computed transform is none. The drag coordinates
     and spring frames are viewport client coordinates, so nesting the follower there
     rebases them and places the visual off-screen. -->
{#if dragIcon}
  <div
    bind:this={followerEl}
    class="drag-follower"
    class:sep={dragIcon.separator}
    class:falling={dragFalling || dragCommitting}
    style={`--base: ${BASE}px; --sep-w: ${SEP_W}px; --icon-shadow-filter: ${iconShadowFilter}; --drag-follower-lift-filter: ${dragFollowerLiftFilter}; transform: ${followerTransform(dragX, dragY, dragScale)};`}
    aria-hidden="true"
  >
    {#if dragIcon.separator}
      <span class="sep-line" aria-hidden="true"></span>
    {:else if dragIcon.icon}
      <img src={dragIcon.icon} alt="" draggable="false" />
    {:else}
      <span class="fallback">{dragIcon.initial}</span>
    {/if}
  </div>
{/if}

<style>
  .dock {
    position: relative;
    display: flex;
    align-items: flex-end;
    /* ZPR-29: full width, deliberately. As a content-sized flex item this was
       left-anchored (#app is flex-start) while the row is transform-centred, which
       made every box derived from it asymmetric — it covered everything LEFT of the
       pill but ended at the outermost icon on the right. Placement is still the
       row's transform alone, so this must not centre its children.
       The magnification keep-zone is NOT this box: it is the compositor's input
       region, which is `bottomFill` taller. The hover listeners live on the document
       (see dockPointer) and the host arbitrates the real boundary — a keep-zone that
       ended at this element's top edge froze the row at a stale cursor. */
    width: 100%;
    justify-content: flex-start;
    overflow: visible;
    -webkit-user-select: none;
    user-select: none;
    -webkit-user-drag: none;
    /* Keep the shown dock's actual transform at none. The permanent layer hint
       below still creates a containing block, so viewport-coordinate overlays
       such as the drag follower must remain siblings rather than descendants. */
    /* The visibility slide is JS-driven (one clock, streamed to the native
       plate) — a transition here would filter, and lag, the ramp's frames.
       Permanent will-change keeps the layer alive so the slide's end does
       not demote-and-reraster right as the dock lands. */
    will-change: transform;
  }
  .dock.visibility-hidden {
    pointer-events: none;
    /* The dock keeps its original hidden rest. A separate transform wrapper
       parks only live launch bounces below it; opacity/visibility suppression
       here can corrupt WebKitGTK/KWin compositing across later reveal cycles. */
    transform: translate3d(0, calc(100% + var(--visibility-edge-gap)), 0);
  }
  /* ZPR-10 debug overlays (window.__dockDebug(true)) */
  .dbg {
    position: fixed;
    left: 50%;
    bottom: 0;
    transform: translateX(-50%);
    pointer-events: none;
    z-index: 90;
  }
  .dbg-input {
    outline: 1px solid rgba(255, 60, 60, 0.9);
    background: rgba(255, 60, 60, 0.08);
  }
  .dbg-strip {
    outline: 1px dashed rgba(70, 150, 255, 0.95);
    background: rgba(70, 150, 255, 0.14);
  }
  .dock.debug .row {
    outline: 1px solid rgba(255, 0, 255, 0.7);
  }
  .dock.debug :global(.icon-slot) {
    outline: 1px dashed rgba(0, 220, 220, 0.7);
  }
  .dock.debug :global(.icon-face) {
    outline: 1px solid rgba(60, 255, 60, 0.9);
  }
  /* the frosted plate is a separate compositor-blurred window, not drawn here */
  .row {
    position: relative;
    z-index: 1;
    display: flex;
    gap: var(--gap);
    align-items: flex-end;
    /* ZPR-10: the extra bottom padding re-floats the icons to their resting height
       (the window now reaches the screen edge) AND extends the row's hover/hit box
       — which is centred by the transform below, unlike .dock's left-anchored box —
       down through the floating gap to the edge, as one solid strip (no gaps → no
       hover jitter). */
    padding: 0 var(--pad-x) calc(var(--pad-bottom) + var(--bottom-fill));
    /* #app does NOT centre — this transform is the sole horizontal placement, so a
       width change slides the row (transition below) instead of teleporting it */
    transform: translateX(var(--row-cx, 0px));
    will-change: transform;
  }
  .dock:not(.startup-done) .row {
    pointer-events: none;
    transition: none;
  }
  .row.sliding {
    transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .row.handoff .icon {
    transition: none;
  }

  .tooltip-track {
    position: absolute;
    z-index: 2;
    left: 0;
    bottom: var(--tooltip-bottom);
    pointer-events: none;
    transform: translate3d(var(--tooltip-x), 0, 0);
    will-change: transform;
  }
  .tooltip {
    position: relative;
    isolation: isolate;
    display: block;
    width: max-content;
    max-width: 340px;
    padding: var(--tooltip-pad-y) var(--tooltip-pad-x);
    box-sizing: border-box;
    border-radius: 6px;
    background: transparent;
    color: rgba(255, 255, 255, 0.85);
    box-shadow: none;
    font-size: 14px;
    font-variation-settings: 'opsz' 19;
    corner-shape: superellipse(3);
    font-weight: 660;
    letter-spacing: -0.2px;
    line-height: 18px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    transform: translateX(-50%);
  }
  .tooltip-label {
    position: relative;
    z-index: 1;
  }
  .tooltip.visible {
    opacity: 0;
  }
  .presentation-notice-overlay {
    position: fixed;
    z-index: 6;
    left: 50%;
    width: min(420px, calc(100vw - 24px));
    bottom: calc(var(--bottom-fill) + var(--pad-bottom));
    display: flex;
    justify-content: center;
    align-items: center;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .presentation-notice {
    max-width: min(396px, calc(100vw - 24px));
    overflow: hidden;
    padding: 8px 12px;
    border-radius: 6px;
    background: rgba(28, 28, 30, 0.94);
    color: #ffb0b0;
    font-size: 12px;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .icon-slot {
    position: relative;
    display: flex;
    flex: 0 0 var(--base);
    align-items: center;
    justify-content: center;
    width: var(--base);
    height: var(--base);
  }
  /* ZPR-26: separators occupy a narrow slot, not an icon-width one */
  .icon-slot.separator {
    flex: 0 0 var(--sep-w);
    width: var(--sep-w);
  }
  .icon.sep {
    width: var(--sep-w);
  }
  /* the divider itself: a soft vertical line centred in the slot, spanning the
     resting icon height. Drawn by us for now; a user SVG variant comes later. */
  .sep-line {
    width: 2px;
    height: calc(var(--base) * 0.8);
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.22);
    pointer-events: none;
  }
  /* hide the source line while its follower stands in (mirrors .icon-face on icons) */
  .icon.sep.dragging .sep-line {
    opacity: 0;
  }
  .drag-follower.sep {
    width: var(--sep-w);
    /* centre the divider on the cursor (the img/fallback fill 100%, but the thin
       sep-line needs explicit centring or it sits in the box corner — invisible) */
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .startup-slot {
    width: 100%;
    height: 100%;
    opacity: 0;
  }
  /* placeholder slot the icons part around to reveal where the drop lands */
  .drop-gap-mark {
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    border-radius: 12px;
    border: 2px solid rgba(255,255,255,0.1);
    background: rgba(255,255,255,0.06);
  }
  .icon {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--base); /* fixed box = BASE; transform does the zoom + spread */
    height: var(--base);
    padding: 0;
    border-radius: 12px;
    border: none;
    background: transparent;
    cursor: default;
    overflow: visible;
    transform: translate3d(calc(var(--tx, 0px) + var(--drag-shift, 0px)), 0, 0);
    transform-origin: center bottom;
    /* This transition animates the transform's OTHER two jobs: the reorder
       drag-shift, and the resting-position slide when a tile enters or leaves the
       row. It is switched off while magnifying (see .dock.magnifying below) —
       there the JS envelope is the animation and this only lags it. */
    transition: transform 110ms ease-out;
    will-change: transform;
    -webkit-user-select: none;
    user-select: none;
    -webkit-user-drag: none;
  }
  /* While the magnification is running, the JS envelope IS the animation: recompute
     writes --tx and --ico-scale every frame at the display's rate. A CSS transition on
     top is retargeted before it can finish, which makes it a first-order lag (~62ms)
     rather than the 110ms ease it reads as — it filtered the ramp's shape, swallowed
     the ZOOM_IN_MS/ZOOM_OUT_MS tuning, and left the icons trailing the plate, which
     never had it. The transitions above stay for every other use of these transforms. */
  .dock.magnifying .icon,
  .dock.magnifying .ico,
  .dock.magnifying .icon-face {
    transition: none;
  }
  .icon.exiting {
    pointer-events: none;
  }
  /* real tile hidden mid-drag; the floating follower stands in for it */
  .icon.dragging {
    pointer-events: none;
  }
  .icon.dragging .icon-face {
    opacity: 0;
  }
  .drag-follower {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 60;
    width: var(--base);
    height: var(--base);
    pointer-events: none;
    filter: var(--drag-follower-lift-filter, none);
    /* moved via transform on its own layer so it doesn't relayout/leave trails */
    will-change: transform;
  }
  /* spring settle: the transform is driven by JS-sampled keyframes; here we only
     fade the lift shadow out as it lands (ease-in: lingers, then fades). */
  .drag-follower.falling {
    transition: filter 340ms ease-in;
    filter: none;
  }
  .drag-follower img,
  .drag-follower .fallback {
    width: 100%;
    height: 100%;
    object-fit: contain;
    -webkit-user-drag: none;
  }
  .drag-follower img {
    filter: var(--icon-shadow-filter, none);
  }
  .icon-face {
    position: absolute;
    left: 50%;
    bottom: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--icon-size, var(--base));
    height: var(--icon-size, var(--base));
    /* the visual face is the hit target: clicks on the whole zoomed icon
       bubble up to the button (which owns onclick), not just the 50px box */
    pointer-events: auto;
    transform: translateX(-50%);
    transform-origin: center bottom;
    /* Same deal as .ico: only for the abrupt resets, off while magnifying. This one
       also kept the HIT target lagging the visible icon. See .dock.magnifying. */
    transition:
      width 110ms ease-out,
      height 110ms ease-out;
    will-change: width, height;
  }
  .icon-enter,
  .launch-visibility-track,
  .icon-bounce {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    pointer-events: none;
    will-change: transform, opacity;
    -webkit-user-drag: none;
  }
  .launch-visibility-track.compensating {
    /* Separate from .icon-bounce so the visibility correction composes with,
       rather than restarts or rewrites, the running launch animation. */
    will-change: transform;
  }
  .icon-enter {
    box-sizing: content-box;
    padding: 20px;
    margin: -20px;
    transform-origin: center;
  }
  .dock:not(.startup-done) .icon-enter {
    opacity: 0;
    transform: translate3d(0, 14px, 0) scale(0.82);
  }
  .icon.entering .icon-enter {
    animation: icon-enter 460ms linear both;
  }
  .icon.exiting .icon-enter {
    animation: icon-exit 300ms cubic-bezier(0.4, 0, 0.6, 1) both;
  }
  .icon-bounce.bouncing {
    transform-origin: center bottom;
    will-change: transform;
  }
  /* already-pinned feedback: a quick zoom pulse when a redundant drop lands */
  .icon-bounce.flashing {
    animation: pin-flash 460ms cubic-bezier(0.3, 0, 0.2, 1);
  }
  @keyframes pin-flash {
    0% {
      transform: scale(1);
    }
    30% {
      transform: scale(1.28);
    }
    62% {
      transform: scale(0.94);
    }
    100% {
      transform: scale(1);
    }
  }
  /* launch-bounce variants — see `bounceVariant` in the script */
  .dock.b-a .icon-bounce.bouncing {
    animation: launch-bounce-a 600ms linear infinite;
  }
  .dock.b-c .icon-bounce.bouncing {
    animation: launch-bounce-c 940ms cubic-bezier(0.3, 0, 0.3, 1) infinite;
  }
  .dock.b-m .icon-bounce.bouncing {
    animation: launch-bounce-m 1120ms linear infinite;
  }
  /* Rasterize the icon (and its drop-shadow filter) ONCE at the fixed max-zoom size
     (--face-max), then GPU-scale it DOWN to the current magnified size via --ico-scale
     (always <= 1, so it stays crisp). This avoids resizing width/height every frame,
     which re-rasterizes the SVG and re-blurs the two drop-shadows per frame — the cost
     that capped magnification well under the display refresh. Absolute + bottom-anchored
     so the icon sits on the shelf; .icon-face still tracks the visual size (for badge,
     spread, enter/bounce), but with no re-rastering content the box reflow is cheap. */
  .ico {
    box-sizing: border-box;
    position: absolute;
    left: 50%;
    bottom: 0;
    width: var(--face-max);
    height: var(--face-max);
    object-fit: contain;
    /* --snap-x/y (see snapRestPhase) rides through the zoom too: it is measured
       at rest, but dropping it here would make the magnifying->rest handoff a
       one-frame sub-pixel jump — the ramp's last frame unsnapped, the first
       resting frame snapped. Constant during the ramp, so it reads as nothing. */
    transform: translate3d(var(--snap-x, 0px), var(--snap-y, 0px), 0) translateX(-50%)
      scale(var(--ico-scale, 1));
    transform-origin: center bottom;
    /* Only for the abrupt resets (drag start, hide) that zero `scales` in
       one frame; the magnification itself is the JS envelope. See .dock.magnifying. */
    transition: transform 110ms ease-out;
    will-change: transform;
    -webkit-user-select: none;
    user-select: none;
    -webkit-user-drag: none;
    pointer-events: none;
  }
  /* Icons within half a device pixel of rest enter this path; they stay here
     until growth exceeds one device pixel. The action owns that hysteresis.
     Switching to FACE_MAX for invisible growth needlessly resamples edge icons.
     At rest the FACE_MAX box costs an upsample (mip -> box) and a GPU minify
     (box -> screen) that cancel in size but not in sharpness. Resting is the state
     that gets stared at, so drop both: the box IS the visual size and the canvas
     backing is exactly its device pixels, which is the same one-resample path the
     engine gives a plain <img>. The FACE_MAX box comes back for the magnification,
     where per-frame layout would be the expensive thing (see Fix 2 in
     docs/high-refresh-rendering.md) and the motion hides the difference. Geometry
     is identical in both states — `--icon-size` is the rendered size — so the
     hand-off at the start and end of a hover is invisible. */
  .dock:not(.magnifying) .ico,
  .icon:global(.resting-raster) .ico {
    width: var(--icon-size, var(--base));
    height: var(--icon-size, var(--base));
    /* --snap-x/y: the measured sub-pixel correction that parks the resting raster
       on the device grid (see snapRestPhase). The magnifying transform carries the
       same vars, so this state is transform-continuous with the ramp's last frame. */
    transform: translate3d(var(--snap-x, 0px), var(--snap-y, 0px), 0) translateX(-50%);
    /* No transition here, or the hand-off out of a magnification ANIMATES: the box
       snaps to the visual size in one style pass while `transform` still carries
       the shrink-to-fit scale, and the 110ms ease then grows the icon from 56% back
       to 100% — measured as a 33px -> 60px pulse one frame after the ramp landed.
       The transform is constant in this state, so there is nothing to ease anyway. */
    transition: none;
  }
  .icon .ico {
    filter: var(--ico-shadow-filter, none);
  }
  /* Folder tile <-> close arrow cross-fade while its stack is open. Opacity only,
     and specific enough to beat the magnifying/rest rules that turn .ico's
     transform transition off; a click almost always lands mid-magnification.
     A transition comes from the state being entered: visibility flips at once
     when fading in, and only after the fade when fading out, so the hidden
     raster leaves painting without cutting its fade short. */
  .dock .icon .ico.stack-base,
  .dock .icon .fallback.stack-base,
  .dock .icon.stack-close .ico.stack-arrow {
    opacity: 1;
    visibility: visible;
    transition: opacity var(--stack-fade, 180ms) ease-out, visibility 0s;
  }
  .dock .icon .ico.stack-arrow,
  .dock .icon.stack-close .ico.stack-base,
  .dock .icon.stack-close .fallback.stack-base {
    opacity: 0;
    visibility: hidden;
    transition: opacity var(--stack-fade, 180ms) ease-out, visibility 0s linear var(--stack-fade, 180ms);
  }
  /* macOS-style press feedback: darken the icon art while the press is down.
     On its own wrapper, NOT chained onto the shadow var — `none brightness()`
     is an invalid filter list, so a chained rule silently dies when shadows
     are off. Deliberately no transition — animating filter re-blurs the
     drop-shadow every frame (see .ico above); a press re-rasters once. */
  .icon.pressed .icon-bounce {
    filter: brightness(0.72);
  }
  .fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: 12px;
    font-size: 20px;
    font-weight: 600;
    color: white;
    background: rgba(255, 255, 255, 0.14);
  }
  /* All apps stay at full opacity; the dot alone signals running/active.
     Do not add mix-blend-mode: plus-lighter here: this WebKit icon surface
     cannot blend against the separate native plate surface beneath it. */
  .icon::after {
    content: '';
    position: absolute;
    left: 50%;
    bottom: var(--indicator-bottom);
    width: var(--indicator-size);
    height: var(--indicator-size);
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.45);
    opacity: 0;
    transform: translateX(-50%) scale(0.35);
    transform-origin: center;
    transition:
      opacity 180ms ease,
      transform 220ms cubic-bezier(0.2, 0.9, 0.25, 1.35),
      background 220ms ease,
      box-shadow 220ms ease;
  }
  .icon.running::after {
    opacity: 1;
    transform: translateX(-50%) scale(1);
  }
  .icon.active::after {
    width: var(--indicator-size);
    height: var(--indicator-size);
    box-shadow: 0 0 16px 4px rgba(255, 255, 255, 0.6);
    background: rgba(255, 255, 255, 1);
  }
  .dock:not(.startup-done) .icon::after {
    opacity: 0;
    transition: none;
  }
  .icon.dragging::after {
    opacity: 0;
    transform: translateX(-50%) scale(0.35);
    transition:
      opacity 160ms ease-out,
      transform 180ms ease-out;
  }
  .icon.exiting::after {
    opacity: 0;
    transform: translateX(-50%) scale(0.35);
    transition:
      opacity 160ms ease-out,
      transform 180ms ease-out;
  }
  /* Same raster contract as .ico: lay the pill out ONCE at the max-zoom metrics
     (--badge-mul) and GPU-scale it DOWN by --ico-scale, which is always <= 1. The
     first cut scaled a --base-sized box UP by the live zoom; --icon-zoom > 1 on a
     will-change layer is an upsample of an already-rasterized pill, which is what
     made the badge read soft the moment the icon grew. Geometry is unchanged:
     FACE_MAX * (scale / (1 + BUMP)) == BASE * scale == --icon-size, and every
     metric inside carries --badge-mul, so the pill and its corner offset still
     grow with the icon on one compositor transform. */
  .count-scale {
    --badge-mul: var(--zoom-mul, 1);
    position: absolute;
    left: 50%;
    bottom: 0;
    width: var(--face-max);
    height: var(--face-max);
    transform: translate3d(var(--snap-x, 0px), var(--snap-y, 0px), 0) translateX(-50%)
      scale(var(--ico-scale, 1));
    transform-origin: center bottom;
    /* Deliberately NO transition. `.icon`/`.ico`/`.icon-face` all declare one and
       then switch it off while magnifying (see .dock.magnifying) for the reason
       spelled out there: the JS envelope rewrites --ico-scale every frame, so a
       transition on top is retargeted before it finishes and becomes a ~62ms
       first-order lag. The badge carrying one made it wobble as the ramp started
       (the state flip retargets scale 1 -> 1/(1+BUMP) over 110ms while the box
       resizes instantly) and trail the icon while scrubbing across the row. Any
       reorder/enter/leave easing the badge needs it inherits from `.icon`. */
    will-change: transform;
    pointer-events: none;
  }
  /* Rest is the stared-at state, so drop both resamples exactly like .ico does:
     the box IS the visual size and the pill rasterizes straight to device pixels.
     Geometry is identical to the magnifying state, so the hand-off is invisible. */
  .dock:not(.magnifying) .count-scale,
  .icon:global(.resting-raster) .count-scale {
    --badge-mul: 1;
    width: var(--icon-size, var(--base));
    height: var(--icon-size, var(--base));
    transform: translate3d(var(--snap-x, 0px), var(--snap-y, 0px), 0) translateX(-50%);
  }
  .count {
    position: absolute;
    top: calc(-3px * var(--badge-mul, 1));
    right: calc(-3px * var(--badge-mul, 1));
    min-width: calc(var(--counter-badge-size, 22px) * var(--badge-mul, 1));
    height: calc(var(--counter-badge-size, 22px) * var(--badge-mul, 1));
    /* padding tracks the type, not a constant: at 18px text a flat 4px gutter
       clips two- and three-digit counts against the pill's round ends. */
    padding: 0 calc(var(--counter-badge-font-size, 12px) * 0.34 * var(--badge-mul, 1));
    box-sizing: border-box;
    border-radius: 100px;
    border: calc(1px * var(--badge-mul, 1)) solid var(--counter-badge-outline, #585858);
    background: var(--counter-badge-background, #000000);
    /* Subtle lift, so the pill separates from icon art of any lightness -- a black
       badge on dark art otherwise reads as a hole punched in the icon. The lengths
       carry --badge-mul like every other metric here, so the shadow grows with the
       badge instead of thinning out as the icon zooms. It rasterizes twice per
       hover (once per --badge-mul state), not per frame: only the transform on
       .count-scale moves during the ramp. */
    box-shadow:
      0 calc(1px * var(--badge-mul, 1)) calc(3px * var(--badge-mul, 1)) rgba(0, 0, 0, 0.45),
      0 0 calc(1px * var(--badge-mul, 1)) rgba(0, 0, 0, 0.35);
    color: var(--counter-badge-text, #ececec);
    /* Centre the line box; .count-label compensates for the glyph's optical
       centre separately without moving the badge's fill, outline or shadow. */
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(var(--counter-badge-font-size, 12px) * var(--badge-mul, 1));
    font-weight: 600;
    line-height: 1;
    /* fixed-advance digits: a 9 -> 10 tick must not re-centre the pill mid-hover */
    font-variant-numeric: tabular-nums;
  }
  .count-label {
    position: relative;
    /* A small optical lift for digits, magnified with the badge's raster box
       so the resting 0.75px correction stays consistent throughout zoom. */
    top: calc(-0.5px * var(--badge-mul, 1));
  }
  .count.asterisk {
    /* Symbols stay in a circle: digit padding must not stretch this into a
       pill as the SVG grows. Only count text may widen the badge. */
    width: calc(var(--counter-badge-size, 22px) * var(--badge-mul, 1));
    padding: 0;
  }
  .count-asterisk {
    /* The supplied SVG is centred in its viewBox: no font baseline or optical
       offset. Its pixel size is independent of text, but still scales with
       the badge's raster box and follows the label color. */
    display: block;
    width: calc(var(--counter-badge-asterisk-size, 12px) * var(--badge-mul, 1));
    height: calc(var(--counter-badge-asterisk-size, 12px) * var(--badge-mul, 1));
    flex: none;
  }
  .empty {
    color: rgba(255, 255, 255, 0.4);
    font-size: 13px;
    padding: 0 8px;
  }
  @keyframes icon-enter {
    0% {
      opacity: 0;
      filter: blur(10px);
      transform: translate3d(0, 22px, 0) scale(0.42);
    }
    22% {
      opacity: 1;
      filter: blur(2px);
      transform: translate3d(0, 6px, 0) scale(0.8);
    }
    46% {
      filter: blur(0);
      transform: translate3d(0, -3px, 0) scale(1.08);
    }
    68% {
      transform: translate3d(0, 1px, 0) scale(0.99);
    }
    84% {
      transform: translate3d(0, 0, 0) scale(1.004);
    }
    100% {
      opacity: 1;
      filter: blur(0);
      transform: translate3d(0, 0, 0) scale(1);
    }
  }
  @keyframes icon-exit {
    0% {
      opacity: 1;
      filter: blur(0);
      transform: translate3d(0, 0, 0) scale(1);
    }
    100% {
      opacity: 0;
      filter: blur(8px);
      transform: translate3d(0, 20px, 0) scale(0.3);
    }
  }
  /* A — Bounce: Smer Football's clean flight, with a slightly quicker apex turn. */
  @keyframes launch-bounce-a {
    0% {
      transform: translate3d(0, 0, 0);
      animation-timing-function: cubic-bezier(0, 0, 0.42, 1);
    }
    50.85% {
      transform: translate3d(0, calc(-1 * var(--bounce-rise, 27px)), 0);
      animation-timing-function: cubic-bezier(0.58, 0, 1, 1);
    }
    100% {
      transform: translate3d(0, 0, 0);
    }
  }
  /* C — squash & stretch: anticipate, launch stretched, land squashed */
  @keyframes launch-bounce-c {
    0% {
      transform: translate3d(0, 0, 0) scale(1, 1);
    }
    12% {
      transform: translate3d(0, 0, 0) scale(1.09, 0.9);
    }
    40% {
      transform: translate3d(0, calc(var(--icon-size, var(--base)) * -0.3), 0) scale(0.93, 1.12);
    }
    62% {
      transform: translate3d(0, 0, 0) scale(1.1, 0.88);
    }
    78% {
      transform: translate3d(0, 0, 0) scale(0.98, 1.03);
    }
    100% {
      transform: translate3d(0, 0, 0) scale(1, 1);
    }
  }
  /* M — recent macOS: one unwarped, deliberately slow ballistic hop. */
  @keyframes launch-bounce-m {
    0% {
      transform: translate3d(0, 0, 0);
      animation-timing-function: cubic-bezier(0.3, 0.68, 0.667, 1);
    }
    44% {
      transform: translate3d(0, calc(var(--icon-size, var(--base)) * -0.38), 0);
      animation-timing-function: cubic-bezier(0.333, 0, 0.667, 0.333);
    }
    86%,
    100% {
      transform: translate3d(0, 0, 0);
    }
  }

</style>
