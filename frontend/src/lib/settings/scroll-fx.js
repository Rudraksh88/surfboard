// Scroll dressing for the settings section column:
// - edge fades: continuous 0..1 vars on the host, fed by scroll position,
//   drive the gradient mask on .section-column (see settings.css for why
//   backdrop-filter strips don't work on the translucent surface);
// - lerped wheel scrolling (awwwards-style inertia), skipped under
//   prefers-reduced-motion, native scrollbar drag and keyboard untouched.
const FADE_RANGE = 44;
const LERP = 0.16;

export function attachScrollFx(scroller, fxHost) {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  let frame = 0;
  let target = 0;
  let animating = false;

  function fades() {
    const max = scroller.scrollHeight - scroller.clientHeight;
    const top = Math.min(1, scroller.scrollTop / FADE_RANGE);
    const bottom = Math.min(1, Math.max(0, max - scroller.scrollTop) / FADE_RANGE);
    fxHost.style.setProperty('--fade-top-o', top.toFixed(3));
    fxHost.style.setProperty('--fade-bottom-o', bottom.toFixed(3));
  }

  function step() {
    const current = scroller.scrollTop;
    const next = current + (target - current) * LERP;
    if (Math.abs(target - next) < 0.5) {
      scroller.scrollTop = target;
      animating = false;
      return;
    }
    scroller.scrollTop = next;
    frame = requestAnimationFrame(step);
  }

  function wheel(event) {
    if (event.ctrlKey) return;
    event.preventDefault();
    const scale = event.deltaMode === 1 ? 16 : 1;
    const max = scroller.scrollHeight - scroller.clientHeight;
    if (!animating) target = scroller.scrollTop;
    target = Math.max(0, Math.min(max, target + event.deltaY * scale));
    if (!animating) {
      animating = true;
      frame = requestAnimationFrame(step);
    }
  }

  fades();
  scroller.addEventListener('scroll', fades, { passive: true });
  if (!reduced) scroller.addEventListener('wheel', wheel, { passive: false });
  const observer = new ResizeObserver(fades);
  observer.observe(scroller);
  for (const child of scroller.children) observer.observe(child);

  return () => {
    cancelAnimationFrame(frame);
    scroller.removeEventListener('scroll', fades);
    scroller.removeEventListener('wheel', wheel);
    observer.disconnect();
    fxHost.style.setProperty('--fade-top-o', '0');
    fxHost.style.setProperty('--fade-bottom-o', '0');
  };
}
