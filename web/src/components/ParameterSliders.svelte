<script lang="ts">
  import { onDestroy } from 'svelte';
  import {
    formatParamValue,
    inferSliderBounds,
    parseNumericParam,
    stepAnimationValue,
    type AnimationMode,
    type SliderBounds,
  } from '../lib/paramSliders';
  import type { VectorFieldSpec } from '../lib/types';

  interface Props {
    vectorFields: VectorFieldSpec[];
    refreshLimitCycles?: boolean;
    onchangeparam: (vfIndex: number, paramIndex: number, nextValue: string) => void;
    onrefreshlcchange?: (enabled: boolean) => void;
    isbusy?: boolean;
  }

  let {
    vectorFields,
    refreshLimitCycles = false,
    onchangeparam,
    onrefreshlcchange,
    isbusy = false,
  }: Props = $props();

  interface SliderEntry {
    key: string;
    vfIndex: number;
    paramIndex: number;
    label: string;
    value: number;
  }

  const entries = $derived.by(() => {
    const out: SliderEntry[] = [];
    vectorFields.forEach((vf, vfIndex) => {
      vf.params.forEach((p, paramIndex) => {
        const label = p.label.trim();
        if (!label) return;
        const num = parseNumericParam(p.value);
        if (num === null) return;
        out.push({
          key: `${vfIndex}:${paramIndex}:${label}`,
          vfIndex,
          paramIndex,
          label,
          value: num,
        });
      });
    });
    return out;
  });

  let customBounds = $state<Record<string, SliderBounds>>({});
  let playingKey = $state<string | null>(null);
  let animDir = $state<1 | -1>(1);
  let animMode = $state<AnimationMode>('bounce');
  let animDelayMs = $state(250);
  let animTimer: ReturnType<typeof setTimeout> | null = null;

  function getBounds(entry: SliderEntry): SliderBounds {
    return customBounds[entry.key] ?? inferSliderBounds(entry.value);
  }

  function setBound(entry: SliderEntry, field: keyof SliderBounds, raw: number): void {
    if (!Number.isFinite(raw)) return;
    const base = getBounds(entry);
    const next: SliderBounds = { ...base, [field]: field === 'step' ? Math.max(1e-6, Math.abs(raw)) : raw };
    customBounds = { ...customBounds, [entry.key]: next };
  }

  function stopAnim(): void {
    if (animTimer !== null) {
      clearTimeout(animTimer);
      animTimer = null;
    }
    playingKey = null;
  }

  function scheduleNextTick(): void {
    if (animTimer !== null) clearTimeout(animTimer);
    if (playingKey === null) return;
    animTimer = setTimeout(() => {
      if (playingKey === null) return;
      if (isbusy) {
        scheduleNextTick();
        return;
      }
      const entry = entries.find((e) => e.key === playingKey);
      if (!entry) {
        stopAnim();
        return;
      }
      const b = getBounds(entry);
      const { next, direction } = stepAnimationValue(
        entry.value,
        b.min,
        b.max,
        b.step,
        animDir,
        animMode,
      );
      animDir = direction;
      onchangeparam(entry.vfIndex, entry.paramIndex, formatParamValue(next, b.step));
      scheduleNextTick();
    }, animDelayMs);
  }

  function togglePlay(key: string): void {
    if (playingKey === key) {
      stopAnim();
    } else {
      playingKey = key;
      animDir = 1;
      scheduleNextTick();
    }
  }

  onDestroy(stopAnim);
</script>

{#if entries.length > 0}
  <section class="card param-explorer" aria-label="Parameter Explorer">
    <div class="sub-header">
      <strong>Parameter Explorer</strong>
      <div class="anim-opts">
        <select aria-label="Animation mode" bind:value={animMode}>
          <option value="bounce">Bounce</option>
          <option value="wrap">Wrap</option>
        </select>
        <select aria-label="Animation speed" bind:value={animDelayMs}>
          <option value={100}>100ms</option>
          <option value={250}>250ms</option>
          <option value={500}>500ms</option>
        </select>
      </div>
    </div>

    {#each entries as entry (entry.key)}
      <div class="param-row">
        <div class="param-top">
          <span class="mono">
            <strong>{entry.label}</strong> = {formatParamValue(entry.value, getBounds(entry).step)}
          </span>
          <button
            type="button"
            class={{ small: true, primary: playingKey === entry.key }}
            aria-label={playingKey === entry.key ? `Pause ${entry.label}` : `Play ${entry.label}`}
            onclick={() => togglePlay(entry.key)}
          >
            {playingKey === entry.key ? 'Pause' : 'Play'}
          </button>
        </div>
        <input
          type="range"
          aria-label={`Slider for ${entry.label}`}
          min={getBounds(entry).min}
          max={getBounds(entry).max}
          step={getBounds(entry).step}
          value={entry.value}
          oninput={(e) => {
            const val = Number((e.currentTarget as HTMLInputElement).value);
            onchangeparam(entry.vfIndex, entry.paramIndex, formatParamValue(val, getBounds(entry).step));
          }}
        />
        <div class="bounds-row">
          <label>
            min
            <input
              type="number"
              step="any"
              value={getBounds(entry).min}
              onchange={(e) => setBound(entry, 'min', Number((e.currentTarget as HTMLInputElement).value))}
            />
          </label>
          <label>
            max
            <input
              type="number"
              step="any"
              value={getBounds(entry).max}
              onchange={(e) => setBound(entry, 'max', Number((e.currentTarget as HTMLInputElement).value))}
            />
          </label>
          <label>
            step
            <input
              type="number"
              min="0.000001"
              step="any"
              value={getBounds(entry).step}
              onchange={(e) => setBound(entry, 'step', Number((e.currentTarget as HTMLInputElement).value))}
            />
          </label>
        </div>
      </div>
    {/each}

    {#if onrefreshlcchange}
      <label class="checkbox">
        <input
          type="checkbox"
          checked={refreshLimitCycles}
          onchange={(e) => onrefreshlcchange?.((e.currentTarget as HTMLInputElement).checked)}
        />
        Re-search limit cycles on scrub
      </label>
    {/if}
  </section>
{/if}

<style>
  .param-explorer {
    gap: 0.5rem;
  }

  .anim-opts {
    display: flex;
    gap: 0.25rem;
  }

  .anim-opts select {
    inline-size: auto;
    padding: 0.1rem 0.3rem;
    font-size: 0.7rem;
  }

  .param-row {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding-block-start: 0.3rem;
    border-block-start: 1px solid var(--border);
  }

  .param-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.78rem;
  }

  .param-row input[type='range'] {
    inline-size: 100%;
    margin: 0;
  }

  .bounds-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.3rem;
  }

  .bounds-row label {
    font-size: 0.68rem;
    color: var(--muted);
  }

  .bounds-row input {
    padding: 0.15rem 0.25rem;
    font-size: 0.72rem;
  }
</style>
