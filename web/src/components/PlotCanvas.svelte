<script lang="ts">
  import ExpandIcon from './ExpandIcon.svelte';
  import {
    defaultCamera,
    findHoveredSingularity,
    renderScene,
    screenToWorld,
    viewToR2,
    type Camera,
    type SceneData,
  } from '../lib/renderer';

  interface Props {
    scene: SceneData;
    onclickpoint?: (pt: { u: number; v: number; r2: [number, number] | null }) => void;
    onhoversingularity?: (index: number | null) => void;
    cursorLabel?: string;
    height?: string;
    label?: string;
    expanded?: boolean;
    ontoggleexpand?: () => void;
  }

  let {
    scene,
    onclickpoint,
    onhoversingularity,
    cursorLabel = 'crosshair',
    height = '100%',
    label = 'Phase portrait canvas',
    expanded = false,
    ontoggleexpand,
  }: Props = $props();

  let lastHoveredSing: number | null = null;

  let containerEl: HTMLDivElement | undefined = $state();
  let canvasEl: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let heightPx = $state(0);
  let cam: Camera | null = $state.raw(null);
  let userMoved = false;
  let dragging = $state(false);
  let moved = $state(false);
  let lastPos = $state<[number, number]>([0, 0]);
  let hoverCoords = $state<[number, number] | null>(null);

  const viewKey = $derived(
    `${scene.view.kind}:${scene.view.projection}:${scene.view.x_min}:${scene.view.x_max}:${scene.view.y_min}:${scene.view.y_max}`,
  );
  let lastViewKey = '';

  $effect(() => {
    if (viewKey !== lastViewKey && width > 0 && heightPx > 0) {
      lastViewKey = viewKey;
      userMoved = false;
      cam = defaultCamera(width, heightPx, scene.view);
    }
  });

  $effect(() => {
    if (!containerEl) return;
    const ro = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (!rect || rect.width < 10 || rect.height < 10) return;
      width = Math.round(rect.width);
      heightPx = Math.round(rect.height);
      if (!cam || !userMoved) {
        lastViewKey = viewKey;
        cam = defaultCamera(width, heightPx, scene.view);
      }
    });
    ro.observe(containerEl);
    return () => ro.disconnect();
  });

  $effect(() => {
    if (!canvasEl || !cam || width <= 0 || heightPx <= 0) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 3);
    const targetW = Math.round(width * dpr);
    const targetH = Math.round(heightPx * dpr);
    if (canvasEl.width !== targetW || canvasEl.height !== targetH) {
      canvasEl.width = targetW;
      canvasEl.height = targetH;
    }
    const ctx = canvasEl.getContext('2d', { alpha: false });
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    renderScene(ctx, width, heightPx, cam, scene);
  });

  export function resetView(): void {
    userMoved = false;
    cam = defaultCamera(width, heightPx, scene.view);
  }

  export function getCanvas(): HTMLCanvasElement | undefined {
    return canvasEl;
  }

  export function getCamera(): Camera {
    return cam ?? defaultCamera(width, heightPx, scene.view);
  }

  export function getSize(): { width: number; height: number } {
    return { width, height: heightPx };
  }

  function onPointerDown(e: PointerEvent): void {
    if (e.button !== 0) return;
    dragging = true;
    moved = false;
    lastPos = [e.clientX, e.clientY];
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onPointerMove(e: PointerEvent): void {
    if (!canvasEl || !cam) return;
    const rect = canvasEl.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    hoverCoords = screenToWorld(px, py, width, heightPx, cam);

    if (onhoversingularity && !dragging) {
      const next = scene.study
        ? findHoveredSingularity(px, py, width, heightPx, cam, scene.study.singularities)
        : null;
      if (next !== lastHoveredSing) {
        lastHoveredSing = next;
        onhoversingularity(next);
      }
    }

    if (!dragging) return;
    const dx = e.clientX - lastPos[0];
    const dy = e.clientY - lastPos[1];
    if (Math.abs(dx) + Math.abs(dy) > 2) {
      moved = true;
      userMoved = true;
    }
    lastPos = [e.clientX, e.clientY];
    cam = {
      ...cam,
      cx: cam.cx - dx / cam.scale,
      cy: cam.cy + dy / cam.scale,
    };
  }

  function onPointerUp(e: PointerEvent): void {
    if (!dragging) return;
    dragging = false;
    if (!moved && canvasEl && cam && onclickpoint) {
      const rect = canvasEl.getBoundingClientRect();
      const [u, v] = screenToWorld(
        e.clientX - rect.left,
        e.clientY - rect.top,
        width,
        heightPx,
        cam,
      );
      onclickpoint({
        u,
        v,
        r2: viewToR2(u, v, scene.view, scene.study?.p ?? 1, scene.study?.q ?? 1),
      });
    }
  }

  function onPointerCancel(e: PointerEvent): void {
    dragging = false;
    moved = false;
    const el = e.currentTarget as HTMLElement;
    if (el.hasPointerCapture?.(e.pointerId)) {
      el.releasePointerCapture(e.pointerId);
    }
  }

  function onWheel(e: WheelEvent): void {
    e.preventDefault();
    if (!canvasEl || !cam) return;
    userMoved = true;
    const rect = canvasEl.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const before = screenToWorld(px, py, width, heightPx, cam);
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    const nextScale = Math.max(5, Math.min(1e6, cam.scale * factor));
    const afterX = before[0] - (px - width / 2) / nextScale;
    const afterY = before[1] + (py - heightPx / 2) / nextScale;
    cam = { cx: afterX, cy: afterY, scale: nextScale };
  }
</script>

<div class="plot-shell" bind:this={containerEl} style:block-size={height}>
  <canvas
    bind:this={canvasEl}
    aria-label={label}
    style:inline-size="{width}px"
    style:block-size="{heightPx}px"
    style:cursor={dragging ? 'grabbing' : cursorLabel}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerCancel}
    onpointerleave={() => {
      hoverCoords = null;
      if (onhoversingularity && lastHoveredSing !== null) {
        lastHoveredSing = null;
        onhoversingularity(null);
      }
    }}
    onwheel={onWheel}
  ></canvas>

  <div class="hud">
    {#if hoverCoords}
      <span class="mono coords">
        ({hoverCoords[0].toFixed(3)}, {hoverCoords[1].toFixed(3)})
      </span>
    {:else}
      <span></span>
    {/if}
    <div class="hud-actions">
      <button type="button" class="small" onclick={resetView} title="Reset zoom and pan">Reset view</button>
      {#if ontoggleexpand}
        <button
          type="button"
          class="small icon-btn"
          aria-pressed={expanded}
          aria-label={expanded ? 'Restore plot size' : 'Expand plot area'}
          title={expanded ? 'Restore plot size (Esc)' : 'Expand plot area'}
          onclick={() => ontoggleexpand?.()}
        >
          <ExpandIcon {expanded} />
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .plot-shell {
    position: relative;
    inline-size: 100%;
    min-block-size: 320px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  .hud {
    position: absolute;
    inset-block-end: 0.5rem;
    inset-inline: 0.6rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    pointer-events: none;
  }

  .hud > * {
    pointer-events: auto;
  }

  .hud-actions {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding-inline: 0.4rem;
  }

  .coords {
    font-size: 0.72rem;
    padding: 0.15rem 0.45rem;
    border-radius: 6px;
    background: color-mix(in srgb, var(--surface) 82%, transparent);
    border: 1px solid var(--border);
  }
</style>
