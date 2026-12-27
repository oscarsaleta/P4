<script lang="ts">
  import type { StudyMode, StudySettings } from '../lib/types';

  interface Props {
    study: StudySettings;
  }

  let { study = $bindable() }: Props = $props();

  const modeOptions: { value: StudyMode; label: string }[] = [
    { value: 'all', label: 'All (Finite + Infinite)' },
    { value: 'finite_only', label: 'Finite only' },
    { value: 'infinite_only', label: 'Infinite only' },
    { value: 'one_point', label: 'One point' },
  ];
</script>

<div class="grid-2">
  <label class="span-2">
    Study Mode
    <select bind:value={study.mode}>
      {#each modeOptions as m}
        <option value={m.value}>{m.label}</option>
      {/each}
    </select>
  </label>
  <label class="checkbox span-2">
    <input type="checkbox" bind:checked={study.numeric} />
    Numeric evaluation fallback
  </label>
  <label class="checkbox span-2">
    <input type="checkbox" bind:checked={study.test_sep} />
    Test separatrices
  </label>
  <label
    title="Zero-test tolerance exponent n (legacy P4 'Accuracy'): values with |v| < 10^(-n) are treated as zero during singularity classification and Lyapunov checks (default: 15 for float64)."
  >
    Zero tol. (10⁻ⁿ)
    <input type="number" min="1" max="30" bind:value={study.precision} />
  </label>
  <label
    title="Working decimal digits for arbitrary-precision MpFloat arithmetic (legacy P4 'Precision'). Set to 0 for automatic sizing: max(2 × zero_tol + 20, 40) digits (50 at default 15)."
  >
    Working digits (0=auto)
    <input type="number" min="0" max="100" bind:value={study.precision0} />
  </label>
  <label>Epsilon<input type="number" step="0.001" bind:value={study.epsilon} /></label>
  <label>Weakness<input type="number" min="0" max="12" bind:value={study.weakness_level} /></label>
  <label>Taylor lvl<input type="number" min="2" max="32" bind:value={study.taylor_level} /></label>
  <label>Max blow-up<input type="number" min="1" max="32" bind:value={study.max_level} /></label>
  <label>Weight p<input type="number" min="1" bind:value={study.p} /></label>
  <label>Weight q<input type="number" min="1" bind:value={study.q} /></label>
  {#if study.mode === 'one_point'}
    <label>x0<input type="number" step="0.1" bind:value={study.x0} /></label>
    <label>y0<input type="number" step="0.1" bind:value={study.y0} /></label>
  {/if}
</div>

<style>
  .grid-2 {
    align-items: end;
  }
</style>
