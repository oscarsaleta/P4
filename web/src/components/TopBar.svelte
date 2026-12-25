<script lang="ts">
  import { BUILD_INFO, formatCommitTimestamp, hasBuildInfo } from '../lib/buildInfo';
  import { nextThemePreference, type ThemePreference } from '../lib/theme';
  import type { Project } from '../lib/types';
  import type { UpdateCheckResult } from '../lib/updater';

  interface Props {
    wasmVersion: string;
    projectName: string;
    examples: Project[];
    busy: boolean;
    themePref: ThemePreference;
    systemDark: boolean;
    availableUpdate?: UpdateCheckResult | null;
    onopenupdate?: () => void;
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
    availableUpdate = null,
    onopenupdate,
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
  const themeId = $props.id();
  const themeClipId = `theme-disc-clip-${themeId}`;
  const nextThemePref = $derived<ThemePreference>(nextThemePreference(themePref));
  const themeLabel = $derived(
    themePref === 'auto'
      ? `Color theme: Auto (currently ${systemDark ? 'dark' : 'light'})`
      : themePref === 'dark'
        ? 'Color theme: Dark'
        : 'Color theme: Light',
  );
  const themeTitle = $derived(
    themePref === 'auto'
      ? `Theme: Auto (currently ${systemDark ? 'dark' : 'light'}) — click for Dark`
      : themePref === 'dark'
        ? 'Theme: Dark — click for Light'
        : 'Theme: Light — click for Auto',
  );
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
    {#if availableUpdate && onopenupdate}
      <button
        type="button"
        class="update-badge mono"
        aria-label={`Update available: version ${availableUpdate.latestVersion}`}
        title={`P4 v${availableUpdate.latestVersion} is available — click for download options`}
        onclick={onopenupdate}
      >
        Update v{availableUpdate.latestVersion}
      </button>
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

    {#if busy}
      <button type="button" class="danger" onclick={oncancelstudy}>Cancel</button>
    {:else}
      <button type="button" class="primary" onclick={onrunstudy}>Run Study</button>
    {/if}

    <button
      type="button"
      class="theme-toggle"
      data-theme-pref={themePref}
      aria-label={themeLabel}
      title={themeTitle}
      onclick={() => onthemechange(nextThemePref)}
    >
      <svg class="theme-icon" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <defs>
          <clipPath id={themeClipId}>
            <circle cx="8" cy="8" r="5.6" />
          </clipPath>
        </defs>
        <g clip-path={`url(#${themeClipId})`}>
          <circle class="theme-disc-light" cx="8" cy="8" r="6" />
          <rect class="theme-disc-dark" x="1" y="1" width="14" height="14" />
        </g>
        <circle
          class="theme-disc-ring"
          cx="8"
          cy="8"
          r="6"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
      </svg>
    </button>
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

  .update-badge {
    font-size: 0.74rem;
    font-weight: 600;
    padding: 0.12rem 0.5rem;
    border-radius: 999px;
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-text);
    line-height: 1.4;
    white-space: nowrap;
  }

  .update-badge:hover:not(:disabled) {
    background: var(--accent);
    border-color: var(--accent);
    filter: brightness(1.06);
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

  .theme-toggle {
    --theme-icon-light: #ffffff;
    --theme-icon-dark: #0f172a;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    inline-size: calc(1.4em + 0.7rem + 2px);
    block-size: calc(1.4em + 0.7rem + 2px);
    min-inline-size: 2rem;
    min-block-size: 2rem;
    padding: 0;
    color: var(--text);
  }

  @media (forced-colors: active) {
    .theme-toggle {
      --theme-icon-light: Canvas;
      --theme-icon-dark: CanvasText;
    }
  }

  .theme-icon {
    display: block;
    transform: rotate(0deg);
  }

  .theme-disc-light {
    fill: var(--theme-icon-light);
  }

  .theme-disc-dark {
    fill: var(--theme-icon-dark);
    transform: translateX(7px);
  }

  .theme-toggle[data-theme-pref='dark'] .theme-icon {
    transform: rotate(-25deg);
  }

  .theme-toggle[data-theme-pref='dark'] .theme-disc-dark {
    transform: translateX(0px);
  }

  .theme-toggle[data-theme-pref='light'] .theme-icon {
    transform: rotate(25deg);
  }

  .theme-toggle[data-theme-pref='light'] .theme-disc-dark {
    transform: translateX(14px);
  }

  @media (prefers-reduced-motion: no-preference) {
    .theme-icon {
      transition:
        transform 280ms cubic-bezier(0.22, 1, 0.36, 1),
        scale 120ms ease;
    }

    .theme-disc-dark {
      transition: transform 280ms cubic-bezier(0.22, 1, 0.36, 1);
    }

    .theme-toggle:active:not(:disabled) .theme-icon {
      scale: 0.9;
    }
  }
</style>
