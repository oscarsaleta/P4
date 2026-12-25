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

  const pngScales: { value: number; label: string }[] = [
    { value: 1, label: '1× Standard' },
    { value: 2, label: '2× Retina' },
    { value: 3, label: '3× Print' },
  ];

  const uid = $props.id();
  const exportTriggerId = `export-trigger-${uid}`;
  const exportMenuId = `export-menu-${uid}`;

  let exportTriggerEl: HTMLButtonElement | undefined = $state();
  let exportPopoverEl: HTMLDivElement | undefined = $state();
  let exportMenuEl: HTMLDivElement | undefined = $state();
  let exportMenuOpen = $state(false);
  let enterMenuOnOpen: 'first' | 'last' | null = null;

  function getMenuItems(): HTMLButtonElement[] {
    return [...(exportMenuEl?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
  }

  function focusMenuItem(which: 'first' | 'last'): void {
    const items = getMenuItems();
    if (items.length === 0) return;
    const target = which === 'first' ? items[0] : items[items.length - 1];
    target.focus({ preventScroll: true });
  }

  function positionPopoverFallback(): void {
    if (!exportTriggerEl || !exportPopoverEl) return;
    if (typeof CSS !== 'undefined' && CSS.supports('position-area', 'block-end')) return;
    const t = exportTriggerEl.getBoundingClientRect();
    const m = exportPopoverEl.getBoundingClientRect();
    const below = t.bottom + 4 + m.height <= window.innerHeight - 8 || t.top - 4 - m.height < 8;
    const top = below ? t.bottom + 4 : Math.max(8, t.top - 4 - m.height);
    const left = Math.max(8, Math.min(t.right - m.width, window.innerWidth - m.width - 8));
    exportPopoverEl.style.top = `${top}px`;
    exportPopoverEl.style.left = `${left}px`;
  }

  function handlePopoverToggle(e: ToggleEvent): void {
    const open = e.newState === 'open';
    exportMenuOpen = open;
    if (open) {
      positionPopoverFallback();
      if (enterMenuOnOpen) {
        const which = enterMenuOnOpen;
        enterMenuOnOpen = null;
        focusMenuItem(which);
      }
    } else {
      enterMenuOnOpen = null;
    }
  }

  function handleTriggerKeyDown(e: KeyboardEvent): void {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      e.stopPropagation();
      if (exportMenuOpen) {
        focusMenuItem('first');
      } else {
        enterMenuOnOpen = 'first';
        exportPopoverEl?.showPopover?.();
      }
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      if (exportMenuOpen) {
        focusMenuItem('last');
      } else {
        enterMenuOnOpen = 'last';
        exportPopoverEl?.showPopover?.();
      }
    } else if (e.key === 'Enter' || e.key === ' ') {
      if (!exportMenuOpen) {
        enterMenuOnOpen = 'first';
      }
    } else if (e.key === 'Escape' && exportMenuOpen) {
      e.preventDefault();
      e.stopPropagation();
      exportPopoverEl?.hidePopover?.();
    }
  }

  function handleMenuKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      exportPopoverEl?.hidePopover?.();
      exportTriggerEl?.focus();
      return;
    }
    if (e.key === 'Tab') {
      exportPopoverEl?.hidePopover?.();
      return;
    }
    if (
      e.key === 'Home' ||
      e.key === 'End' ||
      e.key === 'ArrowDown' ||
      e.key === 'ArrowUp'
    ) {
      const items = getMenuItems();
      if (items.length === 0) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Home') {
        items[0].focus({ preventScroll: true });
      } else if (e.key === 'End') {
        items[items.length - 1].focus({ preventScroll: true });
      } else {
        const current = items.indexOf(document.activeElement as HTMLButtonElement);
        const delta = e.key === 'ArrowUp' ? -1 : 1;
        const next = current < 0 ? 0 : (current + delta + items.length) % items.length;
        items[next].focus({ preventScroll: true });
      }
    }
  }

  function runExport(fn: () => void): void {
    exportPopoverEl?.hidePopover?.();
    fn();
  }

  $effect(() => {
    if (!exportMenuOpen) return;
    const onFocusIn = (e: FocusEvent) => {
      const target = e.target as Node | null;
      if (!target) return;
      if (exportPopoverEl?.contains(target) || exportTriggerEl?.contains(target)) return;
      exportPopoverEl?.hidePopover?.();
    };
    const onResize = () => positionPopoverFallback();
    document.addEventListener('focusin', onFocusIn);
    window.addEventListener('resize', onResize);
    return () => {
      document.removeEventListener('focusin', onFocusIn);
      window.removeEventListener('resize', onResize);
    };
  });
