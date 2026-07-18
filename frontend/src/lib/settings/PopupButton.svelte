<script>
  // macOS pop-up button (kit: 24px height, radius 6, 12px left inset,
  // stacked chevrons in a trailing block) with an in-page macOS menu —
  // a native <select> would summon WebKitGTK's GTK menu, which looks
  // foreign next to the dock's Qt/macOS language.
  import { onDestroy } from 'svelte';

  let { value, options = [], label = '', compact = false, onchange = () => {} } = $props();

  const ITEM_HEIGHT = 24;
  const MENU_PAD = 5;

  let open = $state(false);
  let button = $state(null);
  let menu = $state(null);
  let menuStyle = $state('');
  // macOS keeps the current item highlighted the moment the menu opens;
  // pointer hover then moves the highlight. null = nothing hovered yet.
  let hovered = $state(null);

  const current = $derived(options.find((option) => option.value === value)?.label ?? '');
  const highlighted = $derived(hovered ?? value);

  onDestroy(() => {
    if (open) signalOverlay(false);
  });

  function signalOverlay(nextOpen) {
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify({
      type: 'overlaystate',
      open: nextOpen,
    }));
  }

  function setOpen(nextOpen) {
    if (open === nextOpen) return;
    open = nextOpen;
    signalOverlay(nextOpen);
  }

  function toggle() {
    if (open) {
      setOpen(false);
      return;
    }
    const rect = button.getBoundingClientRect();
    // macOS pop-up: the menu opens with the selected item sitting over the
    // button. Fixed positioning also escapes the group's overflow clip.
    const index = Math.max(0, options.findIndex((option) => option.value === value));
    const menuHeight = options.length * ITEM_HEIGHT + 2 * MENU_PAD + 2;
    const selectedTop = rect.top + (rect.height - ITEM_HEIGHT) / 2 - MENU_PAD - index * ITEM_HEIGHT;
    const top = Math.max(8, Math.min(selectedTop, window.innerHeight - menuHeight - 8));
    // shift left so item text (checkmark gutter) lines up with button text
    const left = Math.max(8, rect.left - 11);
    menuStyle = `top: ${top}px; left: ${left}px; min-width: ${rect.width + 22}px`;
    hovered = null;
    setOpen(true);
  }

  function choose(option) {
    setOpen(false);
    if (option.value !== value) onchange(option.value);
  }

  function windowPointerDown(event) {
    if (!open) return;
    const path = event.composedPath();
    // the menu is a sibling of the button; closing on its own pointerdown
    // would unmount it before the item's click can fire
    if (!path.includes(button) && !path.includes(menu)) setOpen(false);
  }

  function keydown(event) {
    if (!open) return;
    if (event.key === 'Escape') {
      event.stopPropagation();
      setOpen(false);
      button.focus();
    }
  }

  function scrollAway(event) {
    if (open && !event.composedPath().includes(menu)) setOpen(false);
  }

  // reparent the menu to the shell root: inside the section column it
  // would be clipped by the scroller's edge-fade mask (a masked ancestor
  // masks even fixed-position descendants). The shell, not body, so the
  // menu keeps inheriting the --ink/--accent tokens.
  function portal(node) {
    (document.querySelector('main.settings-shell') ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }

  // The menu is as wide as its widest item, which can exceed the button;
  // keep it on-screen once real geometry exists (runs after portal, pre-paint).
  function clampX(node) {
    const left = Math.min(parseFloat(node.style.left), window.innerWidth - node.offsetWidth - 8);
    node.style.left = `${Math.max(8, left)}px`;
  }
</script>

<svelte:window
  onpointerdowncapture={windowPointerDown}
  onkeydowncapture={keydown}
  onscrollcapture={scrollAway}
  onresize={() => setOpen(false)}
/>

<button
  bind:this={button}
  class="popup-button transition-all duration-200 ease-out"
  class:compact
  class:open
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-label={label}
  onclick={toggle}
>
  <span class="popup-label">{current}</span>
  <span class="popup-chevrons" aria-hidden="true">
    <svg viewBox="0 0 10 12"><path d="m2.5 4.4 2.5-2.5 2.5 2.5m-5 3.2 2.5 2.5 2.5-2.5"></path></svg>
  </span>
</button>

{#if open}
  <div bind:this={menu} use:portal use:clampX class="popup-menu" style={menuStyle} role="listbox" aria-label={label}>
    {#each options as option (option.value)}
      <button
        class="menu-item"
        class:highlighted={option.value === highlighted}
        role="option"
        aria-selected={option.value === value}
        onpointerenter={() => (hovered = option.value)}
        onpointerleave={() => (hovered = null)}
        onclick={() => choose(option)}
      >
        <span class="check" aria-hidden="true">
          {#if option.value === value}
            <svg viewBox="0 0 12 12"><path d="m2.4 6.4 2.4 2.4 4.8-5.4"></path></svg>
          {/if}
        </span>
        {option.label}
      </button>
    {/each}
  </div>
{/if}

<style>
  .popup-button {
    position: relative;
    height: 24px;
    min-width: 110px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 2px 0 12px;
    border: 0;
    border-radius: var(--control-radius);
    color: inherit;
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
    text-align: left;
    cursor: default;
  }
  .popup-button.compact { min-width: 76px; height: 22px; }
  .popup-button:hover, .popup-button.open { background: rgba(255, 255, 255, 0.13); }
  .popup-button:focus { outline: 0; }
  .popup-button:focus-visible {
    box-shadow:
      0 0 0 3px var(--accent-soft),
      inset 0 0.5px 0 rgba(255, 255, 255, 0.08),
      0 0.5px 1.5px rgba(0, 0, 0, 0.18);
  }
  .popup-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink-hi);
    font-size: 13px;
    font-weight: 510;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .compact .popup-label { font-size: 12px; }
  .popup-chevrons {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    flex: 0 0 20px;
  }
  .popup-chevrons svg {
    width: 11px;
    height: 13px;
    fill: none;
    stroke: var(--ink-hi);
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  /* kit menu: translucent panel, checkmark gutter, 24px items */
  .popup-menu {
    position: fixed;
    z-index: 100;
    display: grid;
    padding: 5px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 8px;
    background: rgba(38, 39, 43, 0.94);
    backdrop-filter: blur(24px) saturate(1.2);
    -webkit-backdrop-filter: blur(24px) saturate(1.2);
    box-shadow:
      inset 0 0.5px 0 rgba(255, 255, 255, 0.09),
      0 10px 34px rgba(0, 0, 0, 0.42),
      0 2px 8px rgba(0, 0, 0, 0.3);
    animation: menu-in 120ms ease-out;
  }
  @keyframes menu-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }
  .menu-item {
    height: 24px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 10px 0 4px;
    border: 0;
    border-radius: 5px;
    color: var(--ink-hi);
    background: transparent;
    font-size: 13px;
    font-weight: 510;
    text-align: left;
    white-space: nowrap;
    cursor: default;
  }
  .menu-item.highlighted, .menu-item:focus-visible { color: white; background: var(--accent); outline: 0; }
  .check { width: 14px; height: 14px; flex: 0 0 14px; display: grid; place-items: center; }
  .check svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
</style>
