// Context menus through the host's native Qt menu helper, as App.svelte drives
// them (docs/qml-dock-parity.md section 22b): a spec out, the chosen action
// back with the session token, the menu's spans in the tooltip band, and the
// arrow following the live icon centre.
import QtQuick
import "lib/menu-spec.mjs" as MenuSpec
import "lib/menu-session.mjs" as MenuSession
import "lib/recent-requests.mjs" as Recents
import "lib/folder-menu.mjs" as FolderMenu
import "lib/tooltip-zones.mjs" as Zones

QtObject {
    id: menus
    required property var dock
    required property var tileSet
    required property var popups

    // { g, key, token, pending } for an icon menu, { dock, at, sepId, token }
    // for the dock menu; null when none is open.
    property var menu: null
    // Spans the open menu covers in the tooltip band (the whole band until
    // the helper's first report).
    property var zone: null
    property int generation: 0
    property var lastArrowOffsetX: null

    property var players: []
    property var places: []
    property var recentFilesConfig: ({ enabled: true, limit: 10, app_overrides: {} })
    property var menuSettings: ({ arrows: false, media_controls: true, places_and_devices: true })
    property var stackDefaults: ({ fan_limit: 8, grid_limit: 50 })

    readonly property var nextToken: MenuSession.createMenuTokenSource({ sessionId: "dock-" + Date.now().toString(36) })
    readonly property var recentRequests: Recents.createRecentRequestGate(message => dock.send(message), {
        sessionId: "dock-" + Date.now().toString(36),
        setTimer: (fn, ms) => dock.setTimer(fn, ms),
        clearTimer: timer => dock.clearTimer(timer)
    })

    function anchorFor(index) {
        return { offsetX: dock.restCentre(index), bottom: dock.bottomFill + dock.envelopeHeight + 8 };
    }

    function tooltipHeight() {
        const pad = (dock.surfaceSettings.tooltip || {}).padding_y;
        return Math.max(1, Math.ceil(18 + 2 * (pad === undefined ? 6 : pad)));
    }

    function openMenu(g) {
        // A press on the popup's own icon spared it; a menu does not.
        popups.dismiss();
        const key = tileSet.keyOf(g);
        if (tileSet.slotOf(key) < 0) return;
        const requestedAppId = g.app_id;
        const token = nextToken();
        const opened = ++generation;
        recentRequests.cancelAll();
        menu = { g: g, key: key, token: token, pending: true };
        zone = [Zones.WHOLE_BAND];
        lastArrowOffsetX = null;
        dock.refreshTooltip();
        const finish = recents => {
            // Another click or a dismissal may have won while recents loaded;
            // re-resolve the group and its position.
            if (opened !== generation || !menu || menu.token !== token) return;
            const index = tileSet.slotOf(key);
            if (index < 0) {
                closeMenu();
                return;
            }
            const current = tileSet.displayTiles[index];
            if (current.app_id !== requestedAppId) recents = [];
            menu = Object.assign({}, menu, { g: current, pending: false });
            const anchor = anchorFor(index);
            const live = dock.visualOffsets[key];
            dock.send({ type: "menu", spec: Object.assign({ token: token }, anchor, {
                kind: "icon",
                tooltipBottom: dock.tooltipAnchorBottom,
                tooltipHeight: tooltipHeight(),
                arrowOffsetX: Number.isFinite(live) ? live : anchor.offsetX,
                name: current.name,
                items: MenuSpec.appMenuItems(current, {
                    desktops: dock.desktops, activities: dock.activities, players: players, places: places, recents: recents,
                    menuSettings: menuSettings, stackDefaults: stackDefaults
                })
            }) });
        };
        if (g.app_id && Recents.recentsEnabledFor(recentFilesConfig, g.app_id))
            recentRequests.request(g.app_id).then(finish);
        else
            finish([]);
    }

    // `x` is surface-local; `separator` the clicked separator, if any.
    function openDockMenu(x, separator) {
        if (!dock.startupDone) return;
        const sepId = separator ? separator.id : null;
        const token = nextToken();
        menu = { dock: true, at: dock.dropIndex(x), sepId: sepId, token: token };
        zone = [Zones.WHOLE_BAND];
        dock.refreshTooltip();
        dock.send({ type: "menu", spec: {
            token: token,
            offsetX: x - dock.panelWidth / 2,
            bottom: dock.bottomFill + dock.envelopeHeight + 8,
            kind: "dock",
            tooltipBottom: dock.tooltipAnchorBottom,
            tooltipHeight: tooltipHeight(),
            items: MenuSpec.dockMenuItems({
                dockMode: dock.mode,
                bounceVariant: dock.behaviorSettings.launch_animation,
                recentFilesEnabled: recentFilesConfig.enabled,
                thumbSingleWindow: popups.singleWindow,
                removableSeparator: Boolean(sepId),
                appIcon: dock.assets.app_icon || ""
            })
        } });
    }

    function closeMenu() {
        if (!menu) return;
        generation++;
        recentRequests.cancelAll();
        menu = null;
        zone = null;
        lastArrowOffsetX = null;
        // The zoom is left alone; re-arm the popup dwell for a parked cursor.
        popups.hoverKey = "";
        dock.refreshTooltip();
    }

    function dismissNative() {
        closeMenu();
        dock.send({ type: "closemenu" });
    }

    function onZone(spans, token) {
        const parsed = Zones.parseMenuZone(spans);
        if (parsed && MenuSession.isCurrentMenuResult(menu, token)) {
            zone = parsed;
            dock.refreshTooltip();
        }
    }

    function syncArrow() {
        if (!menuSettings.arrows || !menu || menu.pending || menu.dock) return;
        const raw = dock.visualOffsets[menu.key];
        if (!Number.isFinite(raw)) return;
        const offset = Math.round(raw * 4) / 4;
        if (offset === lastArrowOffsetX) return;
        lastArrowOffsetX = offset;
        dock.send({ type: "menuanchor", token: menu.token, offset_x: offset });
    }

    function setRecentFilesConfig(config) {
        const limit = Math.max(1, Math.min(10, Number(config && config.limit) || 10));
        recentFilesConfig = {
            enabled: !config || config.enabled !== false,
            limit: limit,
            app_overrides: config && config.app_overrides && typeof config.app_overrides === "object" ? config.app_overrides : {}
        };
    }
    function setMenuSettings(settings) {
        if (!settings || typeof settings !== "object") return;
        menuSettings = {
            arrows: settings.arrows === true,
            media_controls: settings.media_controls !== false,
            places_and_devices: settings.places_and_devices !== false
        };
    }
    function setStackDefaults(defaults) {
        if (!defaults || typeof defaults !== "object") return;
        const count = (value, fallback) => (Number.isInteger(value) && value >= 1 && value <= 50 ? value : fallback);
        stackDefaults = { fan_limit: count(defaults.fan_limit, 8), grid_limit: count(defaults.grid_limit, 50) };
    }

    // --- results (App.svelte runMenuAction) ---------------------------------
    function run(id, token) {
        const opened = menu;
        if (!MenuSession.isCurrentMenuResult(opened, token)) return;
        const snapshot = opened.g;
        const g = MenuSession.resolveCurrentMenuGroup(opened, tileSet.displayTiles, tileSet.keyOf);
        const currentWindows = MenuSession.resolveOriginalWindows(opened, g);
        const currentWindow = MenuSession.resolveOriginalWindow(opened, g);
        const currentPin = snapshot && snapshot.id && g && g.id === snapshot.id ? g : null;
        const sepAt = opened.at;
        const sepId = opened.sepId;
        closeMenu();
        if (!id) return;
        const send = message => dock.send(message);
        switch (id) {
        case "dock:addseparator": send({ type: "addseparator", at: sepAt === undefined ? null : sepAt }); return;
        case "sep:remove":
            if (sepId && tileSet.displayTiles.some(t => t.id === sepId && tileSet.isSeparator(t))) send({ type: "removepin", id: sepId });
            return;
        case "dev:reload": send({ type: "reloaddock" }); return;
        case "dev:restart": send({ type: "restartsurfboard" }); return;
        case "dev:quit": send({ type: "quitsurfboard" }); return;
        case "dev:bounce:a": case "dev:bounce:c": case "dev:bounce:m":
            send({ type: "setbehaviorsettings", settings: Object.assign({}, dock.behaviorSettings, { launch_animation: id.slice(-1) }) });
            return;
        case "dock:mode:floating": dock.setDockMode("floating"); return;
        case "dock:mode:docked": dock.setDockMode("docked"); return;
        case "dock:settings": send({ type: "opensettings" }); return;
        case "dock:recents": {
            const enabled = !recentFilesConfig.enabled;
            recentFilesConfig = Object.assign({}, recentFilesConfig, { enabled: enabled });
            send({ type: "setrecentsenabled", enabled: enabled });
            return;
        }
        case "dock:thumbsingle":
            popups.singleWindow = !popups.singleWindow;
            send({ type: "setthumbssingle", enabled: popups.singleWindow });
            return;
        }
        if (!g) return;
        const preference = FolderMenu.folderPreferenceCommand(id, currentPin);
        if (preference) { send(preference); return; }
        if (id === "folder:open") {
            if (currentPin) send({ type: "openfolder", id: currentPin.id });
        } else if (id === "folder:stack") {
            if (currentPin) dock.primary(currentPin);
        } else if (id.startsWith("activate:")) {
            send({ type: "activate", uuid: id.slice("activate:".length) });
        } else if (id === "newwindow") {
            if (g.app_id) {
                if (!tileSet.isRunning(g)) tileSet.markLaunching(g);
                send({ type: "launch", app_id: g.app_id });
            }
        } else if (id.startsWith("desktopaction:")) {
            if (g.app_id) {
                const actionId = id.slice("desktopaction:".length);
                const action = (g.desktop_actions || []).find(candidate => candidate.id === actionId);
                if (!tileSet.isRunning(g) && MenuSpec.desktopActionUsesLaunchFeedback(action)) tileSet.markLaunching(g);
                send({ type: "launchaction", app_id: g.app_id, action: actionId });
            }
        } else if (id === "togglepin") {
            // The explicit Pin/Unpin the user saw, not a fresh toggle.
            if (snapshot && snapshot.pinned && snapshot.id) send({ type: "removepin", id: snapshot.id });
            else if (snapshot && snapshot.app_id) send({ type: "pin", app_id: snapshot.app_id });
        } else if (id.startsWith("place:")) {
            if (g.app_id) send({ type: "openuri", app_id: g.app_id, uri: id.slice("place:".length) });
        } else if (id.startsWith("recent:")) {
            if (g.app_id) send({ type: "openuri", app_id: g.app_id, uri: id.slice("recent:".length) });
        } else if (id.startsWith("mpris:")) {
            const rest = id.slice("mpris:".length);
            const cut = rest.indexOf(":");
            if (cut > 0) send({ type: "mpris", verb: rest.slice(0, cut), player: rest.slice(cut + 1) });
        } else if (id === "minimize") {
            for (const w of currentWindows) if (!w.minimized && w.minimizable !== false) send({ type: "minimize", uuid: w.uuid });
        } else if (id === "close") {
            for (const w of currentWindows) if (w.closeable !== false) send({ type: "close", uuid: w.uuid });
        } else if (id.startsWith("vd:") || id.startsWith("act:") || id.startsWith("win:")) {
            windowControl(id, currentWindow);
        } else if (id === "pin:rename" || id === "pin:icon") {
            if (currentPin) {
                const index = tileSet.slotOf(tileSet.keyOf(currentPin));
                if (index >= 0) {
                    const anchor = anchorFor(index);
                    send({ type: "editpin", id: currentPin.id, offset_x: anchor.offsetX, bottom: anchor.bottom,
                           focus: id === "pin:rename" ? "name" : "icon" });
                }
            }
        } else if (id === "pin:reset-name") {
            if (currentPin) savePresentation(currentPin, { name: null });
        } else if (id === "pin:reload-icon") {
            if (currentPin) send({ type: "reloadpresentationicon", id: currentPin.id });
        } else if (id === "pin:reset-icon") {
            if (currentPin) savePresentation(currentPin, { icon: null });
        }
    }

    // Single-window controls, Desktops and Show in Activities, on the window
    // the menu was composed for.
    function windowControl(id, w) {
        if (!w) return;
        const send = message => dock.send(message);
        const desktops = w.on_all_desktops ? [] : w.desktops || [];
        if (id === "vd:all") {
            const current = dock.desktops.find(d => d.current);
            send({ type: "windowalldesktops", uuid: w.uuid, on: !w.on_all_desktops,
                   desktop: current ? current.id : null, leave: w.desktops || [] });
        } else if (id === "vd:addnew" || id === "vd:movenew") {
            send({ type: "windownewdesktop", uuid: w.uuid, leave: id === "vd:movenew" ? desktops : [] });
        } else if (id.startsWith("vd:on:")) {
            const desktop = id.slice("vd:on:".length);
            send({ type: "windowtoggledesktop", uuid: w.uuid, desktop: desktop, on: !desktops.includes(desktop) });
        } else if (id.startsWith("vd:to:")) {
            const desktop = id.slice("vd:to:".length);
            send({ type: "windowdesktop", uuid: w.uuid, desktop: desktop, leave: (w.desktops || []).filter(d => d !== desktop) });
        } else if (id === "act:all") {
            const current = dock.activities.find(a => a.current);
            const activities = w.activities || [];
            send({ type: "windowallactivities", uuid: w.uuid, on: activities.length > 0,
                   activity: current ? current.id : null, leave: activities });
        } else if (id.startsWith("act:to:")) {
            const activity = id.slice("act:to:".length);
            send({ type: "windowmoveactivity", uuid: w.uuid, activity: activity,
                   leave: (w.activities || []).filter(a => a !== activity) });
        } else if (id.startsWith("act:on:")) {
            const activity = id.slice("act:on:".length);
            send({ type: "windowactivity", uuid: w.uuid, activity: activity, on: !(w.activities || []).includes(activity) });
        } else if (id === "win:move") {
            send({ type: "windowmove", uuid: w.uuid });
        } else if (id === "win:resize") {
            send({ type: "windowresize", uuid: w.uuid });
        } else {
            const toggle = {
                "win:maximize": ["maximized", w.maximized],
                "win:minimize": ["minimized", w.minimized],
                "win:fullscreen": ["fullscreen", w.fullscreen],
                "win:above": ["above", w.keep_above],
                "win:below": ["below", w.keep_below]
            }[id];
            if (toggle) send({ type: "windowstate", uuid: w.uuid, state: toggle[0], on: !toggle[1] });
        }
    }

    function savePresentation(g, patch) {
        if (!g || !g.id) return;
        const has = name => Object.prototype.hasOwnProperty.call(patch, name);
        const name = has("name") ? patch.name : (g.name_override === undefined ? null : g.name_override);
        const icon = has("icon") ? patch.icon : (g.icon_override === undefined ? null : g.icon_override);
        dock.send({ type: "setpresentation", id: g.id, name: name, icon: icon, validate_icon: false });
    }
}
