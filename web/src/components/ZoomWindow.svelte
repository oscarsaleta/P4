<script lang="ts">
  import PlotCanvas from './PlotCanvas.svelte';
  import { CancelledError, type EngineClient } from '../lib/engineClient';
  import { findSelectedSeparatrixIndex } from '../lib/separatrixInspector';
  import { parseBoundInput, sanitizeViewSettings } from '../lib/viewBounds';
  import type {
    ColorPalette,
    SceneSnapshot,
    ViewKind,
    ViewSettings,
  } from '../lib/types';

  interface Props {
    id: number;
    engine: EngineClient;
    view: ViewSettings;
    palette: ColorPalette;
    studyKey: number;
    overlayKey: number;
    showFlowArrows?: boolean;
    highlightedSingularityIndex?: number | null;
    selectedSeparatrixTarget?: { singIndex: number; branchIndex: number } | null;
    onhoversingularity?: (index: number | null) => void;
    onclose: (id: number) => void;
    onupdateview: (id: number, view: ViewSettings) => void;
  }

  let {
    id,
    engine,
    view,
    palette,
    studyKey,
    overlayKey,
    showFlowArrows = true,
    highlightedSingularityIndex = null,
    selectedSeparatrixTarget = null,
    onhoversingularity,
    onclose,
    onupdateview,
  }: Props = $props();

  let localScene = $state.raw<SceneSnapshot | null>(null);
  let err = $state<string | null>(null);
  let reqSeq = 0;

  async function refresh(v: ViewSettings): Promise<void> {
    if (studyKey === 0) {
      reqSeq += 1;
      localScene = null;
      err = null;
      return;
    }
    const seq = ++reqSeq;
    err = null;
    try {
      const safeView = sanitizeViewSettings(v);
      const snap = await engine.projectFullScene(safeView);
      if (seq === reqSeq) {
        localScene = snap;
      }
    } catch (e) {
      if (seq === reqSeq) {
        err = e instanceof CancelledError ? null : e instanceof Error ? e.message : String(e);
      }
    }
  }

  function updateBound(key: 'x_min' | 'x_max' | 'y_min' | 'y_max', input: HTMLInputElement): void {
    const parsed = parseBoundInput(input.value);
    if (parsed === null) {
      input.value = String(view[key]);
      return;
    }
    const next = sanitizeViewSettings({ ...view, [key]: parsed }, view);
    onupdateview(id, next);
  }

  $effect(() => {
    void studyKey;
    void overlayKey;
    const v = $state.snapshot(view) as ViewSettings;
    void refresh(v);
  });

  const scene = $derived({
    study: localScene?.study ?? null,
    orbits: localScene?.orbits ?? [],
    separatrices: localScene?.separatrices ?? [],
    arbitraryCurves: localScene?.arbitrary_curves ?? [],
    isoclines: localScene?.isoclines ?? [],
    limitCycles: localScene?.limit_cycles ?? [],
    connections: localScene?.connections ?? [],
    view,
    palette,
    showFlowArrows,
    highlightedSingularityIndex,
    selectedSeparatrixIndex: findSelectedSeparatrixIndex(
      localScene?.separatrices ?? [],
      selectedSeparatrixTarget?.singIndex ?? null,
      selectedSeparatrixTarget?.branchIndex ?? null,
    ),
  });

  const kinds: { value: ViewKind; label: string }[] = [
    { value: 'plane', label: 'Plane' },
    { value: 'disc', label: 'Disc' },
    { value: 'u1', label: 'U1' },
    { value: 'u2', label: 'U2' },
    { value: 'v1', label: 'V1' },
    { value: 'v2', label: 'V2' },
  ];
</script>

<article class="zoom-card">
  <header class="zoom-head">
    <strong>Zoom View #{id}</strong>
    <div class="zoom-controls">
      <select
        aria-label="Zoom view kind"
        value={view.kind}
        onchange={(e) =>
          onupdateview(id, { ...view, kind: (e.currentTarget as HTMLSelectElement).value as ViewKind })}
      >
        {#each kinds as k}
          <option value={k.value}>{k.label}</option>
        {/each}
      </select>
      {#if view.kind === 'plane'}
        <input
          type="number"
          step="0.5"
          aria-label="x min"
          value={view.x_min}
          onchange={(e) => updateBound('x_min', e.currentTarget as HTMLInputElement)}
        />
        <input
          type="number"
          step="0.5"
          aria-label="x max"
          value={view.x_max}
          onchange={(e) => updateBound('x_max', e.currentTarget as HTMLInputElement)}
        />
        <input
          type="number"
          step="0.5"
          aria-label="y min"
          value={view.y_min}
          onchange={(e) => updateBound('y_min', e.currentTarget as HTMLInputElement)}
        />
        <input
          type="number"
          step="0.5"
          aria-label="y max"
          value={view.y_max}
          onchange={(e) => updateBound('y_max', e.currentTarget as HTMLInputElement)}
        />
      {/if}
      <button type="button" class="small danger" onclick={() => onclose(id)}>×</button>
    </div>
  </header>
  {#if err}
    <p class="zoom-err">{err}</p>
  {/if}
  <PlotCanvas
    {scene}
    height="260px"
    label="Secondary zoom viewport #{id}"
    {onhoversingularity}
  />
</article>

<style>
  .zoom-card {
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    padding: 0.45rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    min-inline-size: 0;
  }

  .zoom-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.8rem;
  }

  .zoom-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem;
  }

  .zoom-controls select {
    inline-size: auto;
    padding: 0.15rem 0.35rem;
  }

  .zoom-controls input {
    inline-size: 3.6rem;
    padding: 0.15rem 0.25rem;
    font-size: 0.75rem;
  }

  .zoom-err {
    margin: 0;
    color: var(--danger);
    font-size: 0.75rem;
  }
</style>
