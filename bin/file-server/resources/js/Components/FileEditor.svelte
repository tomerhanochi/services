<script lang="ts">
  import { onMount } from 'svelte';
  import { useForm } from '@inertiajs/svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  let { mount, entry, onClose }: { mount: string; entry: { name: string; path: string }; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  let loading = $state(true);
  let loadError = $state('');
  const form = useForm(() => ({ mount, path: entry.path, contents: '' }));

  onMount(() => {
    dialogElement.showModal();
    void loadFile();
    return () => dialogElement.close();
  });

  async function loadFile() {
    const filePath = entry.path.split('/').map(encodeURIComponent).join('/');
    try {
      const response = await fetch(`/preview/${encodeURIComponent(mount)}/${filePath}`, { credentials: 'same-origin' });
      if (!response.ok) throw new Error(text['editor.loadFailed']);
      const contents = await response.text();
      if (contents.length > 2_000_000) throw new Error(text['dialog.textTooLarge']);
      form.contents = contents;
    } catch (cause) {
      loadError = cause instanceof Error ? cause.message : text['editor.loadFailed'];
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
      <div><p class="eyebrow">{text['editor.title']}</p><h2>{entry.name}</h2></div>
      <button type="button" class="icon-button" aria-label={text['dialog.editorClose']} onclick={close}>×</button>
    </header>
    {#if loading}
      <div class="editor-loading" aria-live="polite">{text['editor.loading']}</div>
    {:else if loadError}
      <div class="form-errors" role="alert">{loadError}</div>
    {:else}
      <label class="sr-only" for="file-contents">{text['editor.contents']}</label>
      <textarea id="file-contents" class="editor-textarea" bind:value={form.contents} spellcheck="false" maxlength="2000000"></textarea>
      {#if Object.values(form.errors).some(Boolean)}
        <div class="form-errors" role="alert">{Object.values(form.errors).filter(Boolean).join(' ')}</div>
      {/if}
    {/if}
    <div class="editor-footer">
      <span>{loading ? '' : `${form.contents.length.toLocaleString($locale)} ${text['editor.characters']}`}</span>
      <div class="dialog-actions">
        <button type="button" class="button button-secondary" onclick={close}>{text['action.cancel']}</button>
        <button type="submit" class="button button-primary" disabled={loading || Boolean(loadError) || form.processing}>{form.processing ? text['editor.saving'] : text['editor.saveChanges']}</button>
      </div>
    </div>
  </form>
</dialog>
