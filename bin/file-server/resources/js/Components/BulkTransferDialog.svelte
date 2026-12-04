<script lang="ts">
  import { onMount } from 'svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  let { mode, mount, paths, onClose, onSuccess, onPartial }: {
    mode: 'move' | 'copy';
    mount: string;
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
          body: JSON.stringify({ mount, path, destination: destination.trim(), overwrite }),
        });
        let response = await send(overwriteConflicts);
        if (response.status === 409 && !overwriteConflicts) {
          const replace = window.confirm(text['dialog.replaceBulk']);
          if (!replace) throw new Error(text['dialog.partialTransfer']);
          overwriteConflicts = true;
          response = await send(true);
        }
        if (!response.ok) throw new Error((mode === 'move' ? text['dialog.moveFailed'] : text['dialog.copyItemFailed']).replace('{path}', path).replace('{status}', String(response.status)));
        progress += 1;
      }
      onSuccess(destination.trim());
      close();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : text['dialog.transferFailed'];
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
      <button type="button" class="icon-button dialog-close" aria-label={text['dialog.close']} onclick={close} disabled={working}>×</button>
    </div>
    <h2>{mode === 'move' ? text['dialog.moveSelected'] : text['dialog.copySelected']}</h2>
    <p class="dialog-description">{text['dialog.bulkDescription'].replace('{count}', String(paths.length))}</p>
    <label class="field-label" for="bulk-destination">{text['action.destination']}</label>
    <input id="bulk-destination" class="text-field" bind:value={destination} autocomplete="off" placeholder={text['dialog.filesRoot']} />
    <p class="field-help">{text['transfer.destinationHelp']}</p>
    {#if working}<p class="field-help" aria-live="polite">{(mode === 'move' ? text['dialog.moveProgress'] : text['dialog.copyProgress']).replace('{done}', String(progress)).replace('{total}', String(paths.length))}</p>{/if}
    {#if error}<p class="dialog-error" role="alert">{error}</p>{/if}
    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close} disabled={working}>{text['action.cancel']}</button>
      <button type="submit" class="button button-primary" disabled={working}>{working ? text['dialog.working'] : mode === 'move' ? text['dialog.moveSelected'] : text['dialog.copySelected']}</button>
    </div>
  </form>
</dialog>
