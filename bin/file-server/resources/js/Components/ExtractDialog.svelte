<script lang="ts">
  import { onMount } from 'svelte';
  import { useForm } from '@inertiajs/svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  type Entry = { name: string; path: string };
  let { mount, entry, onClose }: { mount: string; entry: Entry; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;
  const form = useForm(() => ({ mount, path: entry.path, destination: '' }));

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
      <button type="button" class="icon-button dialog-close" aria-label={text['dialog.close']} onclick={close}>×</button>
    </div>
    <h2>{text['extract.title'].replace('{name}', entry.name)}</h2>
    <p class="dialog-description">{text['dialog.extractDescription']}</p>
    {#if Object.values(form.errors).some(Boolean)}
      <div class="form-errors" role="alert">{#each Object.values(form.errors).filter(Boolean) as error}<p>{error}</p>{/each}</div>
    {/if}
    <label class="field-label" for="extract-destination">{text['action.destination']}</label>
    <input id="extract-destination" class="text-field" bind:value={form.destination} autocomplete="off" placeholder={text['extract.destinationHint']} />
    <p class="field-help">{text['dialog.extractPathHelp']}</p>
    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close} disabled={form.processing}>{text['action.cancel']}</button>
      <button type="submit" class="button button-primary" disabled={form.processing}>{form.processing ? text['dialog.working'] : text['files.extract']}</button>
    </div>
  </form>
</dialog>
