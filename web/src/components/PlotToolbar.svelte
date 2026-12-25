<script lang="ts">
  export type ToolMode = 'pan' | 'orbit_fwd' | 'orbit_bwd' | 'orbit_both' | 'pick_sep' | 'pick_lc';

  interface Props {
    toolMode: ToolMode;
    showDirectionField: boolean;
    showFlowArrows: boolean;
    svgLegend: boolean;
    pngScale: number;
    hasStudy: boolean;
    busy: boolean;
    integrationError: string | null;
    onselecttool: (mode: ToolMode) => void;
    ontogglefield: () => void;
    onautoportrait: () => void;
    onaddzoom: () => void;
    onexportsvg: () => void;
    onexportpdf: () => void;
    onexporttikz: () => void;
    onexportpng: () => void;
  }

  let {
    toolMode,
    showDirectionField = $bindable(),
    showFlowArrows = $bindable(),
    svgLegend = $bindable(),
    pngScale = $bindable(),
    hasStudy,
    busy,
    integrationError,
    onselecttool,
    ontogglefield,
    onautoportrait,
    onaddzoom,
    onexportsvg,
    onexportpdf,
    onexporttikz,
    onexportpng,
  }: Props = $props();

  const toolButtons: { mode: ToolMode; label: string; hotkey: string }[] = [
    { mode: 'pan', label: 'Pan', hotkey: '1' },
    { mode: 'orbit_fwd', label: 'Orbit +', hotkey: '2' },
    { mode: 'orbit_bwd', label: 'Orbit −', hotkey: '3' },
    { mode: 'orbit_both', label: 'Orbit ±', hotkey: '4' },
    { mode: 'pick_sep', label: 'Pick Sep.', hotkey: '5' },
    { mode: 'pick_lc', label: 'LC Segment', hotkey: '6' },
  ];
</script>

<div class="toolbar">
  <div class="btn-row" role="group" aria-label="Canvas click mode">
    {#each toolButtons as tb}
      <button
        type="button"
        class={{ small: true, primary: toolMode === tb.mode }}
        title={`${tb.label} (${tb.hotkey})`}
        onclick={() => onselecttool(tb.mode)}
      >
        {tb.label}
      </button>
    {/each}
  </div>

  <div class="btn-row">
    <label class="inline-check" title="Toggle normalized direction field arrows (F)">
      <input type="checkbox" bind:checked={showDirectionField} onchange={ontogglefield} />
      Field
    </label>
    <label class="inline-check" title="Toggle directional arrowheads on orbits, separatrices, and limit cycles">
      <input type="checkbox" bind:checked={showFlowArrows} />
      Arrows
    </label>
    <button type="button" class="small primary" title="Generate Auto Portrait (A)" disabled={!hasStudy || busy || !!integrationError} onclick={onautoportrait}>Auto Portrait</button>
    <button type="button" class="small" onclick={onaddzoom}>+ Zoom View</button>
    <label class="inline-check">
      <input type="checkbox" bind:checked={svgLegend} />
      Legend
    </label>
    <button type="button" class="small" onclick={onexportsvg}>Export SVG</button>
    <button type="button" class="small" onclick={onexportpdf}>PDF</button>
    <button type="button" class="small" onclick={onexporttikz}>TikZ</button>
    <select aria-label="PNG scale" class="scale-select" bind:value={pngScale}>
      <option value={1}>1×</option>
      <option value={2}>2×</option>
      <option value={3}>3×</option>
    </select>
    <button type="button" class="small" onclick={onexportpng}>Export PNG</button>
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.4rem;
  }

  .scale-select {
    inline-size: 3.4rem;
    padding: 0.15rem 0.25rem;
    font-size: 0.78rem;
  }
</style>
