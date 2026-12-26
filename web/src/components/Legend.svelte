<script lang="ts">
  import type { ColorPalette } from '../lib/types';

  interface Props {
    palette: ColorPalette;
    isPiecewise?: boolean;
    singInf?: boolean;
  }

  let { palette, isPiecewise = false, singInf = false }: Props = $props();

  const items = $derived([
    { label: 'Saddle', shape: 'square', color: palette.saddle },
    { label: 'Stable node', shape: 'square', color: palette.node_stable },
    { label: 'Unstable node', shape: 'square', color: palette.node_unstable },
    { label: 'Stable focus', shape: 'diamond', color: palette.focus_stable },
    { label: 'Unstable focus', shape: 'diamond', color: palette.focus_unstable },
    { label: 'Weak focus (?)', shape: 'diamond', color: palette.weak_focus_unknown ?? palette.foreground },
    { label: 'Center', shape: 'diamond', color: palette.center },
    { label: 'Saddle-node', shape: 'triangle', color: palette.semi_elementary },
    { label: 'Semi-elem. saddle', shape: 'triangle', color: palette.saddle },
    { label: 'Semi-elem. node (-)', shape: 'triangle', color: palette.node_stable },
    { label: 'Semi-elem. node (+)', shape: 'triangle', color: palette.node_unstable },
    { label: 'Non-elementary', shape: 'cross', color: palette.non_elementary },
    { label: 'Stable sep.', shape: 'line', color: palette.sep_stable },
    { label: 'Unstable sep.', shape: 'line', color: palette.sep_unstable },
    { label: 'Center-stable sep.', shape: 'line', color: palette.sep_center_stable },
    { label: 'Center-unstable sep.', shape: 'line', color: palette.sep_center_unstable },
    { label: 'Orbit', shape: 'line', color: palette.orbit },
    { label: 'GCF', shape: 'dash', color: palette.gcf },
    ...(singInf
      ? [{ label: 'Line of sing. at ∞', shape: 'line', color: palette.degenerate_inf ?? palette.gcf }]
      : []),
    ...(isPiecewise
      ? [
          { label: 'Crossing', shape: 'dash', color: palette.separating_curve },
          { label: 'Sliding', shape: 'line', color: palette.filippov_sliding ?? '#d97706' },
          { label: 'Escaping', shape: 'dot', color: palette.filippov_escaping ?? '#be185d' },
          { label: 'Pseudo-eq.', shape: 'ring_dot', color: palette.pseudo_equilibrium ?? '#059669' },
          { label: 'Fold', shape: 'hollow_diamond', color: palette.fold_point ?? '#ea580c' },
        ]
      : []),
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
        {:else if item.shape === 'hollow_diamond'}
          <polygon points="7,1.5 12.5,7 7,12.5 1.5,7" fill="none" stroke={item.color} stroke-width="2" />
        {:else if item.shape === 'ring_dot'}
          <circle cx="7" cy="7" r="5" fill="none" stroke={item.color} stroke-width="1.8" />
          <circle cx="7" cy="7" r="2.2" fill={item.color} />
        {:else if item.shape === 'triangle'}
          <polygon points="7,1 13,12 1,12" fill={item.color} />
        {:else if item.shape === 'cross'}
          <path d="M2 2 L12 12 M12 2 L2 12" stroke={item.color} stroke-width="2.2" />
        {:else if item.shape === 'dash'}
          <line x1="1" y1="7" x2="13" y2="7" stroke={item.color} stroke-width="2" stroke-dasharray="3 2" />
        {:else if item.shape === 'dot'}
          <line x1="1" y1="7" x2="13" y2="7" stroke={item.color} stroke-width="2.4" stroke-dasharray="2 3" />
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
