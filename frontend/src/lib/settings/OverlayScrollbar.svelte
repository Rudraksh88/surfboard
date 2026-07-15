<script>
  // macOS-style overlay scrollbar for the section column. The native
  // WebKitGTK overlay bar fades nicely but expands abruptly and hugs the
  // content; this one owns both transitions and keeps its own clearance.
  let { scroller = null } = $props();

  let visible = $state(false);
  let hover = $state(false);
  let dragging = $state(false);
  let scrollable = $state(false);
  let trackTop = $state(0);
  let trackHeight = $state(0);
  let thumbTop = $state(0);
  let thumbHeight = $state(0);
  let hideTimer = 0;

  function metrics() {
    if (!scroller) {
      scrollable = false;
      return;
    }
    const { scrollTop, scrollHeight, clientHeight } = scroller;
    scrollable = scrollHeight > clientHeight + 1;
    trackTop = scroller.offsetTop + 2;
    trackHeight = clientHeight - 4;
    const height = Math.max(28, (clientHeight / scrollHeight) * trackHeight);
    thumbHeight = height;
    const range = scrollHeight - clientHeight;
    thumbTop = range > 0 ? ((trackHeight - height) * scrollTop) / range : 0;
  }

  function poke() {
    visible = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (!hover && !dragging) visible = false;
    }, 900);
  }

  $effect(() => {
    if (!scroller) {
      scrollable = false;
      return;
    }
    metrics();
    const onScroll = () => {
      metrics();
      poke();
    };
    scroller.addEventListener('scroll', onScroll, { passive: true });
    const observer = new ResizeObserver(metrics);
    observer.observe(scroller);
    for (const child of scroller.children) observer.observe(child);
    return () => {
      scroller.removeEventListener('scroll', onScroll);
      observer.disconnect();
      clearTimeout(hideTimer);
    };
  });

  function dragStart(event) {
    if (!scroller) return;
    dragging = true;
    visible = true;
    const startY = event.clientY;
    const startScrollTop = scroller.scrollTop;
    const range = scroller.scrollHeight - scroller.clientHeight;
    const travel = trackHeight - thumbHeight;
    const move = (moveEvent) => {
      if (travel > 0) {
        scroller.scrollTop = startScrollTop + ((moveEvent.clientY - startY) * range) / travel;
      }
    };
    const up = () => {
      dragging = false;
      poke();
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    event.preventDefault();
  }
</script>

{#if scrollable}
  <div
    class="scroll-track"
    class:visible={visible || hover || dragging}
    class:wide={hover || dragging}
    style={`top: ${trackTop}px; height: ${trackHeight}px`}
    onpointerenter={() => { hover = true; metrics(); }}
    onpointerleave={() => { hover = false; poke(); }}
  >
    <div
      class="scroll-thumb"
      style={`top: ${thumbTop}px; height: ${thumbHeight}px`}
      onpointerdown={dragStart}
    ></div>
  </div>
{/if}

<style>
  .scroll-track {
    position: absolute;
    right: 4px;
    z-index: 50;
    width: 14px;
    opacity: 0;
    transition: opacity 260ms ease;
    pointer-events: auto;
  }
  .scroll-track.visible { opacity: 1; }
  .scroll-thumb {
    position: absolute;
    right: 0;
    width: 5px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.24);
    transition: width 160ms ease, background 160ms ease;
  }
  .scroll-track.wide .scroll-thumb {
    width: 9px;
    background: rgba(255, 255, 255, 0.36);
  }
</style>
