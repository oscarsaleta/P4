<script lang="ts">
  import ReturnMapPlot from './ReturnMapPlot.svelte';
  import type {
    IntegrationSettings,
    LimitCycleDto,
    LimitCycleSearchDto,
    SaddleConnectionDto,
    ViewKind,
  } from '../lib/types';

  interface Props {
    hasStudy: boolean;
    busy: boolean;
    integrationError: string | null;
    integration: IntegrationSettings;
    orbitsCount: number;
    separatricesCount: number;
    connections: SaddleConnectionDto[];
    arbitraryCurveCount: number;
    isoclineCount: number;
    limitCycles: LimitCycleDto[];
    lastLcSearch: LimitCycleSearchDto | null;
    vfCount: number;
    viewKind: ViewKind;
    orbitX: number;
    orbitY: number;
    curveExpr: string;
    curveBound: number;
    isoVfIndex: number;
    isoSlope: string;
    lcX0: number;
    lcY0: number;
    lcX1: number;
    lcY1: number;
    lcGrid: number;
    lcSectionMode: 'r2' | 'view';
    onintegrate: (x: number, y: number, mode: 'fwd' | 'bwd' | 'both') => void;
    oncontinueorbit: () => void;
    onundoorbit: () => void;
    onclearorbits: () => void;
    onautoportrait: () => void;
    onplotallseps: () => void;
    onclearseps: () => void;
    onplotcurve: () => void;
    onundocurve: () => void;
    onclearcurves: () => void;
    onplotisocline: () => void;
    onundoisocline: () => void;
    onclearisoclines: () => void;
    onsearchlc: () => void;
    onundolc: () => void;
    onclearlc: () => void;
    onsyncintegration: () => void;
  }

  let {
    hasStudy,
    busy,
    integrationError,
    integration = $bindable(),
    orbitsCount,
    separatricesCount,
    connections,
    arbitraryCurveCount,
    isoclineCount,
    limitCycles,
    lastLcSearch,
    vfCount,
    viewKind,
    orbitX = $bindable(),
    orbitY = $bindable(),
    curveExpr = $bindable(),
    curveBound = $bindable(),
    isoVfIndex = $bindable(),
    isoSlope = $bindable(),
    lcX0 = $bindable(),
    lcY0 = $bindable(),
    lcX1 = $bindable(),
    lcY1 = $bindable(),
    lcGrid = $bindable(),
    lcSectionMode = $bindable(),
    onintegrate,
    oncontinueorbit,
    onundoorbit,
    onclearorbits,
    onautoportrait,
    onplotallseps,
    onclearseps,
    onplotcurve,
    onundocurve,
    onclearcurves,
    onplotisocline,
    onundoisocline,
    onclearisoclines,
    onsearchlc,
    onundolc,
    onclearlc,
    onsyncintegration,
  }: Props = $props();
</script>

<section class="card">
  <strong>Orbits ({orbitsCount})</strong>
  <div class="grid-2">
    <label>x<input type="number" step="0.1" bind:value={orbitX} /></label>
    <label>y<input type="number" step="0.1" bind:value={orbitY} /></label>
  </div>
  <div class="btn-row">
    <button type="button" class="small" disabled={!hasStudy || busy || !!integrationError} onclick={() => onintegrate(orbitX, orbitY, 'fwd')}>Forward</button>
    <button type="button" class="small" disabled={!hasStudy || busy || !!integrationError} onclick={() => onintegrate(orbitX, orbitY, 'bwd')}>Backward</button>
    <button type="button" class="small" disabled={!hasStudy || busy || !!integrationError} onclick={() => onintegrate(orbitX, orbitY, 'both')}>Both</button>
    <button type="button" class="small" disabled={!hasStudy || busy || orbitsCount === 0 || !!integrationError} onclick={oncontinueorbit}>Continue</button>
    <button type="button" class="small" disabled={busy || orbitsCount === 0} onclick={onundoorbit}>Undo</button>
    <button type="button" class="small danger" disabled={busy || orbitsCount === 0} onclick={onclearorbits}>Clear</button>
  </div>
</section>

