<script lang="ts">
  import {
    formatBytes,
    installHintForPlatform,
    type DesktopInfo,
    type UpdateCheckResult,
  } from '../lib/updater';

  interface Props {
    open: boolean;
    update: UpdateCheckResult | null;
    desktopInfo: DesktopInfo | null;
    downloadError: string | null;
    ondownload: (url: string) => void;
    onskipversion: (version: string) => void;
    onclose: () => void;
  }

  let {
    open,
    update,
    desktopInfo,
    downloadError,
    ondownload,
    onskipversion,
    onclose,
  }: Props = $props();

  let dialogEl: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!dialogEl) return;
    if (open && update && !dialogEl.open) dialogEl.showModal();
    if ((!open || !update) && dialogEl.open) dialogEl.close();
  });

  function formatPublishedDate(iso: string | null): string {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return new Intl.DateTimeFormat(undefined, {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    }).format(d);
  }

  function formatDownloadLabel(label: string, sizeBytes: number): string {
    const size = formatBytes(sizeBytes);
    return size ? `${label} (${size})` : label;
  }

  function onBackdropClick(e: MouseEvent): void {
    if (e.target === dialogEl) onclose();
  }

  const publishedLabel = $derived(update ? formatPublishedDate(update.publishedAt) : '');
  const installHint = $derived(
    desktopInfo && update ? installHintForPlatform(desktopInfo, update.primaryDownload) : '',
  );
</script>

<dialog
  bind:this={dialogEl}
  aria-labelledby="update-dialog-title"
  onclose={onclose}
  onclick={onBackdropClick}
>
  <header class="dlg-head">
    <h2 id="update-dialog-title">P4 Update Available</h2>
    <button type="button" class="small" onclick={onclose}>Close</button>
  </header>

  {#if update}
    <div class="dlg-body">
      <div class="version-summary">
        <span class="mono">v{update.currentVersion}</span>
        <span aria-hidden="true">→</span>
        <strong class="mono latest-ver">v{update.latestVersion}</strong>
        {#if publishedLabel}
          <span class="note">Released {publishedLabel}</span>
        {/if}
      </div>

      <div class="download-actions">
        {#if update.primaryDownload}
          <button
            type="button"
            class="primary"
            onclick={() => ondownload(update.primaryDownload!.url)}
          >
            {formatDownloadLabel(update.primaryDownload.label, update.primaryDownload.sizeBytes)}
          </button>
        {:else}
          <button type="button" class="primary" onclick={() => ondownload(update.releaseUrl)}>
            Open Release Page
          </button>
        {/if}

        {#each update.alternateDownloads as alt (alt.url)}
          <button type="button" onclick={() => ondownload(alt.url)}>
            {formatDownloadLabel(alt.label, alt.sizeBytes)}
          </button>
        {/each}

        {#if update.primaryDownload}
          <button type="button" onclick={() => ondownload(update.releaseUrl)}>
            View Release Page
          </button>
        {/if}
      </div>

      {#if installHint}
        <p class="note">{installHint}</p>
      {/if}

      {#if update.releaseNotes}
        <details class="card">
          <summary>Release notes</summary>
          <pre class="release-notes">{update.releaseNotes}</pre>
        </details>
      {/if}

      {#if downloadError}
        <div class="error-box" role="alert">{downloadError}</div>
      {/if}

      <footer class="dlg-foot">
        <button type="button" onclick={onclose}>Remind me later</button>
        <button type="button" onclick={() => onskipversion(update.latestVersion)}>
          Skip v{update.latestVersion}
        </button>
      </footer>
    </div>
  {/if}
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
    gap: 0.75rem;
    font-size: 0.88rem;
  }

  .dlg-body p {
    margin: 0;
  }

  .version-summary {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.5rem;
  }

  .latest-ver {
    color: var(--accent);
  }

  .download-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .release-notes {
    margin: 0.25rem 0 0;
    max-block-size: 12rem;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font-size: 0.78rem;
    line-height: 1.45;
  }

  .note {
    font-size: 0.8rem;
    color: var(--muted);
  }

  .dlg-foot {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 0.45rem;
    padding-block-start: 0.5rem;
    border-block-start: 1px solid var(--border);
  }
</style>
