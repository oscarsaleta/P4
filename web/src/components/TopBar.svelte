<script lang="ts">
  import { BUILD_INFO, formatCommitTimestamp, hasBuildInfo } from '../lib/buildInfo';
  import type { ThemePreference } from '../lib/theme';
  import type { Project } from '../lib/types';

  interface Props {
    wasmVersion: string;
    projectName: string;
    examples: Project[];
    busy: boolean;
    themePref: ThemePreference;
    systemDark: boolean;
    onprojectnamechange: (name: string) => void;
    onloadexample: (idx: number) => void;
    onsavejson: () => void;
    onshare: () => void;
    onimportfile: (file: File) => void;
    onopenhelp: () => void;
    onopenabout: () => void;
    onthemechange: (pref: ThemePreference) => void;
    onrunstudy: () => void;
    oncancelstudy: () => void;
  }

  let {
    wasmVersion,
    projectName,
    examples,
    busy,
    themePref,
    systemDark,
    onprojectnamechange,
    onloadexample,
    onsavejson,
    onshare,
    onimportfile,
    onopenhelp,
    onopenabout,
    onthemechange,
    onrunstudy,
    oncancelstudy,
  }: Props = $props();

  const showBuildTooltip = hasBuildInfo(BUILD_INFO);
  const commitTimestampLabel = formatCommitTimestamp(BUILD_INFO.commitTimestamp);
  let versionTooltipDismissed = $state(false);
  let shareCopied = $state(false);
  let fileInputEl: HTMLInputElement | undefined = $state();

  function handleShareClick(): void {
    onshare();
    shareCopied = true;
    setTimeout(() => (shareCopied = false), 1800);
  }

  function handleFileChange(e: Event): void {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) {
      onimportfile(file);
    }
    input.value = '';
  }
</script>