<section class="card">
  <strong>Separatrices ({separatricesCount})</strong>
  <div class="btn-row">
    <button type="button" class="small primary" disabled={!hasStudy || busy || !!integrationError} onclick={onautoportrait}>Auto Portrait</button>
    <button type="button" class="small" disabled={!hasStudy || busy || !!integrationError} onclick={onplotallseps}>Plot All Separatrices</button>
    <button type="button" class="small danger" disabled={busy || separatricesCount === 0} onclick={onclearseps}>Clear</button>
  </div>
  {#if connections.length > 0}
    <ul class="lc-list">
      {#each connections as c}
        <li class="mono">
          {c.kind}: #{c.from_sing}{c.kind === 'heteroclinic' ? ` → #${c.to_sing}` : ''} (d={c.min_distance.toFixed(4)})
        </li>
      {/each}
    </ul>
  {/if}
</section>

<section class="card">
  <strong>Arbitrary Curve &amp; Isocline</strong>
  <label>Curve g(x, y) = 0<input type="text" class="mono" bind:value={curveExpr} /></label>
  <div class="grid-2">
    <label>Box ±<input type="number" min="0.5" step="0.5" bind:value={curveBound} /></label>
    <label>VF #<input type="number" min="0" max={Math.max(0, vfCount - 1)} bind:value={isoVfIndex} /></label>
  </div>
  <div class="btn-row">
    <button type="button" class="small" disabled={!hasStudy || busy} onclick={onplotcurve}>Plot Curve</button>
    <button type="button" class="small" disabled={busy || arbitraryCurveCount === 0} onclick={onundocurve}>Undo</button>
    <button type="button" class="small danger" disabled={busy || arbitraryCurveCount === 0} onclick={onclearcurves}>Clear Curves</button>
  </div>
  <label>Isocline slope k (blank = P=0)<input type="text" class="mono" bind:value={isoSlope} placeholder="0" /></label>
  <div class="btn-row">
    <button type="button" class="small" disabled={!hasStudy || busy} onclick={onplotisocline}>Plot Isocline</button>
    <button type="button" class="small" disabled={busy || isoclineCount === 0} onclick={onundoisocline}>Undo</button>
    <button type="button" class="small danger" disabled={busy || isoclineCount === 0} onclick={onclearisoclines}>Clear Iso.</button>
  </div>
</section>

<section class="card">
  <strong>Limit Cycles ({limitCycles.length})</strong>
  <div class="grid-2">
    <label class="span-2">
      Section coords
      <select bind:value={lcSectionMode}>
        <option value="r2">Cartesian R² (x, y)</option>
        <option value="view">Current view ({viewKind.toUpperCase()})</option>
      </select>
    </label>
    <label>x0<input type="number" step="0.1" bind:value={lcX0} /></label>
    <label>y0<input type="number" step="0.1" bind:value={lcY0} /></label>
    <label>x1<input type="number" step="0.1" bind:value={lcX1} /></label>
    <label>y1<input type="number" step="0.1" bind:value={lcY1} /></label>
    <label class="span-2">Grid samples<input type="number" min="4" max="200" bind:value={lcGrid} /></label>
  </div>
  <div class="btn-row">
    <button type="button" class="small primary" disabled={!hasStudy || busy || !!integrationError} onclick={onsearchlc}>Search Limit Cycles</button>
    <button type="button" class="small" disabled={busy || limitCycles.length === 0} onclick={onundolc}>Undo</button>
    <button type="button" class="small danger" disabled={busy || limitCycles.length === 0} onclick={onclearlc}>Clear</button>
  </div>
  {#if limitCycles.length > 0}
    <ul class="lc-list">
      {#each limitCycles as lc, i}
        <li class="mono">
          #{i} {lc.stability} — T={(lc.period ?? 0).toFixed(3)}, μ={lc.floquet_multiplier.toFixed(4)} @ ({lc.seed_r2[0].toFixed(2)}, {lc.seed_r2[1].toFixed(2)})
        </li>
      {/each}
    </ul>
  {/if}
  {#if lastLcSearch}
    <ReturnMapPlot search={lastLcSearch} />
  {/if}
</section>

<details class="card">
  <summary><strong>Integration Parameters (RK7/8)</strong></summary>
  <div class="grid-2">
    <label>h_min<input type="number" min="1e-12" step="1e-6" class={{ 'invalid-input': !Number.isFinite(integration.h_min) || integration.h_min <= 0 || integration.h_min > integration.h_max }} bind:value={integration.h_min} onchange={onsyncintegration} /></label>
    <label>h_max<input type="number" min="1e-12" step="0.01" class={{ 'invalid-input': !Number.isFinite(integration.h_max) || integration.h_max <= 0 || integration.h_min > integration.h_max }} bind:value={integration.h_max} onchange={onsyncintegration} /></label>
    <label>step<input type="number" min="1e-10" step="0.001" class={{ 'invalid-input': !Number.isFinite(integration.step_size) || integration.step_size <= 0 }} bind:value={integration.step_size} onchange={onsyncintegration} /></label>
    <label>tol<input type="number" min="1e-14" step="1e-8" class={{ 'invalid-input': !Number.isFinite(integration.tolerance) || integration.tolerance <= 0 }} bind:value={integration.tolerance} onchange={onsyncintegration} /></label>
    <label>max pts<input type="number" min="1" max="50000" step="1" class={{ 'invalid-input': !Number.isFinite(integration.max_points) || integration.max_points < 1 || integration.max_points > 50000 }} bind:value={integration.max_points} onchange={onsyncintegration} /></label>
    <label>branch h<input type="number" min="1e-10" step="1e-4" class={{ 'invalid-input': !Number.isFinite(integration.branch_h_min) || integration.branch_h_min <= 0 }} bind:value={integration.branch_h_min} onchange={onsyncintegration} /></label>
    <label class="checkbox span-2">
      <input type="checkbox" bind:checked={integration.use_original_vf} onchange={onsyncintegration} />
      Use original VF
    </label>
  </div>
  {#if integrationError}
    <div class="error-box" role="alert">{integrationError}</div>
  {/if}
</details>

<style>
  .lc-list {
    margin: 0;
    padding-inline-start: 1.1rem;
    font-size: 0.74rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
</style>
