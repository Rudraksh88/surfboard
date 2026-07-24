<script>
  import wordmarkUrl from '../../assets/surfboard-flat.svg';

  let { height = 16, class: klass = '' } = $props();
</script>

<img
  src={wordmarkUrl}
  alt="Surfboard"
  class={`wordmark ${klass}`}
  style:height={`${height}px`}
/>

<style>
  .wordmark { display: block; width: auto; }
</style>
