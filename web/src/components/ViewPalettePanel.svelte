<script lang="ts">
  import type { ColorPalette, ViewKind, ViewSettings } from '../lib/types';

  interface Props {
    view: ViewSettings;
    colors: ColorPalette;
    showDirectionField: boolean;
    dirFieldDensity: number;
    showFlowArrows: boolean;
    onviewchange: () => void;
    onrefreshdirectionfield: () => void;
    onapplylightpreset: () => void;
    onapplydarkpreset: () => void;
    onresetpalette: () => void;
  }

  let {
    view = $bindable(),
    colors = $bindable(),
    showDirectionField = $bindable(),
    dirFieldDensity = $bindable(),
    showFlowArrows = $bindable(),
    onviewchange,
    onrefreshdirectionfield,
    onapplylightpreset,
    onapplydarkpreset,
    onresetpalette,
  }: Props = $props();

  const viewOptions: { value: ViewKind; label: string }[] = [
    { value: 'disc', label: 'Poincaré / PL Disc' },
    { value: 'plane', label: 'Planar (x, y)' },
    { value: 'u1', label: 'Chart U1' },
    { value: 'u2', label: 'Chart U2' },
    { value: 'v1', label: 'Chart V1' },
    { value: 'v2', label: 'Chart V2' },
  ];

  const paletteKeys: { key: keyof ColorPalette; label: string }[] = [
    { key: 'background', label: 'Background' },
    { key: 'foreground', label: 'Axes / frame' },
    { key: 'orbit', label: 'Orbit' },
    { key: 'sep_stable', label: 'Sep. stable' },
    { key: 'sep_unstable', label: 'Sep. unstable' },
    { key: 'gcf', label: 'GCF' },
    { key: 'separating_curve', label: 'Sep. curve' },
    { key: 'arbitrary_curve', label: 'Arb. curve' },
    { key: 'isocline', label: 'Isocline' },
    { key: 'limit_cycle_stable', label: 'LC stable' },
    { key: 'limit_cycle_unstable', label: 'LC unstable' },
    { key: 'saddle', label: 'Saddle' },
    { key: 'node_stable', label: 'Node stable' },
    { key: 'node_unstable', label: 'Node unstable' },
    { key: 'center', label: 'Center' },
  ];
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
  <div class="sub-header">
    <strong>Palette</strong>
    <span class="btn-row">
      <button type="button" class="small" onclick={onapplylightpreset}>Light</button>
      <button type="button" class="small" onclick={onapplydarkpreset}>Dark</button>
      <button type="button" class="small" onclick={onresetpalette}>Reset</button>
    </span>
  </div>
  <div class="palette-grid">
    {#each paletteKeys as pk}
      <label class="color-row">
        <input type="color" bind:value={colors[pk.key]} />
        <span>{pk.label}</span>
      </label>
    {/each}
  </div>
</section>

<style>
  .palette-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.35rem;
  }

  .color-row {
    flex-direction: row;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.76rem;
    color: var(--text);
  }

  .color-row input[type='color'] {
    inline-size: 1.7rem;
    block-size: 1.4rem;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: transparent;
  }
</style>
