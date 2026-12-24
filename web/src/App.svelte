<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Legend from './components/Legend.svelte';
  import PlotCanvas from './components/PlotCanvas.svelte';
  import { CancelledError, EngineClient } from './lib/engineClient';
  import {
    defaultProject,
    type LimitCycleDto,
    type OrbitDto,
    type PolylineDto,
    type Project,
    type StudyMode,
    type StudyResult,
    type ViewKind,
  } from './lib/types';

  const STORAGE_KEY = 'p4-web-project-v1';

  const engine = new EngineClient();

  let project = $state<Project>(loadSavedProject());
  let examples = $state<Project[]>([]);
  let wasmVersion = $state('...');
  let studyResult = $state<StudyResult | null>(null);
  let orbits = $state<OrbitDto[]>([]);
  let separatrices = $state<OrbitDto[]>([]);
  let arbitraryCurves = $state<PolylineDto[]>([]);
  let isoclines = $state<PolylineDto[]>([]);
  let limitCycles = $state<LimitCycleDto[]>([]);

  let busy = $state(false);
  let progress = $state(0);
  let statusMsg = $state('Ready');
  let errorMsg = $state<string | null>(null);
  let sidebarTab = $state<'equations' | 'piecewise' | 'study' | 'view'>('equations');
  let outputTab = $state<'singularities' | 'fin' | 'inf'>('singularities');
  let fileInputEl: HTMLInputElement | undefined = $state();

  function loadSavedProject(): Project {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Project;
        if (parsed && Array.isArray(parsed.vector_fields) && parsed.vector_fields.length > 0) {
          return parsed;
        }
      }
    } catch {
      // ignore invalid localStorage
    }
    return defaultProject();
  }

  $effect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(project));
    } catch {
      // ignore storage quota errors
    }
  });

  onMount(async () => {
    try {
      const [ver, exs] = await Promise.all([engine.version(), engine.builtinExamples()]);
      wasmVersion = ver;
      examples = exs;
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
      statusMsg = 'Initialization failed';
    }
  });

  onDestroy(() => {
    engine.dispose();
  });

  async function runStudy(): Promise<void> {
    if (busy) return;
    busy = true;
    errorMsg = null;
    progress = 0;
    statusMsg = 'Starting study...';
    orbits = [];
    separatrices = [];
    arbitraryCurves = [];
    isoclines = [];
    limitCycles = [];
    try {
      const snapshot = $state.snapshot(project) as Project;
      const res = await engine.study(snapshot, (frac, msg) => {
        progress = frac;
        statusMsg = msg;
      });
      studyResult = res;
      progress = 1;
      statusMsg = `Done — ${res.singularities.length} singularities`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  function cancelStudy(): void {
    engine.cancel();
    busy = false;
    studyResult = null;
    orbits = [];
    separatrices = [];
    arbitraryCurves = [];
    isoclines = [];
    limitCycles = [];
    statusMsg = 'Cancelled';
  }

  async function loadExample(idx: number): Promise<void> {
    if (busy) return;
    const ex = examples[idx];
    if (!ex) return;
    project = structuredClone($state.snapshot(ex)) as Project;
    await runStudy();
  }

  function addVectorField(): void {
    project.vector_fields.push({ xdot: 'x', ydot: '-y', gcf: '0', params: [] });
  }

  function removeVectorField(i: number): void {
    if (project.vector_fields.length <= 1) return;
    project.vector_fields.splice(i, 1);
  }

  function addParam(vfIdx: number): void {
    project.vector_fields[vfIdx].params.push({ label: 'a', value: '1' });
  }

  function removeParam(vfIdx: number, pIdx: number): void {
    project.vector_fields[vfIdx].params.splice(pIdx, 1);
  }

  function addSeparatingCurve(): void {
    project.separating_curves.push({ expr: 'x', num_points: 400 });
  }

  function removeSeparatingCurve(i: number): void {
    project.separating_curves.splice(i, 1);
  }

  function addRegion(): void {
    const signs = project.separating_curves.map(() => 1);
    project.vf_regions.push({ index: 0, signs });
  }

  function removeRegion(i: number): void {
    project.vf_regions.splice(i, 1);
  }

  function saveJson(): void {
    const blob = new Blob([JSON.stringify(project, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${project.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'p4-project'}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  async function handleFileImport(e: Event): Promise<void> {
    if (busy) return;
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    errorMsg = null;
    try {
      const text = await file.text();
      if (file.name.toLowerCase().endsWith('.inp')) {
        project = await engine.importInp(text);
      } else {
        project = await engine.parseProject(text);
      }
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      input.value = '';
    }
  }

  async function handleViewChange(): Promise<void> {
    if (!Number.isFinite(project.view.projection) || project.view.projection > 0) {
      project.view.projection = 0;
    }
    if (!studyResult || busy) return;
    try {
      const v = $state.snapshot(project.view);
      const snap = await engine.projectFullScene(v);
      studyResult = snap.study;
      orbits = snap.orbits;
      separatrices = snap.separatrices;
      limitCycles = snap.limit_cycles;
      arbitraryCurves = snap.arbitrary_curves;
      isoclines = snap.isoclines;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  const scene = $derived({
    study: studyResult,
    orbits,
    separatrices,
    arbitraryCurves,
    isoclines,
    limitCycles,
    view: project.view,
    palette: project.colors,
  });

  const modeOptions: { value: StudyMode; label: string }[] = [
    { value: 'all', label: 'All (Finite + Infinite)' },
    { value: 'finite_only', label: 'Finite only' },
    { value: 'infinite_only', label: 'Infinite only' },
    { value: 'one_point', label: 'One point' },
  ];

  const viewOptions: { value: ViewKind; label: string }[] = [
    { value: 'disc', label: 'Poincaré / PL Disc' },
    { value: 'plane', label: 'Planar (x, y)' },
    { value: 'u1', label: 'Chart U1' },
    { value: 'u2', label: 'Chart U2' },
    { value: 'v1', label: 'Chart V1' },
    { value: 'v2', label: 'Chart V2' },
  ];
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <strong>P4</strong>
      <span class="ver mono">v{wasmVersion}</span>
      <input
        type="text"
        class="proj-name"
        aria-label="Project name"
        bind:value={project.name}
      />
    </div>

    <div class="actions">
      {#if examples.length > 0}
        <select
          aria-label="Load example"
          class="example-select"
          disabled={busy}
          onchange={(e) => {
            const idx = Number((e.currentTarget as HTMLSelectElement).value);
            if (!Number.isNaN(idx) && idx >= 0) loadExample(idx);
            (e.currentTarget as HTMLSelectElement).value = '';
          }}
        >
          <option value="">Examples…</option>
          {#each examples as ex, i}
            <option value={i}>{ex.name}</option>
          {/each}
        </select>
      {/if}

      <button type="button" onclick={saveJson}>Save JSON</button>
      <button type="button" disabled={busy} onclick={() => fileInputEl?.click()}>Import JSON / .inp</button>
      <input
        bind:this={fileInputEl}
        type="file"
        accept=".json,.inp"
        hidden
        onchange={handleFileImport}
      />

      {#if busy}
        <button type="button" class="danger" onclick={cancelStudy}>Cancel</button>
      {:else}
        <button type="button" class="primary" onclick={runStudy}>Run Study</button>
      {/if}
    </div>
  </header>

  <main class="workspace">
    <aside class="sidebar">
      <div class="tabs" role="tablist" aria-label="Configuration tabs">
        <button type="button" role="tab" aria-selected={sidebarTab === 'equations'} class={{ active: sidebarTab === 'equations' }} onclick={() => (sidebarTab = 'equations')}>Equations</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'piecewise'} class={{ active: sidebarTab === 'piecewise' }} onclick={() => (sidebarTab = 'piecewise')}>Piecewise</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'study'} class={{ active: sidebarTab === 'study' }} onclick={() => (sidebarTab = 'study')}>Study</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'view'} class={{ active: sidebarTab === 'view' }} onclick={() => (sidebarTab = 'view')}>View</button>
      </div>

      <div class="panel-body">
        {#if sidebarTab === 'equations'}
          {#each project.vector_fields as vf, i}
            <fieldset class="card">
              <legend>
                Vector Field #{i}
                {#if project.vector_fields.length > 1}
                  <button type="button" class="small danger" onclick={() => removeVectorField(i)}>Remove</button>
                {/if}
              </legend>
              <label>
                dx/dt =
                <input type="text" class="mono" bind:value={vf.xdot} />
              </label>
              <label>
                dy/dt =
                <input type="text" class="mono" bind:value={vf.ydot} />
              </label>
              <label>
                GCF (0 = auto)
                <input type="text" class="mono" bind:value={vf.gcf} />
              </label>

              <div class="sub-header">
                <span>Parameters</span>
                <button type="button" class="small" onclick={() => addParam(i)}>+ Param</button>
              </div>
              {#each vf.params as p, j}
                <div class="row-3">
                  <input type="text" class="mono" aria-label="Parameter name" bind:value={p.label} placeholder="mu" />
                  <input type="text" class="mono" aria-label="Parameter value" bind:value={p.value} placeholder="0.2" />
                  <button type="button" class="small danger" onclick={() => removeParam(i, j)}>×</button>
                </div>
              {/each}
            </fieldset>
          {/each}
          <button type="button" onclick={addVectorField}>+ Add Vector Field Piece</button>

        {:else if sidebarTab === 'piecewise'}
          <section class="card">
            <div class="sub-header">
              <strong>Separating Curves (f = 0)</strong>
              <button type="button" class="small" onclick={addSeparatingCurve}>+ Curve</button>
            </div>
            {#each project.separating_curves as c, i}
              <div class="row-2">
                <input type="text" class="mono" aria-label="Curve expression" bind:value={c.expr} />
                <button type="button" class="small danger" onclick={() => removeSeparatingCurve(i)}>×</button>
              </div>
            {/each}
            {#if project.separating_curves.length === 0}
              <p class="hint">No separating curves defined (smooth system).</p>
            {/if}
          </section>

          <section class="card">
            <div class="sub-header">
              <strong>VF Region Sign Assignments</strong>
              <button type="button" class="small" onclick={addRegion}>+ Region</button>
            </div>
            {#each project.vf_regions as r, i}
              <div class="row-3">
                <label>
                  VF #
                  <input type="number" min="0" bind:value={r.index} />
                </label>
                <label>
                  Signs (comma)
                  <input
                    type="text"
                    class="mono"
                    value={r.signs.join(',')}
                    onchange={(e) => {
                      const vals = (e.currentTarget as HTMLInputElement).value
                        .split(',')
                        .map((s) => (s.trim().startsWith('-') ? -1 : 1));
                      r.signs = vals;
                    }}
                  />
                </label>
                <button type="button" class="small danger" onclick={() => removeRegion(i)}>×</button>
              </div>
            {/each}
          </section>

        {:else if sidebarTab === 'study'}
          <div class="grid-2">
            <label class="span-2">
              Study Mode
              <select bind:value={project.study.mode}>
                {#each modeOptions as m}
                  <option value={m.value}>{m.label}</option>
                {/each}
              </select>
            </label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={project.study.numeric} />
              Numeric evaluation fallback
            </label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={project.study.test_sep} />
              Test separatrices
            </label>
            <label>Precision<input type="number" min="1" max="30" bind:value={project.study.precision} /></label>
            <label>Precision0<input type="number" min="0" max="100" bind:value={project.study.precision0} /></label>
            <label>Epsilon<input type="number" step="0.001" bind:value={project.study.epsilon} /></label>
            <label>Weakness<input type="number" min="0" max="12" bind:value={project.study.weakness_level} /></label>
            <label>Taylor lvl<input type="number" min="2" max="32" bind:value={project.study.taylor_level} /></label>
            <label>Max blow-up<input type="number" min="1" max="32" bind:value={project.study.max_level} /></label>
            <label>Weight p<input type="number" min="1" bind:value={project.study.p} /></label>
            <label>Weight q<input type="number" min="1" bind:value={project.study.q} /></label>
            {#if project.study.mode === 'one_point'}
              <label>x0<input type="number" step="0.1" bind:value={project.study.x0} /></label>
              <label>y0<input type="number" step="0.1" bind:value={project.study.y0} /></label>
            {/if}
          </div>

        {:else if sidebarTab === 'view'}
          <div class="grid-2">
            <label class="span-2">
              Projection View
              <select bind:value={project.view.kind} onchange={handleViewChange}>
                {#each viewOptions as v}
                  <option value={v.value}>{v.label}</option>
                {/each}
              </select>
            </label>
            <label class="span-2">
              Projection z-pole
              <input type="number" max="0" step="0.1" bind:value={project.view.projection} onchange={handleViewChange} />
            </label>
            <label>x min<input type="number" step="0.5" bind:value={project.view.x_min} onchange={handleViewChange} /></label>
            <label>x max<input type="number" step="0.5" bind:value={project.view.x_max} onchange={handleViewChange} /></label>
            <label>y min<input type="number" step="0.5" bind:value={project.view.y_min} onchange={handleViewChange} /></label>
            <label>y max<input type="number" step="0.5" bind:value={project.view.y_max} onchange={handleViewChange} /></label>
          </div>
        {/if}
      </div>

      <footer class="status-bar">
        <div class="status-row">
          <span>{statusMsg}</span>
          {#if busy}<span>{Math.round(progress * 100)}%</span>{/if}
        </div>
        {#if busy}
          <progress value={progress} max="1"></progress>
        {/if}
        {#if errorMsg}
          <div class="error-box" role="alert">{errorMsg}</div>
        {/if}
      </footer>
    </aside>

    <section class="content">
      <div class="plot-area">
        <PlotCanvas {scene} />
      </div>
      <Legend palette={project.colors} />

      <section class="output-panel">
        <div class="tabs" role="tablist" aria-label="Study output tabs">
          <button type="button" role="tab" aria-selected={outputTab === 'singularities'} class={{ active: outputTab === 'singularities' }} onclick={() => (outputTab = 'singularities')}>
            Singularities ({studyResult?.singularities.length ?? 0})
          </button>
          <button type="button" role="tab" aria-selected={outputTab === 'fin'} class={{ active: outputTab === 'fin' }} onclick={() => (outputTab = 'fin')}>Finite Log</button>
          <button type="button" role="tab" aria-selected={outputTab === 'inf'} class={{ active: outputTab === 'inf' }} onclick={() => (outputTab = 'inf')}>Infinite Log</button>
        </div>

        <div class="output-body">
          {#if outputTab === 'singularities'}
            {#if studyResult && studyResult.singularities.length > 0}
              <table>
                <thead>
                  <tr><th>#</th><th>Chart</th><th>Coords</th><th>Type</th><th>Stability</th><th>Details</th></tr>
                </thead>
                <tbody>
                  {#each studyResult.singularities as s}
                    <tr>
                      <td>{s.index}</td>
                      <td class="mono">{s.chart}</td>
                      <td class="mono">({s.x0.toFixed(4)}, {s.y0.toFixed(4)})</td>
                      <td>{s.kind.replace('_', ' ')}</td>
                      <td>{s.stability ?? '—'}</td>
                      <td class="detail">{s.label}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {:else}
              <p class="hint">No singularities reported yet. Click <strong>Run Study</strong>.</p>
            {/if}
          {:else if outputTab === 'fin'}
            <pre class="log">{studyResult?.fin_log || 'No finite study log.'}</pre>
          {:else}
            <pre class="log">{studyResult?.inf_log || 'No infinite study log.'}</pre>
          {/if}
        </div>
      </section>
    </section>
  </main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-rows: auto 1fr;
    block-size: 100dvb;
  }

  .topbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    padding: 0.55rem 0.9rem;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .topbar > * {
    min-inline-size: 0;
  }

  .brand,
  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .ver {
    font-size: 0.78rem;
    padding: 0.1rem 0.4rem;
    border-radius: 999px;
    background: var(--surface-alt);
    color: var(--muted);
  }

  .proj-name {
    inline-size: min(14rem, 100%);
  }

  .example-select {
    inline-size: min(12rem, 100%);
  }

  .workspace {
    display: grid;
    grid-template-columns: minmax(290px, 340px) 1fr;
    min-block-size: 0;
  }

  @media (max-width: 860px) {
    .shell {
      block-size: auto;
      min-block-size: 100dvb;
    }

    .workspace {
      grid-template-columns: 1fr;
      grid-template-rows: auto auto;
    }
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    min-block-size: 0;
    min-inline-size: 0;
    background: var(--surface);
    border-inline-end: 1px solid var(--border);
  }

  .tabs {
    display: flex;
    gap: 0.2rem;
    padding: 0.4rem 0.5rem 0;
    border-block-end: 1px solid var(--border);
    overflow-x: auto;
  }

  .tabs button {
    border-radius: 6px 6px 0 0;
    border-block-end: none;
    background: transparent;
    font-size: 0.82rem;
    white-space: nowrap;
  }

  .tabs button.active {
    background: var(--surface-alt);
    color: var(--accent);
    font-weight: 600;
    border-color: var(--border);
  }

  .panel-body {
    flex: 1;
    overflow: auto;
    padding: 0.7rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .card {
    margin: 0;
    min-inline-size: 0;
    padding: 0.55rem 0.65rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .card legend {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.8rem;
    font-weight: 600;
  }

  .sub-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .row-2 {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.35rem;
    align-items: center;
  }

  .row-3 {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 0.35rem;
    align-items: end;
  }

  .grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.5rem;
  }

  .span-2 {
    grid-column: span 2;
  }

  .checkbox {
    flex-direction: row;
    align-items: center;
    gap: 0.45rem;
    color: var(--text);
  }

  .status-bar {
    padding: 0.5rem 0.7rem;
    border-block-start: 1px solid var(--border);
    font-size: 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .status-row {
    display: flex;
    justify-content: space-between;
    color: var(--muted);
  }

  progress {
    inline-size: 100%;
  }

  .error-box {
    color: var(--danger);
    font-size: 0.78rem;
    padding: 0.35rem 0.5rem;
    border-radius: 6px;
    border: 1px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    word-break: break-word;
  }

  .content {
    display: grid;
    grid-template-rows: minmax(340px, 1fr) auto minmax(150px, 210px);
    gap: 0.55rem;
    padding: 0.65rem;
    min-block-size: 0;
    min-inline-size: 0;
  }

  .plot-area {
    min-block-size: 0;
  }

  .output-panel {
    display: flex;
    flex-direction: column;
    min-block-size: 0;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  .output-body {
    flex: 1;
    overflow: auto;
    padding: 0.45rem 0.65rem;
  }

  table {
    inline-size: 100%;
    border-collapse: collapse;
    font-size: 0.78rem;
  }

  th,
  td {
    text-align: start;
    padding: 0.25rem 0.45rem;
    border-block-end: 1px solid var(--border);
    vertical-align: top;
  }

  th {
    color: var(--muted);
    font-weight: 600;
  }

  .detail {
    max-inline-size: 28rem;
    color: var(--muted);
  }

  .log {
    margin: 0;
    font-size: 0.76rem;
    white-space: pre-wrap;
    color: var(--text);
  }

  .hint {
    margin: 0.3rem 0;
    font-size: 0.8rem;
    color: var(--muted);
  }
</style>
