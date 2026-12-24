<script lang="ts">
  import PlotCanvas from './PlotCanvas.svelte';
  import type { EngineClient } from '../lib/engineClient';
  import type {
    ColorPalette,
    LimitCycleDto,
    OrbitDto,
    PolylineDto,
    StudyResult,
    ViewKind,
    ViewSettings,
  } from '../lib/types';

  interface Props {
    id: number;
    engine: EngineClient;
    view: ViewSettings;
    palette: ColorPalette;
    studyKey: number;
    onclose: (id: number) => void;
    onupdateview: (id: number, view: ViewSettings) => void;
  }

  let { id, engine, view, palette, studyKey, onclose, onupdateview }: Props = $props();

  let localStudy = $state<StudyResult | null>(null);
  let emptyOrbits: OrbitDto[] = [];
  let emptyCurves: PolylineDto[] = [];
  let emptyCycles: LimitCycleDto[] = [];
  let err = $state<string | null>(null);

  async function refresh(nextView?: ViewSettings): Promise<void> {
    if (nextView) onupdateview(id, nextView);
    if (studyKey === 0) return;
    err = null;
    try {
      const v = $state.snapshot(nextView ?? view) as ViewSettings;
      localStudy = await engine.projectScene(v);
    } catch (e) {
      err = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void studyKey;
    void refresh();
  });

  const scene = $derived({
    study: localStudy,
    orbits: emptyOrbits,
    separatrices: emptyOrbits,
    arbitraryCurves: emptyCurves,
    isoclines: emptyCurves,
    limitCycles: emptyCycles,
    view,
    palette,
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
          refresh({ ...view, kind: (e.currentTarget as HTMLSelectElement).value as ViewKind })}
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
          onchange={(e) => refresh({ ...view, x_min: Number((e.currentTarget as HTMLInputElement).value) })}
        />
        <input
          type="number"
          step="0.5"
          aria-label="x max"
          value={view.x_max}
          onchange={(e) => refresh({ ...view, x_max: Number((e.currentTarget as HTMLInputElement).value) })}
        />
        <input
          type="number"
          step="0.5"
          aria-label="y min"
          value={view.y_min}
          onchange={(e) => refresh({ ...view, y_min: Number((e.currentTarget as HTMLInputElement).value) })}
        />
        <input
          type="number"
          step="0.5"
          aria-label="y max"
          value={view.y_max}
          onchange={(e) => refresh({ ...view, y_max: Number((e.currentTarget as HTMLInputElement).value) })}
        />
      {/if}
      <button type="button" class="small danger" onclick={() => onclose(id)}>×</button>
    </div>
  </header>
  {#if err}
    <p class="zoom-err">{err}</p>
  {/if}
  <PlotCanvas {scene} height="260px" label="Secondary zoom viewport #{id}" />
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
