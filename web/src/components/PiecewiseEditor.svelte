<script lang="ts">
  import MathFormula from './MathFormula.svelte';
  import { exprToLatex } from '../lib/mathLatex';
  import type { RegionAssignment, SeparatingCurveSpec } from '../lib/types';

  interface Props {
    separatingCurves: SeparatingCurveSpec[];
    vfRegions: RegionAssignment[];
    onaddcurve: () => void;
    onremovecurve: (i: number) => void;
    onaddregion: () => void;
    onremoveregion: (i: number) => void;
  }

  let {
    separatingCurves = $bindable(),
    vfRegions = $bindable(),
    onaddcurve,
    onremovecurve,
    onaddregion,
    onremoveregion,
  }: Props = $props();
</script>

<section class="card">
  <div class="sub-header">
    <strong>Separating Curves (f = 0)</strong>
    <button type="button" class="small" onclick={onaddcurve}>+ Curve</button>
  </div>
  {#each separatingCurves as c, i}
    <div class="row-2">
      <input type="text" class="mono" aria-label="Curve expression" bind:value={c.expr} />
      <button type="button" class="small danger" onclick={() => onremovecurve(i)}>×</button>
    </div>
    <div class="curve-preview">
      <MathFormula latex={`${exprToLatex(c.expr)} = 0`} />
    </div>
  {/each}
  {#if separatingCurves.length === 0}
    <p class="hint">No separating curves defined (smooth system).</p>
  {/if}
</section>

<section class="card">
  <div class="sub-header">
    <strong>VF Region Sign Assignments</strong>
    <button type="button" class="small" onclick={onaddregion}>+ Region</button>
  </div>
  {#each vfRegions as r, i}
    <div class="row-3">
      <label>VF #<input type="number" min="0" bind:value={r.index} /></label>
      <label>
        Signs (comma)
        <input
          type="text"
          class="mono"
          value={r.signs.join(',')}
          onchange={(e) => {
            r.signs = (e.currentTarget as HTMLInputElement).value
              .split(',')
              .map((s) => (s.trim().startsWith('-') ? -1 : 1));
          }}
        />
      </label>
      <button type="button" class="small danger" onclick={() => onremoveregion(i)}>×</button>
    </div>
  {/each}
</section>

<style>
  .curve-preview {
    padding: 0.15rem 0.4rem;
    border-radius: 5px;
    background: var(--surface-alt);
    color: var(--text);
    overflow-x: auto;
    font-size: 0.85rem;
  }
</style>
