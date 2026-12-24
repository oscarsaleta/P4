<script lang="ts">
  import type { ColorPalette } from '../lib/types';

  interface Props {
    palette: ColorPalette;
  }

  let { palette }: Props = $props();

  const items = $derived([
    { label: 'Saddle', shape: 'square', color: palette.saddle },
    { label: 'Stable node', shape: 'square', color: palette.node_stable },
    { label: 'Unstable node', shape: 'square', color: palette.node_unstable },
    { label: 'Stable focus', shape: 'diamond', color: palette.focus_stable },
    { label: 'Unstable focus', shape: 'diamond', color: palette.focus_unstable },
    { label: 'Center', shape: 'diamond', color: palette.center },
    { label: 'Semi-elementary', shape: 'triangle', color: palette.semi_elementary },
    { label: 'Non-elementary', shape: 'cross', color: palette.non_elementary },
    { label: 'Stable sep.', shape: 'line', color: palette.sep_stable },
    { label: 'Unstable sep.', shape: 'line', color: palette.sep_unstable },
    { label: 'Orbit', shape: 'line', color: palette.orbit },
    { label: 'GCF / Sep. curve', shape: 'dash', color: palette.gcf },
  ]);
</script>

<div class="legend" aria-label="Singularity and curve legend">
  {#each items as item}
    <span class="entry">
      <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
        {#if item.shape === 'square'}
          <rect x="2" y="2" width="10" height="10" fill={item.color} />
        {:else if item.shape === 'diamond'}
          <polygon points="7,1 13,7 7,13 1,7" fill={item.color} />
        {:else if item.shape === 'triangle'}
          <polygon points="7,1 13,12 1,12" fill={item.color} />
        {:else if item.shape === 'cross'}
          <path d="M2 2 L12 12 M12 2 L2 12" stroke={item.color} stroke-width="2.2" />
        {:else if item.shape === 'dash'}
          <line x1="1" y1="7" x2="13" y2="7" stroke={item.color} stroke-width="2" stroke-dasharray="3 2" />
        {:else}
          <line x1="1" y1="7" x2="13" y2="7" stroke={item.color} stroke-width="2.2" />
        {/if}
      </svg>
      <span>{item.label}</span>
    </span>
  {/each}
</div>

<style>
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.85rem;
    padding: 0.45rem 0.7rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    font-size: 0.75rem;
    color: var(--muted);
  }

  .entry {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }
</style>
