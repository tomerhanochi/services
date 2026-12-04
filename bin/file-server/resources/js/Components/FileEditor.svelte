<script lang="ts">
  import { onMount } from 'svelte';
  import { useForm } from '@inertiajs/svelte';

  let { entry, onClose }: { entry: { name: string; path: string }; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  let loading = $state(true);
  let loadError = $state('');
  const form = useForm(() => ({ path: entry.path, contents: '' }));

  onMount(() => {
    dialogElement.showModal();
    void loadFile();
    return () => dialogElement.close();
  });

  async function loadFile() {
    const filePath = entry.path.split('/').map(encodeURIComponent).join('/');
    try {
      const response = await fetch(`/preview/${filePath}`, { credentials: 'same-origin' });
      if (!response.ok) throw new Error(`Could not open this file (${response.status}).`);
      const contents = await response.text();
      if (contents.length > 2_000_000) throw new Error('This file is too large to edit in the browser.');
      form.contents = contents;
    } catch (cause) {
      loadError = cause instanceof Error ? cause.message : 'Could not open this file.';
    } finally {
      loading = false;
    }
  }

  function close() {
    dialogElement.close();
    onClose();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    form.post('/files/edit', { onSuccess: close });
  }
</script>

<dialog class="editor-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <form onsubmit={submit}>
    <header class="editor-header">
      <div><p class="eyebrow">Text editor</p><h2>{entry.name}</h2></div>
      <button type="button" class="icon-button" aria-label="Close editor" onclick={close}>×</button>
    </header>
    {#if loading}
      <div class="editor-loading" aria-live="polite">Loading file…</div>
    {:else if loadError}
      <div class="form-errors" role="alert">{loadError}</div>
    {:else}
      <label class="sr-only" for="file-contents">File contents</label>
      <textarea id="file-contents" class="editor-textarea" bind:value={form.contents} spellcheck="false" maxlength="2000000"></textarea>
      {#if Object.values(form.errors).some(Boolean)}
        <div class="form-errors" role="alert">{Object.values(form.errors).filter(Boolean).join(' ')}</div>
      {/if}
    {/if}
    <div class="editor-footer">
      <span>{loading ? '' : `${form.contents.length.toLocaleString()} characters`}</span>
      <div class="dialog-actions">
        <button type="button" class="button button-secondary" onclick={close}>Cancel</button>
        <button type="submit" class="button button-primary" disabled={loading || Boolean(loadError) || form.processing}>{form.processing ? 'Saving…' : 'Save changes'}</button>
      </div>
    </div>
  </form>
</dialog>
