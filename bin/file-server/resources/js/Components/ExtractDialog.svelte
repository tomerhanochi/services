<script lang="ts">
  import { onMount } from 'svelte';
  import { useForm } from '@inertiajs/svelte';

  type Entry = { name: string; path: string };
  let { entry, onClose }: { entry: Entry; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  const form = useForm(() => ({ path: entry.path, destination: '' }));

  onMount(() => {
    dialogElement.showModal();
    return () => dialogElement.close();
  });

  function close() {
    dialogElement.close();
    onClose();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    form.post('/extract', { onSuccess: close });
  }
</script>

<dialog class="action-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <form onsubmit={submit}>
    <div class="dialog-topline">
      <div class="dialog-symbol" aria-hidden="true">↧</div>
      <button type="button" class="icon-button dialog-close" aria-label="Close extraction dialog" onclick={close}>×</button>
    </div>
    <h2>Extract {entry.name}</h2>
    <p class="dialog-description">The archive will be expanded into the selected folder. Unsafe paths and unsupported entries are rejected.</p>
    {#if Object.values(form.errors).some(Boolean)}
      <div class="form-errors" role="alert">{#each Object.values(form.errors).filter(Boolean) as error}<p>{error}</p>{/each}</div>
    {/if}
    <label class="field-label" for="extract-destination">Destination folder</label>
    <input id="extract-destination" class="text-field" bind:value={form.destination} autocomplete="off" placeholder="Archive’s parent folder" />
    <p class="field-help">Enter an existing folder path relative to Files. Leave blank to use the archive’s parent folder.</p>
    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close} disabled={form.processing}>Cancel</button>
      <button type="submit" class="button button-primary" disabled={form.processing}>{form.processing ? 'Extracting…' : 'Extract archive'}</button>
    </div>
  </form>
</dialog>
