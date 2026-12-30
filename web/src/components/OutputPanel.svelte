<script lang="ts">
  import ExpandIcon from './ExpandIcon.svelte';
  import MathFormula from './MathFormula.svelte';
  import { exprToLatex, parseFormattedLogLines } from '../lib/mathLatex';
  import { hasSeparatrixBranchesKind } from '../lib/separatrixInspector';
  import { formatSectorTooltip, sectorBadgeCode } from '../lib/singularityDetails';
  import type { SaddleConnectionDto, StudyResult } from '../lib/types';

  interface Props {
    studyResult: StudyResult | null;
    connections: SaddleConnectionDto[];
    outputTab: 'singularities' | 'fin' | 'inf';
    expanded?: boolean;
    ontoggleexpand?: () => void;
    highlightedSingularityIndex?: number | null;
    selectedSingularityIndex?: number | null;
    onhoversingularity?: (index: number | null) => void;
    onselectsep?: (index: number) => void;
  }

  let {
    studyResult,
    connections,
    outputTab = $bindable(),
    expanded = false,
    ontoggleexpand,
    highlightedSingularityIndex = null,
    selectedSingularityIndex = null,
    onhoversingularity,
    onselectsep,
  }: Props = $props();

  let rawLogs = $state(false);
  let extendedLogs = $state(false);
  let expandedSingIndices = $state<number[]>([]);

  $effect(() => {
    void studyResult;
    expandedSingIndices = [];
  });

  function toggleSingExpanded(index: number): void {
    if (expandedSingIndices.includes(index)) {
      expandedSingIndices = expandedSingIndices.filter((i) => i !== index);
    } else {
      expandedSingIndices = [...expandedSingIndices, index];
    }
  }

  const activeFinLog = $derived(
    extendedLogs
      ? studyResult?.fin_log_extended || studyResult?.fin_log || ''
      : studyResult?.fin_log ?? '',
  );
  const activeInfLog = $derived(
    extendedLogs
      ? studyResult?.inf_log_extended || studyResult?.inf_log || ''
      : studyResult?.inf_log ?? '',
  );
  const finLogLines = $derived(parseFormattedLogLines(activeFinLog));
  const infLogLines = $derived(parseFormattedLogLines(activeInfLog));
</script>

