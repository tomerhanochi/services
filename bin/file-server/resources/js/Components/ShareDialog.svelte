<script lang="ts">
  import { onMount } from 'svelte';

  let { entry, onClose }: { entry: { name: string; path: string }; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  let expiresIn = $state('86400');
  let working = $state(false);
  let url = $state('');
  let error = $state('');
  let copied = $state(false);

  onMount(() => {
    dialogElement.showModal();
    return () => dialogElement.close();
  });

  function close() {
    dialogElement.close();
    onClose();
  }

  async function createLink(event: SubmitEvent) {
    event.preventDefault();
    working = true;
    error = '';
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    try {
      const response = await fetch('/shares', {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-CSRF-TOKEN': csrf },
        body: JSON.stringify({ path: entry.path, expires_in_seconds: Number(expiresIn) }),
      });
      const body = await response.json().catch(() => ({}));
      if (!response.ok) throw new Error(body.message ?? `Could not create a share link (${response.status}).`);
      url = new URL(body.url, window.location.origin).toString();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not create a share link.';
    } finally {
      working = false;
    }
  }

  async function copyLink() {
    try {
      await navigator.clipboard.writeText(url);
      copied = true;
      window.setTimeout(() => copied = false, 1800);
    } catch {
      error = 'Clipboard access is unavailable. Select and copy the link instead.';
    }
  }
</script>

<dialog class="action-dialog share-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <div class="dialog-topline">
    <div class="dialog-symbol" aria-hidden="true">↗</div>
    <button type="button" class="icon-button dialog-close" aria-label="Close dialog" onclick={close}>×</button>
  </div>
  <h2>Share “{entry.name}”</h2>
  <p class="dialog-description">Create a time-limited link that lets someone download this file.</p>

  {#if url}
    <label class="field-label" for="share-url">Share link</label>
    <div class="share-link-row"><input id="share-url" class="text-field" value={url} readonly /><button type="button" class="button button-primary" onclick={copyLink}>{copied ? 'Copied' : 'Copy'}</button></div>
    <p class="field-help">Anyone with the link can access this file until it expires.</p>
  {:else}
    <form onsubmit={createLink}>
      <label class="field-label" for="share-expiry">Link expires after</label>
      <select id="share-expiry" class="text-field" bind:value={expiresIn}>
        <option value="3600">1 hour</option>
        <option value="86400">24 hours</option>
        <option value="604800">7 days</option>
      </select>
      {#if error}<p class="share-error" role="alert">{error}</p>{/if}
      <div class="dialog-actions">
        <button type="button" class="button button-secondary" onclick={close}>Cancel</button>
        <button type="submit" class="button button-primary" disabled={working}>{working ? 'Creating…' : 'Create link'}</button>
      </div>
    </form>
  {/if}

  {#if url}<div class="dialog-actions"><button type="button" class="button button-secondary" onclick={close}>Done</button></div>{/if}
</dialog>
