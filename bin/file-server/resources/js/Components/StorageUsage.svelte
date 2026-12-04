<script lang="ts">
  import { onMount } from 'svelte';

  type Usage = { usedBytes: number; fileCount: number; refreshAfterSeconds: number };
  let usage = $state<Usage | null>(null);
  let loading = $state(true);
  let error = $state(false);
  let controller: AbortController;
  let refreshTimer: number | undefined;

  onMount(() => {
    controller = new AbortController();
    void refresh();
    return () => {
      controller.abort();
      if (refreshTimer) window.clearTimeout(refreshTimer);
    };
  });

  async function refresh() {
    if (refreshTimer) window.clearTimeout(refreshTimer);
    loading = true;
    error = false;
    try {
      const response = await fetch('/storage/usage', {
        credentials: 'same-origin',
        headers: { Accept: 'application/json' },
        signal: controller.signal,
      });
      if (!response.ok) throw new Error('Usage request failed');
      usage = await response.json() as Usage;
    } catch {
      if (!controller.signal.aborted) error = true;
    } finally {
      if (!controller.signal.aborted) {
        loading = false;
        if (usage) {
          refreshTimer = window.setTimeout(
            () => void refresh(),
            Math.max(1, usage.refreshAfterSeconds) * 1000,
          );
        }
      }
    }
  }

  function formatBytes(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    const units = ['KB', 'MB', 'GB', 'TB', 'PB'];
    let value = bytes;
    let unit = -1;
    do { value /= 1024; unit += 1; } while (value >= 1024 && unit < units.length - 1);
    return `${value.toFixed(value >= 10 ? 0 : 1)} ${units[unit]}`;
  }
</script>

<div class="storage-usage" aria-label="Storage usage for files accessible to your account">
  <span class="storage-usage-label">Storage used</span>
  {#if loading}
    <span class="storage-usage-muted" role="status" aria-live="polite">Checking…</span>
  {:else if usage}
    <strong>{formatBytes(usage.usedBytes)}</strong>
    <span>{usage.fileCount.toLocaleString()} {usage.fileCount === 1 ? 'file' : 'files'}</span>
    <span class="storage-usage-muted" title={`Usage refreshes every ${usage.refreshAfterSeconds} seconds`}>Accessible mount</span>
    <button type="button" class="storage-refresh" onclick={refresh} disabled={loading} aria-label="Refresh storage usage" title="Refresh storage usage">↻</button>
  {:else if error}
    <span class="storage-usage-muted" role="status">Usage unavailable</span>
    <button type="button" class="storage-refresh" onclick={refresh} aria-label="Retry storage usage">Retry</button>
  {/if}
</div>