<section class={{ 'output-panel': true, expanded }}>
  <div class="tabs" role="tablist" aria-label="Study output tabs">
    <button
      type="button"
      role="tab"
      aria-selected={outputTab === 'singularities'}
      class={{ active: outputTab === 'singularities' }}
      onclick={() => (outputTab = 'singularities')}
      ondblclick={() => ontoggleexpand?.()}
    >
      Singularities ({studyResult?.singularities.length ?? 0})
    </button>
    <button
      type="button"
      role="tab"
      aria-selected={outputTab === 'fin'}
      class={{ active: outputTab === 'fin' }}
      onclick={() => (outputTab = 'fin')}
      ondblclick={() => ontoggleexpand?.()}
    >Finite Log</button>
    <button
      type="button"
      role="tab"
      aria-selected={outputTab === 'inf'}
      class={{ active: outputTab === 'inf' }}
      onclick={() => (outputTab = 'inf')}
      ondblclick={() => ontoggleexpand?.()}
    >Infinite Log</button>
    <div class="tab-actions">
      {#if outputTab === 'fin' || outputTab === 'inf'}
        <div class="seg-toggle" role="group" aria-label="Log detail level">
          <button
            type="button"
            class={{ small: true, active: !extendedLogs }}
            aria-pressed={!extendedLogs}
            onclick={() => (extendedLogs = false)}
            title="Show compact singularity summaries"
          >Short</button>
          <button
            type="button"
            class={{ small: true, active: extendedLogs }}
            aria-pressed={extendedLogs}
            onclick={() => (extendedLogs = true)}
            title="Show extended eigenvalues, eigenvectors, normal forms, blow-ups, and sector diagrams"
          >Extended</button>
        </div>
        <button
          type="button"
          class="log-toggle small"
          onclick={() => (rawLogs = !rawLogs)}
          title="Toggle between KaTeX-formatted and raw plain-text logs"
        >
          {rawLogs ? 'Formatted' : 'Raw'}
        </button>
      {/if}
      {#if ontoggleexpand}
        <button
          type="button"
          class="small icon-btn expand-toggle"
          aria-pressed={expanded}
          aria-label={expanded ? 'Restore output panel size' : 'Expand output panel'}
          title={expanded
            ? 'Restore output panel size (double-click a tab or press Esc)'
            : 'Expand output panel (double-click a tab)'}
          onclick={() => ontoggleexpand?.()}
        >
          <ExpandIcon {expanded} />
        </button>
      {/if}
    </div>
  </div>

  {#if studyResult?.poincare_hopf || studyResult?.hamiltonian || studyResult?.bendixson_dulac || connections.length > 0}
    <div class="diag-strip" aria-label="Study diagnostics">
      {#if studyResult?.poincare_hopf}
        <span
          class={{
            'diag-badge': true,
            'diag-ok': studyResult.poincare_hopf.applicable && studyResult.poincare_hopf.valid,
            'diag-warn': studyResult.poincare_hopf.applicable && !studyResult.poincare_hopf.valid,
            'diag-na': !studyResult.poincare_hopf.applicable,
          }}
          title={studyResult.poincare_hopf.note}
        >
          {#if studyResult.poincare_hopf.applicable}
            {studyResult.poincare_hopf.valid ? '✓' : '⚠'} Poincaré–Hopf:
            <MathFormula
              latex={`\\sum \\mathrm{ind} = ${studyResult.poincare_hopf.sphere_sum}`}
            />
            (expected {studyResult.poincare_hopf.expected})
          {:else}
            Poincaré–Hopf: N/A — {studyResult.poincare_hopf.note.replace(
              /^Not applicable:\s*/i,
              '',
            )}
          {/if}
        </span>
      {/if}
      {#if studyResult?.hamiltonian}
        <span class="diag-badge diag-info" title="Exact Hamiltonian H(x, y) with ẋ = ∂H/∂y, ẏ = −∂H/∂x">
          <MathFormula latex={`H(x,y) = ${exprToLatex(studyResult.hamiltonian)}`} />
        </span>
      {/if}
      {#if studyResult?.bendixson_dulac}
        <span
          class={{
            'diag-badge': true,
            'diag-ok': studyResult.bendixson_dulac.no_limit_cycles,
            'diag-na': !studyResult.bendixson_dulac.no_limit_cycles,
          }}
          title={studyResult.bendixson_dulac.summary}
        >
          {#if studyResult.bendixson_dulac.no_limit_cycles}
            ✓ No limit cycles (
            <MathFormula
              latex={`\\operatorname{div} = ${exprToLatex(studyResult.bendixson_dulac.divergence_expr)}`}
            />
            )
          {:else}
            <MathFormula
              latex={`\\operatorname{div} = ${exprToLatex(studyResult.bendixson_dulac.divergence_expr)}`}
            />
          {/if}
        </span>
      {/if}
      {#each connections as conn}
        <span
          class="diag-badge diag-info mono"
          title="Candidate saddle connection (min distance {conn.min_distance.toFixed(4)}, tangent alignment {conn.alignment.toFixed(3)})"
        >
          {conn.kind === 'homoclinic'
            ? `Homoclinic #${conn.from_sing}`
            : `Heteroclinic #${conn.from_sing}→#${conn.to_sing}`}
        </span>
      {/each}
    </div>
  {/if}

  <div class="output-body">
    {#if outputTab === 'singularities'}
      {#if studyResult && studyResult.singularities.length > 0}
        <table>
          <thead>
            <tr><th>#</th><th>Chart</th><th>Coords</th><th>Type</th><th>Stability</th><th>Index</th><th>Sep.</th><th>Details</th></tr>
          </thead>
          <tbody>
            {#each studyResult.singularities as s}
              <tr
                class={{
                  highlighted:
                    highlightedSingularityIndex === s.index ||
                    selectedSingularityIndex === s.index,
                }}
                tabindex="0"
                onpointerenter={() => onhoversingularity?.(s.index)}
                onpointerleave={() => onhoversingularity?.(null)}
                onfocus={() => onhoversingularity?.(s.index)}
                onblur={() => onhoversingularity?.(null)}
              >
                <td>{s.index}</td>
                <td class="mono">{s.chart}</td>
                <td class="mono">({s.x0.toFixed(4)}, {s.y0.toFixed(4)})</td>
                <td>{s.kind.replace('_', ' ')}</td>
                <td>{s.stability ?? '—'}</td>
                <td class="mono">{s.poincare_index ?? '—'}</td>
                <td>
                  {#if onselectsep && hasSeparatrixBranchesKind(s.kind)}
                    <button
                      type="button"
                      class={{
                        small: true,
                        'sep-btn': true,
                        primary: selectedSingularityIndex === s.index,
                      }}
                      title="Inspect and integrate separatrices one by one"
                      onclick={(e) => {
                        e.stopPropagation();
                        onselectsep(s.index);
                      }}
                    >Sep.</button>
                  {:else}
                    —
                  {/if}
                </td>
                <td class="detail">
                  <div class="detail-line">
                    {#if s.extended_details}
                      <button
                        type="button"
                        class="detail-toggle"
                        aria-expanded={expandedSingIndices.includes(s.index)}
                        aria-label={expandedSingIndices.includes(s.index)
                          ? `Collapse extended details for singularity ${s.index}`
                          : `Expand extended details for singularity ${s.index}`}
                        title="Toggle extended singularity description"
                        onclick={(e) => {
                          e.stopPropagation();
                          toggleSingExpanded(s.index);
                        }}
                      >
                        {expandedSingIndices.includes(s.index) ? '▾' : '▸'}
                      </button>
                    {/if}
                    <span>{s.label}</span>
                  </div>
                  {#if s.sectors && s.sectors.length > 0}
                    <div class="sector-badges" title={formatSectorTooltip(s.sectors)}>
                      {#each s.sectors as sec}
                        <span class={`sector-pill sector-${sectorBadgeCode(sec)}`}>{sectorBadgeCode(sec)}</span>
                      {/each}
                    </div>
                  {/if}
                </td>
              </tr>
              {#if s.extended_details && expandedSingIndices.includes(s.index)}
                <tr class="detail-row">
                  <td colspan="8">
                    <pre class="sing-ext-details">{s.extended_details}</pre>
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="hint">No singularities reported yet. Click <strong>Run Study</strong>.</p>
      {/if}
    {:else if outputTab === 'fin'}
      {#if rawLogs || finLogLines.length === 0}
        <pre class="log">{activeFinLog || 'No finite study log.'}</pre>
      {:else}
        <div class="formatted-log">
          {#each finLogLines as line}
            {#if line.mono}
              <div class="log-line mono-diagram">{line.segments.map((seg) => (seg.kind === 'text' ? seg.value : seg.latex)).join('')}</div>
            {:else}
              <div class="log-line">
                {#each line.segments as seg}
                  {#if seg.kind === 'math'}
                    <MathFormula latex={seg.latex} />
                  {:else}
                    <span>{seg.value}</span>
                  {/if}
                {/each}
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    {:else if rawLogs || infLogLines.length === 0}
      <pre class="log">{activeInfLog || 'No infinite study log.'}</pre>
    {:else}
      <div class="formatted-log">
        {#each infLogLines as line}
          {#if line.mono}
            <div class="log-line mono-diagram">{line.segments.map((seg) => (seg.kind === 'text' ? seg.value : seg.latex)).join('')}</div>
          {:else}
            <div class="log-line">
              {#each line.segments as seg}
                {#if seg.kind === 'math'}
                  <MathFormula latex={seg.latex} />
                {:else}
                  <span>{seg.value}</span>
                {/if}
              {/each}
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .output-panel {
    display: flex;
    flex-direction: column;
    block-size: 210px;
    flex: 0 0 auto;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  .output-panel.expanded {
    block-size: auto;
    max-block-size: none;
    flex: 1 1 auto;
    min-block-size: 0;
  }

  .output-body {
    flex: 1;
    overflow: auto;
    padding: 0.45rem 0.65rem;
  }

  .diag-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    padding: 0.3rem 0.65rem;
    border-block-end: 1px solid var(--border);
    background: var(--surface-alt);
    font-size: 0.75rem;
  }

  .diag-badge {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    border: 1px solid var(--border);
    font-weight: 500;
  }

  .diag-ok {
    color: #15803d;
    border-color: color-mix(in srgb, #15803d 45%, transparent);
    background: color-mix(in srgb, #15803d 10%, transparent);
  }

  .diag-warn {
    color: #b45309;
    border-color: color-mix(in srgb, #b45309 45%, transparent);
    background: color-mix(in srgb, #b45309 10%, transparent);
  }

  .diag-na {
    color: var(--muted);
  }

  .diag-info {
    color: #6d28d9;
    border-color: color-mix(in srgb, #7c3aed 40%, transparent);
    background: color-mix(in srgb, #7c3aed 10%, transparent);
  }

  table {
    inline-size: 100%;
    border-collapse: collapse;
    font-size: 0.78rem;
  }

  th,
  td {
    text-align: start;
    padding: 0.25rem 0.45rem;
    border-block-end: 1px solid var(--border);
    vertical-align: top;
  }

  th {
    color: var(--muted);
    font-weight: 600;
  }

  .detail {
    max-inline-size: 32rem;
    color: var(--muted);
  }

  .detail-line {
    display: flex;
    align-items: flex-start;
    gap: 0.25rem;
  }

  .detail-toggle {
    flex: 0 0 auto;
    inline-size: 1.15rem;
    block-size: 1.15rem;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--surface-alt);
    color: var(--text);
    font-size: 0.7rem;
    line-height: 1;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .detail-toggle:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .sector-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem;
    margin-block-start: 0.2rem;
    margin-inline-start: 1.4rem;
  }

  .sector-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-inline-size: 1.15rem;
    padding: 0.02rem 0.28rem;
    border-radius: 999px;
    font-family: var(--mono);
    font-size: 0.65rem;
    font-weight: 700;
    border: 1px solid transparent;
  }

  .sector-H {
    color: #b45309;
    border-color: color-mix(in srgb, #d97706 45%, transparent);
    background: color-mix(in srgb, #f59e0b 14%, transparent);
  }

  .sector-E {
    color: #0369a1;
    border-color: color-mix(in srgb, #0284c7 45%, transparent);
    background: color-mix(in srgb, #0ea5e9 14%, transparent);
  }

  .sector-P {
    color: #15803d;
    border-color: color-mix(in srgb, #16a34a 45%, transparent);
    background: color-mix(in srgb, #22c55e 14%, transparent);
  }

  .detail-row td {
    padding: 0.35rem 0.6rem;
    background: var(--surface-alt);
  }

  .sing-ext-details {
    margin: 0;
    font-family: var(--mono);
    font-size: 0.72rem;
    line-height: 1.3;
    white-space: pre;
    overflow-x: auto;
    color: var(--text);
  }

  .seg-toggle {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }

  .seg-toggle button {
    border: 0;
    border-radius: 0;
    padding-inline: 0.45rem;
    background: var(--surface-alt);
    color: var(--muted);
  }

  .seg-toggle button + button {
    border-inline-start: 1px solid var(--border);
  }

  .seg-toggle button.active {
    background: var(--accent);
    color: #ffffff;
  }

  .mono-diagram {
    font-family: var(--mono);
    font-size: 0.74rem;
    line-height: 1.25;
    white-space: pre;
    overflow-x: auto;
  }

  .sep-btn {
    padding: 0.1rem 0.35rem;
    font-size: 0.72rem;
    white-space: nowrap;
  }

  tbody tr {
    transition: background-color 90ms ease;
  }

  tbody tr.highlighted,
  tbody tr:hover {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .log {
    margin: 0;
    font-size: 0.76rem;
    white-space: pre-wrap;
    color: var(--text);
  }

  .formatted-log {
    display: flex;
    flex-direction: column;
    gap: 0.14rem;
    font-size: 0.8rem;
    color: var(--text);
  }

  .log-line {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .tab-actions {
    margin-inline-start: auto;
    display: flex;
    gap: 0.3rem;
    align-items: center;
    margin-block-end: 0.2rem;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding-inline: 0.4rem;
  }
</style>
