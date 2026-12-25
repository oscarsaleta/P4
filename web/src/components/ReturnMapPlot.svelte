<script lang="ts">
  import type { LimitCycleSearchDto, ReturnMapSampleDto } from '../lib/types';

  interface Props {
    search: LimitCycleSearchDto;
  }

  let { search }: Props = $props();

  let showBackward = $state(true);
  let hoverIdx = $state<number | null>(null);

  const W = 240;
  const H = 108;
  const PAD_L = 32;
  const PAD_R = 8;
  const PAD_T = 8;
  const PAD_B = 18;
  const plotW = W - PAD_L - PAD_R;
  const plotH = H - PAD_T - PAD_B;

  const yRange = $derived.by(() => {
    const vals: number[] = [];
    for (const pt of search.forward_samples) {
      if (pt.displacement !== null && Number.isFinite(pt.displacement)) vals.push(pt.displacement);
    }
    if (showBackward) {
      for (const pt of search.backward_samples) {
        if (pt.displacement !== null && Number.isFinite(pt.displacement)) vals.push(pt.displacement);
      }
    }
    if (vals.length === 0) return { min: -0.5, max: 0.5 };
    const lo = Math.min(0, ...vals);
    const hi = Math.max(0, ...vals);
    const pad = Math.max(0.05, (hi - lo) * 0.12);
    return { min: lo - pad, max: hi + pad };
  });

  function sx(s: number): number {
    return PAD_L + Math.max(0, Math.min(1, s)) * plotW;
  }

  function sy(g: number): number {
    const span = Math.max(1e-9, yRange.max - yRange.min);
    return PAD_T + (1 - (g - yRange.min) / span) * plotH;
  }

  function buildPath(samples: ReturnMapSampleDto[]): string {
    const parts: string[] = [];
    let penDown = false;
    for (const pt of samples) {
      if (pt.displacement === null || !Number.isFinite(pt.displacement)) {
        penDown = false;
        continue;
      }
      parts.push(`${penDown ? 'L' : 'M'}${sx(pt.s).toFixed(1)},${sy(pt.displacement).toFixed(1)}`);
      penDown = true;
    }
    return parts.join(' ');
  }

  const fwdPath = $derived(buildPath(search.forward_samples));
  const bwdPath = $derived(showBackward ? buildPath(search.backward_samples) : '');
  const zeroY = $derived(sy(0));
  const hoveredFwd = $derived(
    hoverIdx !== null ? (search.forward_samples[hoverIdx] ?? null) : null,
  );
  const hoveredBwd = $derived(
    hoverIdx !== null ? (search.backward_samples[hoverIdx] ?? null) : null,
  );

  function onMove(e: PointerEvent): void {
    const rect = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width) * W;
    const s = Math.max(0, Math.min(1, (x - PAD_L) / plotW));
    const n = search.forward_samples.length;
    if (n === 0) {
      hoverIdx = null;
      return;
    }
    hoverIdx = Math.max(0, Math.min(n - 1, Math.round(s * (n - 1))));
  }
</script>

<div class="rmap">
  <div class="rmap-head">
    <span>Return map <em>g(s) = P(s) − s</em></span>
    <label class="rmap-toggle">
      <input type="checkbox" bind:checked={showBackward} />
      bwd
    </label>
  </div>

  <svg
    viewBox="0 0 {W} {H}"
    class="rmap-svg"
    role="img"
    aria-label="Poincaré return displacement g(s) = P(s) - s"
    onpointermove={onMove}
    onpointerleave={() => (hoverIdx = null)}
  >
    <rect x={PAD_L} y={PAD_T} width={plotW} height={plotH} class="rmap-bg" />
    <line x1={PAD_L} y1={zeroY} x2={W - PAD_R} y2={zeroY} class="rmap-zero" />

    {#if fwdPath}
      <path d={fwdPath} class="rmap-fwd" fill="none" />
    {/if}
    {#if bwdPath}
      <path d={bwdPath} class="rmap-bwd" fill="none" />
    {/if}

    {#each search.cycles as lc}
      <circle
        cx={sx(lc.section_param)}
        cy={zeroY}
        r="3.2"
        fill={lc.stability === 'unstable' ? '#b91c1c' : '#15803d'}
      />
    {/each}

    {#if hoveredFwd}
      <line x1={sx(hoveredFwd.s)} y1={PAD_T} x2={sx(hoveredFwd.s)} y2={H - PAD_B} class="rmap-cursor" />
    {/if}

    <text x={PAD_L - 3} y={PAD_T + 7} text-anchor="end" class="rmap-tick">{yRange.max.toFixed(2)}</text>
    <text x={PAD_L - 3} y={H - PAD_B} text-anchor="end" class="rmap-tick">{yRange.min.toFixed(2)}</text>
    <text x={PAD_L} y={H - 4} class="rmap-tick">0</text>
    <text x={W - PAD_R} y={H - 4} text-anchor="end" class="rmap-tick">1</text>
  </svg>

  <div class="rmap-caption mono">
    {#if hoveredFwd}
      s={hoveredFwd.s.toFixed(2)}
      {#if hoveredFwd.displacement !== null}
        g+={hoveredFwd.displacement.toFixed(3)}
        {#if hoveredFwd.period !== null}T={hoveredFwd.period.toFixed(2)}{/if}
      {:else if hoveredBwd && hoveredBwd.displacement !== null}
        g−={hoveredBwd.displacement.toFixed(3)}
        {#if hoveredBwd.period !== null}T={hoveredBwd.period.toFixed(2)}{/if}
      {:else}
        no return
      {/if}
    {:else if search.cycles.length > 0}
      Found {search.cycles.length} cycle(s) on [{search.section_space.toUpperCase()}]
    {:else}
      No sign change in g(s) = P(s) − s on section
    {/if}
  </div>
</div>

<style>
  .rmap {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding-block-start: 0.3rem;
    border-block-start: 1px solid var(--border);
  }

  .rmap-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.72rem;
    color: var(--muted);
  }

  .rmap-toggle {
    flex-direction: row;
    align-items: center;
    gap: 0.2rem;
    font-size: 0.7rem;
  }

  .rmap-svg {
    inline-size: 100%;
    block-size: auto;
    display: block;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    cursor: crosshair;
  }

  .rmap-bg {
    fill: var(--surface-alt);
    opacity: 0.45;
  }

  .rmap-zero {
    stroke: var(--muted);
    stroke-width: 0.9;
    stroke-dasharray: 3 2;
  }

  .rmap-fwd {
    stroke: #2563eb;
    stroke-width: 1.6;
  }

  .rmap-bwd {
    stroke: #d97706;
    stroke-width: 1.4;
    stroke-dasharray: 3 2;
  }

  .rmap-cursor {
    stroke: var(--text);
    stroke-opacity: 0.35;
    stroke-width: 0.8;
  }

  .rmap-tick {
    fill: var(--muted);
    font-size: 8px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .rmap-caption {
    font-size: 0.69rem;
    color: var(--muted);
  }
</style>
