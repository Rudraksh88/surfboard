// Custom in-page tooltip. WebKitGTK draws native `title` tooltips with the GTK
// theme, which the page can't restyle — so we drop `title` and drive our own
// bubble (styled as .app-tooltip in settings.css, per the macOS 27 kit).
//
// Svelte action: `use:tip={'Some label'}` or `use:tip={{ text, above: true }}`
// to open above the target (used by the changed-dot's diff bubble). Keep
// aria-label on the element for accessibility; this is purely the visual hint.
const DELAY = 500;

function normalize(param) {
  return typeof param === 'object' && param !== null
    ? { label: param.text ?? '', above: Boolean(param.above) }
    : { label: param, above: false };
}

export function tip(node, param) {
  let { label, above } = normalize(param);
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
    // `above` keeps an extra 2px of clearance so the bubble never crowds the
    // small target it describes; either mode flips when it would spill.
    let top = above ? r.top - bh - 8 : r.bottom + 6;
    if (!above && top + bh > host.bottom - 6) top = r.top - bh - 6;
    if (above && top < host.top + 6) top = r.bottom + 6;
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
      ({ label, above } = normalize(next));
      if (bubble) {
        bubble.textContent = label;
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
