<script lang="ts">
  import ParameterSliders from './ParameterSliders.svelte';
  import type { VectorFieldSpec } from '../lib/types';

  interface Props {
    vectorFields: VectorFieldSpec[];
    refreshLimitCyclesOnScrub: boolean;
    isbusy: boolean;
    onaddvf: () => void;
    onremovevf: (i: number) => void;
    onaddparam: (vfIdx: number) => void;
    onremoveparam: (vfIdx: number, pIdx: number) => void;
    onchangeparam: (vfIdx: number, pIdx: number, nextValue: string) => void;
    onrefreshlcchange: (enabled: boolean) => void;
  }

  let {
    vectorFields = $bindable(),
    refreshLimitCyclesOnScrub,
    isbusy,
    onaddvf,
    onremovevf,
    onaddparam,
    onremoveparam,
    onchangeparam,
    onrefreshlcchange,
  }: Props = $props();
</script>

{#each vectorFields as vf, i}
  <fieldset class="card">
    <legend>
      Vector Field #{i}
      {#if vectorFields.length > 1}
        <button type="button" class="small danger" onclick={() => onremovevf(i)}>Remove</button>
      {/if}
    </legend>
    <label>dx/dt = <input type="text" class="mono" bind:value={vf.xdot} /></label>
    <label>dy/dt = <input type="text" class="mono" bind:value={vf.ydot} /></label>
    <label>GCF (0 = auto) <input type="text" class="mono" bind:value={vf.gcf} /></label>
    <div class="sub-header">
      <span>Parameters</span>
      <button type="button" class="small" onclick={() => onaddparam(i)}>+ Param</button>
    </div>
    {#each vf.params as p, j}
      <div class="row-3">
        <input type="text" class="mono" aria-label="Parameter name" bind:value={p.label} placeholder="mu" />
        <input type="text" class="mono" aria-label="Parameter value" bind:value={p.value} placeholder="0.2" />
        <button type="button" class="small danger" onclick={() => onremoveparam(i, j)}>×</button>
      </div>
    {/each}
  </fieldset>
{/each}
<button type="button" onclick={onaddvf}>+ Add Vector Field Piece</button>
<ParameterSliders
  {vectorFields}
  refreshLimitCycles={refreshLimitCyclesOnScrub}
  {isbusy}
  {onchangeparam}
  {onrefreshlcchange}
/>