<header class="topbar">
  <div class="brand">
    <strong>P4</strong>
    {#if showBuildTooltip}
      <span class={{ 'ver-wrap': true, dismissed: versionTooltipDismissed }}>
        <button
          type="button"
          class="ver mono has-tooltip"
          aria-describedby="version-build-tooltip"
          onpointerleave={() => (versionTooltipDismissed = false)}
          onkeydown={(e) => {
            if (e.key === 'Escape') {
              versionTooltipDismissed = true;
              (e.currentTarget as HTMLButtonElement).blur();
            }
          }}
          onblur={() => (versionTooltipDismissed = false)}
        >
          v{wasmVersion}
        </button>
        <span id="version-build-tooltip" class="ver-tooltip mono" role="tooltip">
          {#if BUILD_INFO.commitSha}
            <span class="ver-tooltip-row">
              <span class="ver-tooltip-label">Commit</span>
              <span>{BUILD_INFO.commitSha}</span>
            </span>
          {/if}
          {#if commitTimestampLabel}
            <span class="ver-tooltip-row">
              <span class="ver-tooltip-label">Date</span>
              <time datetime={BUILD_INFO.commitTimestamp}>{commitTimestampLabel}</time>
            </span>
          {/if}
        </span>
      </span>
    {:else}
      <span class="ver mono">v{wasmVersion}</span>
    {/if}
    <input
      type="text"
      class="proj-name"
      aria-label="Project name"
      value={projectName}
      oninput={(e) => onprojectnamechange((e.currentTarget as HTMLInputElement).value)}
    />
  </div>

  <div class="actions">
    {#if examples.length > 0}
      <select
        aria-label="Load example"
        class="example-select"
        disabled={busy}
        onchange={(e) => {
          const idx = Number((e.currentTarget as HTMLSelectElement).value);
          if (!Number.isNaN(idx) && idx >= 0) onloadexample(idx);
          (e.currentTarget as HTMLSelectElement).value = '';
        }}
      >
        <option value="">Examples…</option>
        {#each examples as ex, i}
          <option value={i}>{ex.name}</option>
        {/each}
      </select>
    {/if}

    <button type="button" onclick={handleShareClick} title="Encode current project into a shareable #p4= URL and copy link">
      {shareCopied ? 'Copied!' : 'Share'}
    </button>
    <button type="button" onclick={onsavejson}>Save JSON</button>
    <button type="button" disabled={busy} onclick={() => fileInputEl?.click()}>Import</button>
    <input bind:this={fileInputEl} type="file" accept=".json,.inp" hidden onchange={handleFileChange} />
    <button type="button" onclick={onopenhelp}>Help</button>
    <button type="button" onclick={onopenabout}>About</button>

    <div class="theme-switch" role="group" aria-label="Color theme">
      <button
        type="button"
        class={{ active: themePref === 'auto' }}
        aria-pressed={themePref === 'auto'}
        aria-label={`Auto (currently ${systemDark ? 'dark' : 'light'})`}
        title={`Auto (currently ${systemDark ? 'dark' : 'light'})`}
        onclick={() => onthemechange('auto')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5" />
          <path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor" />
        </svg>
        <span>Auto</span>
      </button>
      <button
        type="button"
        class={{ active: themePref === 'light' }}
        aria-pressed={themePref === 'light'}
        title="Light theme"
        onclick={() => onthemechange('light')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="8" r="3" fill="currentColor" />
          <path
            d="M8 1.25v1.5M8 13.25v1.5M1.25 8h1.5M13.25 8h1.5M3.22 3.22l1.06 1.06M11.72 11.72l1.06 1.06M12.78 3.22l-1.06 1.06M4.28 11.72l-1.06 1.06"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
          />
        </svg>
        <span>Light</span>
      </button>
      <button
        type="button"
        class={{ active: themePref === 'dark' }}
        aria-pressed={themePref === 'dark'}
        title="Dark theme"
        onclick={() => onthemechange('dark')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="M13.2 10.1A5.5 5.5 0 0 1 5.9 2.8a5.75 5.75 0 1 0 7.3 7.3z"
            fill="currentColor"
          />
        </svg>
        <span>Dark</span>
      </button>
    </div>

    {#if busy}
      <button type="button" class="danger" onclick={oncancelstudy}>Cancel</button>
    {:else}
      <button type="button" class="primary" onclick={onrunstudy}>Run Study</button>
    {/if}
  </div>
</header>

<style>
  .topbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    padding: 0.55rem 0.9rem;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .topbar > * {
    min-inline-size: 0;
  }

  .brand,
  .actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .ver-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
  }

  .ver {
    font-size: 0.78rem;
    padding: 0.1rem 0.4rem;
    border-radius: 999px;
    background: var(--surface-alt);
    color: var(--muted);
  }

  .ver.has-tooltip {
    border: 1px solid transparent;
    line-height: 1.4;
    cursor: default;
  }

  .ver.has-tooltip:hover,
  .ver.has-tooltip:focus-visible {
    background: var(--surface-alt);
    border-color: var(--border);
    color: var(--text);
  }

  .ver-tooltip {
    position: absolute;
    inset-block-start: calc(100% + 0.45rem);
    inset-inline-start: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.45rem 0.65rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.16);
    font-size: 0.74rem;
    line-height: 1.35;
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transform: translateY(-2px);
    transition: opacity 120ms ease, transform 120ms ease, visibility 120ms ease;
  }

  .ver-tooltip::before {
    content: '';
    position: absolute;
    inset-inline: 0;
    inset-block-end: 100%;
    block-size: 0.45rem;
  }

  .ver-wrap:not(.dismissed):hover .ver-tooltip,
  .ver-wrap:not(.dismissed):focus-within .ver-tooltip {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
    transform: translateY(0);
  }

  .ver-tooltip-row {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
  }

  .ver-tooltip-label {
    color: var(--muted);
    min-inline-size: 3.4rem;
  }

  @media (prefers-reduced-motion: reduce) {
    .ver-tooltip {
      transition: none;
      transform: none;
    }
  }

  .proj-name {
    inline-size: min(13rem, 100%);
  }

  .example-select {
    inline-size: min(11.5rem, 100%);
  }

  .theme-switch {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--surface-alt);
  }

  .theme-switch button {
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    padding: 0.2rem 0.48rem;
    border: 1px solid transparent;
    border-radius: 5px;
    background: transparent;
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.2;
  }

  .theme-switch button:hover:not(:disabled) {
    color: var(--text);
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    border-color: transparent;
  }

  .theme-switch button.active {
    background: var(--surface);
    color: var(--accent);
    border-color: var(--border);
    font-weight: 600;
  }
</style>