</script>

<div class="toolbar" role="toolbar" aria-label="Plot controls">
  <div class="btn-row mode-group" role="group" aria-label="Canvas click mode">
    {#each toolButtons as tb}
      <button
        type="button"
        class={{ small: true, primary: toolMode === tb.mode }}
        aria-pressed={toolMode === tb.mode}
        title={`${tb.label} (${tb.hotkey})`}
        onclick={() => onselecttool(tb.mode)}
      >
        {tb.label}
      </button>
    {/each}
  </div>

  <div class="btn-row action-group" role="group" aria-label="Plot overlays and export">
    <label class="inline-check" title="Toggle normalized direction field arrows (F)">
      <input type="checkbox" bind:checked={showDirectionField} onchange={ontogglefield} />
      Field
    </label>
    <label class="inline-check" title="Toggle directional arrowheads on orbits, separatrices, and limit cycles">
      <input type="checkbox" bind:checked={showFlowArrows} />
      Arrows
    </label>
    <button
      type="button"
      class="small primary"
      title="Generate Auto Portrait (A)"
      disabled={!hasStudy || busy || !!integrationError}
      onclick={onautoportrait}
    >
      Auto Portrait
    </button>
    <button type="button" class="small" onclick={onaddzoom}>+ Zoom View</button>

    <button
      bind:this={exportTriggerEl}
      id={exportTriggerId}
      type="button"
      class="small export-trigger"
      title="Export plot (SVG, PDF, TikZ, PNG)"
      aria-haspopup="menu"
      aria-expanded={exportMenuOpen}
      popovertarget={exportMenuId}
      onpointerdown={() => (enterMenuOnOpen = null)}
      onkeydown={handleTriggerKeyDown}
    >
      <span>Export</span>
      <svg class="chevron" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        <path
          d="M2.5 4.25 6 7.75l3.5-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
    <div
      bind:this={exportPopoverEl}
      id={exportMenuId}
      class="export-popover p4-popover-menu"
      popover="auto"
      ontoggle={handlePopoverToggle}
    >
      <div
        bind:this={exportMenuEl}
        class="export-menu"
        role="menu"
        tabindex="-1"
        aria-labelledby={exportTriggerId}
        onkeydown={handleMenuKeyDown}
      >
        <button type="button" role="menuitem" onclick={() => runExport(onexportsvg)}>
          <span>Export SVG</span>
          <span class="menu-hint" aria-hidden="true">.svg</span>
        </button>
        <button type="button" role="menuitem" onclick={() => runExport(onexportpdf)}>
          <span>Export PDF</span>
          <span class="menu-hint" aria-hidden="true">.pdf</span>
        </button>
        <button type="button" role="menuitem" onclick={() => runExport(onexporttikz)}>
          <span>Export TikZ</span>
          <span class="menu-hint" aria-hidden="true">.tex</span>
        </button>
        <button type="button" role="menuitem" onclick={() => runExport(onexportpng)}>
          <span>Export PNG</span>
          <span class="menu-hint" aria-hidden="true">{pngScale}×</span>
        </button>

        <hr aria-hidden="true" />

        <button
          type="button"
          role="menuitemcheckbox"
          aria-checked={svgLegend}
          onclick={() => (svgLegend = !svgLegend)}
        >
          <span>Include legend</span>
        </button>

        <hr aria-hidden="true" />

        <div class="menu-label" aria-hidden="true">PNG resolution</div>
        <div role="group" aria-label="PNG scale">
          {#each pngScales as opt}
            <button
              type="button"
              role="menuitemradio"
              aria-checked={pngScale === opt.value}
              onclick={() => (pngScale = opt.value)}
            >
              <span>{opt.label}</span>
            </button>
          {/each}
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.35rem 0.5rem;
  }

  .btn-row {
    gap: 0.28rem;
  }

  .toolbar button.small {
    white-space: nowrap;
    min-inline-size: 24px;
    min-block-size: 24px;
  }

  .inline-check {
    white-space: nowrap;
    cursor: pointer;
  }

  .export-trigger {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }

  .export-trigger[aria-expanded='true'] {
    background: var(--surface-alt);
    border-color: var(--accent);
  }

  .chevron {
    flex: none;
  }

  @media (prefers-reduced-motion: no-preference) {
    .chevron {
      transition: transform 140ms ease;
    }

    .export-trigger[aria-expanded='true'] .chevron {
      transform: rotate(180deg);
    }
  }

  .export-popover {
    padding: 0.3rem;
    min-inline-size: 12.5rem;
    max-inline-size: calc(100vw - 1rem);
    max-block-size: calc(100dvb - 1rem);
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.18);
  }

  @supports (position-area: block-end) {
    .export-popover {
      position: fixed;
      inset: auto;
      margin: 0;
      margin-block-start: 0.3rem;
      position-area: block-end span-inline-start;
      position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
    }
  }

  @supports not (position-area: block-end) {
    .export-popover {
      position: fixed;
      inset: auto;
      margin: 0;
    }
  }

  .export-menu {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    --menu-icon-size: 1rem;
  }

  .export-menu > button,
  .export-menu > [role='group'] > button {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    inline-size: 100%;
    padding: 0.35rem 0.55rem;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    font-size: 0.8rem;
    text-align: start;
    white-space: nowrap;
  }

  .export-menu > button::before,
  .export-menu > [role='group'] > button::before {
    content: '';
    flex: none;
    inline-size: var(--menu-icon-size);
    text-align: center;
    font-weight: 700;
    color: var(--accent);
  }

  .export-menu > button[aria-checked='true']::before,
  .export-menu > [role='group'] > button[aria-checked='true']::before {
    content: '✓';
    content: '✓' / '';
  }

  @media (hover: hover) {
    .export-menu > button:hover:not(:disabled),
    .export-menu > [role='group'] > button:hover:not(:disabled) {
      background: var(--surface-alt);
      border-color: transparent;
    }
  }

  .export-menu > button:focus-visible,
  .export-menu > [role='group'] > button:focus-visible {
    background: var(--surface-alt);
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .export-menu hr {
    border: 0;
    border-block-start: 1px solid var(--border);
    margin: 0.25rem 0;
  }

  .menu-label {
    padding: 0.15rem 0.55rem 0.1rem calc(0.55rem + var(--menu-icon-size) + 0.45rem);
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .menu-hint {
    margin-inline-start: auto;
    padding-inline-start: 0.75rem;
    font-size: 0.72rem;
    color: var(--muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }

  @media (max-width: 600px) {
    .toolbar {
      justify-content: flex-start;
    }
  }

  @media (pointer: coarse) {
    .export-menu > button,
    .export-menu > [role='group'] > button {
      min-block-size: 2.25rem;
    }
  }

  @media (forced-colors: active) {
    .export-popover {
      border-color: CanvasText;
    }

    .export-menu > button:focus-visible,
    .export-menu > [role='group'] > button:focus-visible {
      outline-color: Highlight;
    }
  }
</style>
