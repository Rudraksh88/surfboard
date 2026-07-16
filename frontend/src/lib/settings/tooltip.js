// Custom in-page tooltip. WebKitGTK draws native `title` tooltips with the GTK
// theme, which the page can't restyle — so we drop `title` and drive our own
// bubble (styled as .app-tooltip in settings.css, per the macOS 27 kit).
//
// Svelte action: `use:tip={'Some label'}`. Keep aria-label on the element for
// accessibility; this is purely the visual hover hint.
const DELAY = 500;

export function tip(node, text) {
  let label = text;
  let bubble = null;
  let timer = null;

  const shellOf = () => node.closest('.settings-shell') ?? document.body;

  function place() {
    if (!bubble) return;
    const r = node.getBoundingClientRect();
    const host = shellOf().getBoundingClientRect();
    const bw = bubble.offsetWidth;
    const bh = bubble.offsetHeight;
    let left = r.left + r.width / 2 - bw / 2;
    let top = r.bottom + 6;
    // flip above the target if it would spill past the shell's bottom edge
    if (top + bh > host.bottom - 6) top = r.top - bh - 6;
    left = Math.max(host.left + 6, Math.min(left, host.right - bw - 6));
    bubble.style.left = `${Math.round(left)}px`;
    bubble.style.top = `${Math.round(top)}px`;
  }

  function show() {
    if (bubble || !label) return;
    bubble = document.createElement('div');
    bubble.className = 'app-tooltip';
    bubble.textContent = label;
    shellOf().appendChild(bubble);
    place();
    requestAnimationFrame(() => bubble?.classList.add('is-visible'));
  }

  function hide() {
    clearTimeout(timer);
    timer = null;
    bubble?.remove();
    bubble = null;
  }

  function enter() {
    timer = setTimeout(show, DELAY);
  }

  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', hide);
  node.addEventListener('pointerdown', hide);

  return {
    update(next) {
      label = next;
      if (bubble) {
        bubble.textContent = next;
        place();
      }
    },
    destroy() {
      hide();
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', hide);
      node.removeEventListener('pointerdown', hide);
    },
  };
}
