<script lang="ts">
  import { onMount } from 'svelte';

  type Share = { id: number; path: string; expires_at_unix: number | null };
  let { onClose }: { onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  let shares = $state<Share[]>([]);
  let loading = $state(true);
  let workingId = $state<number | null>(null);
  let error = $state('');

  onMount(() => {
    dialogElement.showModal();
    void loadShares();
    return () => dialogElement.close();
  });

  function close() {
    dialogElement.close();
    onClose();
  }

  async function loadShares() {
    loading = true;
    error = '';
    try {
      const response = await fetch('/shares', { credentials: 'same-origin', headers: { Accept: 'application/json' } });
      if (!response.ok) throw new Error(`Could not load shared links (${response.status}).`);
      shares = await response.json() as Share[];
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not load shared links.';
    } finally {
      loading = false;
    }
  }

  async function revoke(share: Share) {
    if (!window.confirm(`Revoke the shared link for “${share.path}”?`)) return;
    workingId = share.id;
    error = '';
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    try {
      const response = await fetch(`/shares/${share.id}`, {
        method: 'DELETE',
        credentials: 'same-origin',
        headers: { Accept: 'application/json', 'X-CSRF-TOKEN': csrf },
      });
      if (!response.ok) throw new Error(`Could not revoke this link (${response.status}).`);
      shares = shares.filter((item) => item.id !== share.id);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not revoke this link.';
    } finally {
      workingId = null;
    }
  }

  function formatExpiry(timestamp: number | null) {
    return timestamp == null ? 'Never expires' : `Expires ${new Date(timestamp * 1000).toLocaleString()}`;
  }
</script>

<dialog class="action-dialog share-manager-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <div class="dialog-topline">
    <div class="dialog-symbol" aria-hidden="true">↗</div>
    <button type="button" class="icon-button dialog-close" aria-label="Close dialog" onclick={close}>×</button>
  </div>
  <h2>Shared links</h2>
  <p class="dialog-description">Review active links and revoke access when they’re no longer needed.</p>

  {#if error}<p class="share-error" role="alert">{error}</p>{/if}
  {#if loading}
    <p class="field-help" aria-live="polite">Loading shared links…</p>
  {:else if shares.length}
    <ul class="share-list">
      {#each shares as share (share.id)}
        <li class="share-list-item">
          <div class="share-list-copy"><strong>{share.path}</strong><span>{formatExpiry(share.expires_at_unix)}</span></div>
          <button type="button" class="button button-secondary revoke-button" onclick={() => revoke(share)} disabled={workingId === share.id}>{workingId === share.id ? 'Revoking…' : 'Revoke'}</button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="share-list-empty"><span aria-hidden="true">⌁</span><p>No shared links are active.</p></div>
  {/if}

  <div class="dialog-actions"><button type="button" class="button button-secondary" onclick={close}>Done</button></div>
</dialog>
