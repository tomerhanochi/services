<script lang="ts">
  import { onMount } from 'svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  type Entry = { name: string; path: string };
  type Checksum = { path: string; sha256: string; bytes: number };
  let { mount, entry, onClose }: { mount: string; entry: Entry; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  let result = $state<Checksum | null>(null);
  let error = $state('');
  let loading = $state(true);
  let copied = $state(false);
  let controller: AbortController;

  onMount(() => {
    dialogElement.showModal();
    controller = new AbortController();
    void loadChecksum(controller.signal);
    return () => {
      controller.abort();
      dialogElement.close();
    };
  });

  async function loadChecksum(signal: AbortSignal) {
    const urlPath = entry.path.split('/').map(encodeURIComponent).join('/');
    try {
      const response = await fetch(`/checksum/${encodeURIComponent(mount)}/${urlPath}`, {
        credentials: 'same-origin',
        headers: { Accept: 'application/json' },
        signal,
      });
      if (!response.ok) throw new Error(text['dialog.checksumStatusFailed'].replace('{status}', String(response.status)));
      result = await response.json() as Checksum;
    } catch (cause) {
      if (signal.aborted) return;
      error = cause instanceof Error ? cause.message : text['dialog.checksumFailed'];
    } finally {
      if (!signal.aborted) loading = false;
    }
  }

  function close() {
    controller?.abort();
    dialogElement.close();
    onClose();
  }

  async function copyChecksum() {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.sha256);
      copied = true;
      window.setTimeout(() => copied = false, 1800);
    } catch {
      error = text['dialog.copyFailed'];
    }
  }

  function formatBytes(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    const units = ['KB', 'MB', 'GB', 'TB'];
    let size = bytes;
    let unit = -1;
    do { size /= 1024; unit += 1; } while (size >= 1024 && unit < units.length - 1);
    return `${size.toFixed(size >= 10 ? 0 : 1)} ${units[unit]}`;
  }
</script>

<dialog class="action-dialog checksum-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <div class="dialog-topline">
    <div class="dialog-symbol" aria-hidden="true">#</div>
    <button type="button" class="icon-button dialog-close" aria-label={text['dialog.closeChecksum']} onclick={close}>×</button>
  </div>
  <h2>{text['checksum.title']}</h2>
  <p class="dialog-description">{entry.name}</p>
  {#if loading}
    <p class="field-help" role="status" aria-live="polite">{text['checksum.calculating']}</p>
  {:else if result}
    <label class="field-label" for="sha256-value">{text['dialog.sha256']}</label>
    <textarea id="sha256-value" class="text-field checksum-value" readonly rows="3" value={result.sha256} aria-label={`${text['checksum.title']} · ${entry.name}`}></textarea>
    <p class="field-help">{formatBytes(result.bytes)}</p>
    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close}>{text['common.close']}</button>
      <button type="button" class="button button-primary" onclick={copyChecksum}>{copied ? text['common.copied'] : text['dialog.copyChecksum']}</button>
    </div>
  {/if}
  {#if error}<p class="form-errors" role="alert">{error}</p>{/if}
</dialog>
