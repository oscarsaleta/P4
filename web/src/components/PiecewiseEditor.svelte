<script lang="ts">
  import MathFormula from './MathFormula.svelte';
  import { exprToLatex } from '../lib/mathLatex';
  import { parseRegionSigns } from '../lib/piecewiseRegions';
  import type { RegionAssignment, SeparatingCurveSpec } from '../lib/types';

  interface Props {
    separatingCurves: SeparatingCurveSpec[];
    vfRegions: RegionAssignment[];
    curveRegions: RegionAssignment[];
    vfCount: number;
    onaddcurve: () => void;
    onremovecurve: (i: number) => void;
    onaddregion: () => void;
    onremoveregion: (i: number) => void;
    onaddcurveregion: () => void;
    onremovecurveregion: (i: number) => void;
  }

  let {
    separatingCurves = $bindable(),
    vfRegions = $bindable(),
    curveRegions = $bindable(),
    vfCount,
    onaddcurve,
    onremovecurve,
    onaddregion,
    onremoveregion,
    onaddcurveregion,
    onremovecurveregion,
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
      <label>VF #<input type="number" min="0" max={Math.max(0, vfCount - 1)} bind:value={r.index} /></label>
      <label>
        Signs (comma)
        <input
          type="text"
          class="mono"
          value={r.signs.join(',')}
          onchange={(e) => {
            r.signs = parseRegionSigns((e.currentTarget as HTMLInputElement).value, false);
          }}
        />
      </label>
      <button type="button" class="small danger" onclick={() => onremoveregion(i)}>×</button>
    </div>
  {/each}
</section>

{#if separatingCurves.length > 0 || curveRegions.length > 0}
  <section class="card">
    <div class="sub-header">
      <strong>Curve Region Sign Assignments</strong>
      <button type="button" class="small" onclick={onaddcurveregion}>+ Curve Region</button>
    </div>
    {#each curveRegions as r, i}
      <div class="row-3">
        <label>
          Curve #
          <input
            type="number"
            min="0"
            max={Math.max(0, separatingCurves.length - 1)}
            bind:value={r.index}
          />
        </label>
        <label>
          Signs (-1/0/1)
          <input
            type="text"
            class="mono"
            value={r.signs.join(',')}
            onchange={(e) => {
              r.signs = parseRegionSigns((e.currentTarget as HTMLInputElement).value, true);
            }}
          />
        </label>
        <button type="button" class="small danger" onclick={() => onremovecurveregion(i)}>×</button>
      </div>
    {/each}
  </section>
{/if}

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
