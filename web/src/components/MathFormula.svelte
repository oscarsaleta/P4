<script lang="ts">
  import { renderLatex } from '../lib/mathLatex';

  interface Props {
    latex: string;
    displayMode?: boolean;
  }

  let { latex, displayMode = false }: Props = $props();

  const html = $derived(renderLatex(latex, displayMode));
</script>

<span class={{ 'math-formula': true, display: displayMode }}>
  {@html html}
</span>

<style>
  .math-formula {
    color: inherit;
    line-height: 1.3;
  }

  .math-formula.display {
    display: block;
    overflow-x: auto;
    padding-block: 0.15rem;
  }

  .math-formula :global(.katex) {
    color: inherit;
    font-size: 0.98em;
  }

  .math-formula :global(.katex-display) {
    margin: 0.15rem 0;
  }
</style>
