<script>
  // The Stacks sidebar glyph: three bars fanning up, stroked in the current
  // colour at the sidebar's stroke width like the Lucide icons beside it.
  let { size = 24, strokeWidth = 2, ...rest } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={strokeWidth} stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg" {...rest}>
  <path d="M6.21094 2.75L20.8277 9.25779" />
  <path d="M4.17578 11.5L19.8261 14.8266" />
  <path d="M3.60156 20H19.6016" />
</svg>
