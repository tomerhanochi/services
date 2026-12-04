<script lang="ts">
  import { onMount } from 'svelte';

  let { mode, paths, onClose, onSuccess, onPartial }: {
    mode: 'move' | 'copy';
    paths: string[];
    onClose: () => void;
    onSuccess: (destination: string) => void;
    onPartial: () => void;
  } = $props();
  let dialogElement: HTMLDialogElement;
  let destination = $state('');
  let working = $state(false);
  let progress = $state(0);
  let error = $state('');

  onMount(() => {
    dialogElement.showModal();
    return () => dialogElement.close();
  });

  function close() {
    dialogElement.close();
    onClose();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    working = true;
    progress = 0;
    error = '';
    let overwriteConflicts = false;
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    try {
      for (const path of paths) {
        const send = (overwrite: boolean) => fetch(`/files/${mode}`, {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-CSRF-TOKEN': csrf },
          body: JSON.stringify({ path, destination: destination.trim(), overwrite }),
        });
        let response = await send(overwriteConflicts);
        if (response.status === 409 && !overwriteConflicts) {
          const replace = window.confirm('One or more destination names already exist. Replace conflicting items? This cannot be undone.');
          if (!replace) throw new Error('The operation stopped because a destination already exists. Earlier items may already have been transferred.');
          overwriteConflicts = true;
          response = await send(true);
        }
        if (!response.ok) throw new Error(`Could not ${mode} “${path}” (${response.status}). Earlier items may already have been transferred.`);
        progress += 1;
      }
      onSuccess(destination.trim());
      close();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'The selected items could not be transferred.';
      if (progress) onPartial();
    } finally {
      working = false;
    }
  }
</script>

<dialog class="action-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); if (!working) close(); }}>
  <form onsubmit={submit}>
    <div class="dialog-topline">
      <div class="dialog-symbol" aria-hidden="true">↗</div>
      <button type="button" class="icon-button dialog-close" aria-label="Close dialog" onclick={close} disabled={working}>×</button>
    </div>
    <h2>{mode === 'move' ? 'Move selected items' : 'Copy selected items'}</h2>
    <p class="dialog-description">{paths.length} selected. Choose an existing destination folder. Item names are kept.</p>
    <label class="field-label" for="bulk-destination">Destination folder</label>
    <input id="bulk-destination" class="text-field" bind:value={destination} autocomplete="off" placeholder="Files root" />
    <p class="field-help">Use a folder path relative to Files, such as <code>Archive/2026</code>. Leave blank for the Files root.</p>
    {#if working}<p class="field-help" aria-live="polite">{mode === 'move' ? 'Moving' : 'Copying'} {progress} of {paths.length} items…</p>{/if}
    {#if error}<p class="dialog-error" role="alert">{error}</p>{/if}
    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close} disabled={working}>Cancel</button>
      <button type="submit" class="button button-primary" disabled={working}>{working ? 'Working…' : mode === 'move' ? 'Move items' : 'Copy items'}</button>
    </div>
  </form>
</dialog>
