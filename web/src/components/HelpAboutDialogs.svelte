<script lang="ts">
  import { BUILD_INFO, formatBuildTooltip } from '../lib/buildInfo';

  interface Props {
    wasmVersion: string;
    helpOpen: boolean;
    aboutOpen: boolean;
    onclosehelp: () => void;
    oncloseabout: () => void;
  }

  let { wasmVersion, helpOpen, aboutOpen, onclosehelp, oncloseabout }: Props = $props();

  const buildTooltip = formatBuildTooltip(BUILD_INFO);

  let helpDialogEl: HTMLDialogElement | undefined = $state();
  let aboutDialogEl: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!helpDialogEl) return;
    if (helpOpen && !helpDialogEl.open) helpDialogEl.showModal();
    if (!helpOpen && helpDialogEl.open) helpDialogEl.close();
  });

  $effect(() => {
    if (!aboutDialogEl) return;
    if (aboutOpen && !aboutDialogEl.open) aboutDialogEl.showModal();
    if (!aboutOpen && aboutDialogEl.open) aboutDialogEl.close();
  });

  function onBackdropClick(e: MouseEvent, el: HTMLDialogElement | undefined, close: () => void): void {
    if (e.target === el) close();
  }
</script>

<dialog
  bind:this={helpDialogEl}
  aria-labelledby="help-title"
  onclose={onclosehelp}
  onclick={(e) => onBackdropClick(e, helpDialogEl, onclosehelp)}
>
  <header class="dlg-head">
    <h2 id="help-title">P4 User Guide</h2>
    <button type="button" class="small" onclick={onclosehelp}>Close</button>
  </header>
  <div class="dlg-body">
    <section>
      <h3>1. Vector Field &amp; Piecewise Systems</h3>
      <p>
        Enter polynomial expressions for <code>dx/dt</code> and <code>dy/dt</code> in the
        <strong>Equations</strong> tab (operators <code>+ - * / ^</code>, functions
        <code>sqrt</code>, <code>exp</code>, constant <code>Pi</code>). Leave <code>GCF</code> as
        <code>0</code> to factor out <code>gcd(P, Q)</code> automatically. Use the
        <strong>Piecewise</strong> tab to define separating curves and region sign vectors.
      </p>
    </section>
    <section>
      <h3>2. Running a Study</h3>
      <p>
        Choose <strong>All</strong>, <strong>Finite only</strong>, <strong>Infinite only</strong>,
        or <strong>One point</strong> in the <strong>Study</strong> tab. Weights
        <code>(p, q) = (1, 1)</code> give the Poincaré sphere; other positive integers select
        Poincaré–Lyapunov compactification. Click <strong>Run Study</strong> (runs locally in a Web
        Worker; use <strong>Cancel</strong> to abort).
      </p>
    </section>
    <section>
      <h3>3. Interactive Plot Tools</h3>
      <ul>
        <li><strong>Orbits</strong>: click the canvas in Orbit (+/−/±) mode or enter <code>(x, y)</code> manually.</li>
        <li><strong>Separatrices</strong>: click <em>Plot All</em> or pick a singularity directly on the canvas.</li>
        <li><strong>Curves &amp; Isoclines</strong>: plot implicit curves <code>g(x,y) = 0</code> or isoclines <code>Q − k·P = 0</code> (blank slope = vertical nullcline <code>P = 0</code>).</li>
        <li><strong>Limit Cycles</strong>: pick two endpoints on the canvas defining a transverse section to search via Brent's method &amp; Floquet multipliers.</li>
        <li><strong>Zoom Views</strong>: click <em>+ Zoom View</em> for extra synchronized chart/plane viewports.</li>
      </ul>
    </section>
    <section>
      <h3>4. Import &amp; Export</h3>
      <p>
        Save/load P4 JSON projects or import legacy P4/P5 <code>.inp</code> files. Export vector
        <strong>SVG</strong> (with optional legend) or high-DPI <strong>PNG</strong> (1×/2×/3×).
        Legacy EPS, XFig, and JPEG exports were dropped in favor of SVG and PNG.
      </p>
    </section>
    <p class="note">Full guide: <code>docs/user-guide.md</code> in the repository.</p>
  </div>
</dialog>

<dialog
  bind:this={aboutDialogEl}
  aria-labelledby="about-title"
  onclose={oncloseabout}
  onclick={(e) => onBackdropClick(e, aboutDialogEl, oncloseabout)}
>
  <header class="dlg-head">
    <h2 id="about-title">About P4</h2>
    <button type="button" class="small" onclick={oncloseabout}>Close</button>
  </header>
  <div class="dlg-body">
    <p><strong>P4 — Polynomial Planar Phase Portraits</strong> <span class="mono" title={buildTooltip ?? undefined}>v{wasmVersion}</span></p>
    <p>
      Pure-Rust qualitative ODE engine compiled to WebAssembly, running locally inside a browser Web
      Worker with Svelte 5 and TypeScript. Zero Maple or Qt dependencies.
    </p>
    <p class="note">
      Authors: J.C. Artés, P. De Maesschalck, F. Dumortier, C. Herssens, J. Llibre, O. Saleta,
      J. Torregrosa (1996–2026). Licensed under <strong>LGPL-3.0-or-later</strong>.
    </p>
    <p class="note">
      Source: <a href="https://github.com/oscarsaleta/P4" target="_blank" rel="noreferrer">github.com/oscarsaleta/P4</a>
    </p>
  </div>
</dialog>

<style>
  .dlg-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    margin-block-end: 0.75rem;
    padding-block-end: 0.5rem;
    border-block-end: 1px solid var(--border);
  }

  .dlg-head h2 {
    margin: 0;
    font-size: 1.05rem;
  }

  .dlg-body {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
    font-size: 0.88rem;
  }

  .dlg-body h3 {
    margin: 0 0 0.25rem;
    font-size: 0.9rem;
  }

  .dlg-body p,
  .dlg-body ul {
    margin: 0;
  }

  .dlg-body ul {
    padding-inline-start: 1.2rem;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .note {
    font-size: 0.8rem;
    color: var(--muted);
  }
</style>
