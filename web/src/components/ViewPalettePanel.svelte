<script lang="ts">
  import { defaultPalette, type ColorPalette, type ViewKind, type ViewSettings } from '../lib/types';

  interface Props {
    view: ViewSettings;
    colors: ColorPalette;
    showDirectionField: boolean;
    dirFieldDensity: number;
    showFlowArrows: boolean;
    onviewchange: () => void;
    onrefreshdirectionfield: () => void;
    oncolorchange: (key: keyof ColorPalette, value: string) => void;
    onapplylightpreset: () => void;
    onapplydarkpreset: () => void;
    onresetpalette: () => void;
    onsavepalette: () => void;
    onloadpalette: (file: File) => void;
  }

  let {
    view = $bindable(),
    colors,
    showDirectionField = $bindable(),
    dirFieldDensity = $bindable(),
    showFlowArrows = $bindable(),
    onviewchange,
    onrefreshdirectionfield,
    oncolorchange,
    onapplylightpreset,
    onapplydarkpreset,
    onresetpalette,
    onsavepalette,
    onloadpalette,
  }: Props = $props();

  let paletteFileInput: HTMLInputElement | undefined = $state();
  const fallbackPalette = defaultPalette();

  const viewOptions: { value: ViewKind; label: string }[] = [
    { value: 'disc', label: 'Poincaré / PL Disc' },
    { value: 'plane', label: 'Planar (x, y)' },
    { value: 'u1', label: 'Chart U1' },
    { value: 'u2', label: 'Chart U2' },
    { value: 'v1', label: 'Chart V1' },
    { value: 'v2', label: 'Chart V2' },
  ];

  const paletteGroups: { title: string; keys: { key: keyof ColorPalette; label: string }[] }[] = [
    {
      title: 'Frame & Background',
      keys: [
        { key: 'background', label: 'Background' },
        { key: 'foreground', label: 'Axes / frame' },
        { key: 'degenerate_inf', label: 'Sing. at ∞' },
      ],
    },
    {
      title: 'Curves & Trajectories',
      keys: [
        { key: 'orbit', label: 'Orbit' },
        { key: 'sep_stable', label: 'Sep. stable' },
        { key: 'sep_unstable', label: 'Sep. unstable' },
        { key: 'sep_center_stable', label: 'Sep. ctr-stable' },
        { key: 'sep_center_unstable', label: 'Sep. ctr-unstable' },
        { key: 'selected_sep', label: 'Selected sep.' },
        { key: 'gcf', label: 'GCF' },
        { key: 'arbitrary_curve', label: 'Arb. curve' },
        { key: 'isocline', label: 'Isocline' },
        { key: 'limit_cycle_stable', label: 'LC stable' },
        { key: 'limit_cycle_unstable', label: 'LC unstable' },
      ],
    },
    {
      title: 'Singularities',
      keys: [
        { key: 'saddle', label: 'Saddle' },
        { key: 'node_stable', label: 'Node stable' },
        { key: 'node_unstable', label: 'Node unstable' },
        { key: 'focus_stable', label: 'Focus stable' },
        { key: 'focus_unstable', label: 'Focus unstable' },
        { key: 'weak_focus_unknown', label: 'Weak focus (?)' },
        { key: 'center', label: 'Center' },
        { key: 'semi_elementary', label: 'Saddle-node (△)' },
        { key: 'non_elementary', label: 'Non-elementary' },
      ],
    },
    {
      title: 'Piecewise / Filippov',
      keys: [
        { key: 'separating_curve', label: 'Sep. curve' },
        { key: 'filippov_sliding', label: 'Sliding' },
        { key: 'filippov_escaping', label: 'Escaping' },
        { key: 'pseudo_equilibrium', label: 'Pseudo-eq.' },
        { key: 'fold_point', label: 'Fold point' },
      ],
    },
  ];

  function handlePaletteFilePick(e: Event): void {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (file) {
      onloadpalette(file);
    }
  }
</script>

<div class="grid-2">
  <label class="span-2">
    Projection View
    <select bind:value={view.kind} onchange={onviewchange}>
      {#each viewOptions as v}
        <option value={v.value}>{v.label}</option>
      {/each}
    </select>
  </label>
  <label class="span-2">
    Projection z-pole
    <input type="number" max="0" step="0.1" bind:value={view.projection} onchange={onviewchange} />
  </label>
  <label>x min<input type="number" step="0.5" bind:value={view.x_min} onchange={onviewchange} /></label>
  <label>x max<input type="number" step="0.5" bind:value={view.x_max} onchange={onviewchange} /></label>
  <label>y min<input type="number" step="0.5" bind:value={view.y_min} onchange={onviewchange} /></label>
  <label>y max<input type="number" step="0.5" bind:value={view.y_max} onchange={onviewchange} /></label>
  <label class="checkbox span-2">
    <input type="checkbox" bind:checked={showDirectionField} onchange={onrefreshdirectionfield} />
    Direction field (quiver)
  </label>
  <label class="span-2">
    Field density ({dirFieldDensity})
    <input
      type="range"
      min="8"
      max="28"
      step="2"
      bind:value={dirFieldDensity}
      disabled={!showDirectionField}
      onchange={onrefreshdirectionfield}
    />
  </label>
  <label class="checkbox span-2">
    <input type="checkbox" bind:checked={showFlowArrows} />
    Trajectory flow arrows
  </label>
</div>

<section class="card">
  <div class="sub-header palette-header">
    <strong>Palette</strong>
    <span class="btn-row palette-actions">
      <button type="button" class="small" onclick={onapplylightpreset}>P4 Classic Light</button>
      <button type="button" class="small" onclick={onapplydarkpreset}>P4 Classic Dark</button>
      <button type="button" class="small" onclick={onresetpalette}>Reset</button>
    </span>
  </div>
  <div class="btn-row palette-io">
    <button type="button" class="small" onclick={onsavepalette}>Save Palette (.json)</button>
    <button type="button" class="small" onclick={() => paletteFileInput?.click()}>
      Load Palette (.json)
    </button>
    <input
      bind:this={paletteFileInput}
      type="file"
      accept=".json,application/json"
      class="sr-only"
      aria-label="Load palette JSON file"
      onchange={handlePaletteFilePick}
    />
  </div>
  {#each paletteGroups as group}
    <div class="palette-group">
      <h4 class="group-title">{group.title}</h4>
      <div class="palette-grid">
        {#each group.keys as pk}
          <label class="color-row">
            <input
              type="color"
              value={colors[pk.key] ?? fallbackPalette[pk.key]}
              oninput={(e) => oncolorchange(pk.key, (e.currentTarget as HTMLInputElement).value)}
            />
            <span>{pk.label}</span>
          </label>
        {/each}
      </div>
    </div>
  {/each}
</section>

<style>
  .palette-header {
    flex-wrap: wrap;
    gap: 0.35rem;
  }

  .palette-actions {
    flex-wrap: wrap;
    gap: 0.25rem;
  }

  .palette-io {
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-block: 0.35rem;
  }

  .palette-group {
    margin-block-start: 0.45rem;
  }

  .group-title {
    margin: 0 0 0.25rem;
    font-size: 0.7rem;
    font-weight: 600;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .palette-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.3rem 0.4rem;
  }

  .color-row {
    flex-direction: row;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.74rem;
    color: var(--text);
  }

  .color-row input[type='color'] {
    inline-size: 1.55rem;
    block-size: 1.3rem;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: transparent;
    flex-shrink: 0;
  }

  .sr-only {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }
</style>
