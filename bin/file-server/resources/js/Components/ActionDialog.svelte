<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { useForm } from '@inertiajs/svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  type Entry = { name: string; path: string; kind: 'directory' | 'file' };
  type Mode = 'folder' | 'create-file' | 'upload' | 'rename' | 'move' | 'copy' | 'delete';

  let { mode, mount, currentPath, target, initialFiles = [], onClose }: {
    mode: Mode;
    mount: string;
    currentPath: string;
    target?: Entry;
    initialFiles?: File[];
    onClose: () => void;
  } = $props();

  let dialogElement: HTMLDialogElement;
  let selectedFileNames = $state<string[]>(untrack(() => initialFiles.map((file) => file.name)));
  const form = useForm(() => ({
    mount,
    path: mode === 'folder' || mode === 'upload' ? currentPath : target?.path ?? currentPath,
    name: '',
    destination: '',
    files: initialFiles,
    contents: '',
    overwrite: false,
  }));

  onMount(() => {
    dialogElement.showModal();
    return () => dialogElement.close();
  });

  const titleKeys = {
    folder: 'dialog.createFolder', 'create-file': 'dialog.createFile', upload: 'dialog.uploadFiles', rename: 'dialog.rename', move: 'dialog.moveItem', copy: 'dialog.makeCopy', delete: 'dialog.deleteItem',
  } as const;
  const description = $derived(mode === 'folder'
    ? text['dialog.folderDescription']
    : mode === 'create-file'
      ? text['dialog.fileDescription']
      : mode === 'upload'
        ? text['dialog.uploadDescription']
      : mode === 'rename'
        ? text['dialog.renameDescription'].replace('{name}', target?.name ?? text['files.file'])
        : mode === 'move'
          ? text['dialog.moveDescription'].replace('{name}', target?.name ?? text['files.file'])
          : mode === 'copy'
            ? text['dialog.copyDescription'].replace('{name}', target?.name ?? text['files.file'])
            : text['dialog.deleteDescription'].replace('{name}', target?.name ?? text['files.file']));
  const errors = () => Object.values(form.errors).filter(Boolean);

  function close() {
    dialogElement.close();
    onClose();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    submitAction();
  }

  function submitAction() {
    const options = {
      onSuccess: close,
      onHttpException: (response: { status: number }) => {
        const canOverwrite = mode === 'create-file' || mode === 'upload' || mode === 'rename' || mode === 'move' || mode === 'copy';
        if (response.status !== 409 || !canOverwrite || form.overwrite) return;
        if (!window.confirm(text['dialog.replaceConflict'])) return true;
        form.overwrite = true;
        submitAction();
        return true;
      },
    };
    if (mode === 'folder') form.post('/files/folders', options);
    if (mode === 'create-file') form.post('/files/create-file', options);
    if (mode === 'upload') form.post('/files/upload/multiple', { ...options, forceFormData: true });
    if (mode === 'rename') form.post('/files/rename', options);
    if (mode === 'move') form.post('/files/move', options);
    if (mode === 'copy') form.post('/files/copy', options);
    if (mode === 'delete' && target) form.delete(`/m/${encodeURIComponent(mount)}/${target.path.split('/').map(encodeURIComponent).join('/')}`, options);
  }

  function selectFiles(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    selectedFileNames = Array.from(input.files ?? []).map((file) => file.name);
    form.files = Array.from(input.files ?? []);
  }
</script>

<dialog class="action-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <form onsubmit={submit}>
    <div class="dialog-topline">
    <div class="dialog-symbol" aria-hidden="true">{mode === 'delete' ? '!' : mode === 'upload' ? '↑' : mode === 'folder' || mode === 'create-file' ? '＋' : '↗'}</div>
      <button type="button" class="icon-button dialog-close" aria-label={text['dialog.close']} onclick={close}>×</button>
    </div>
    <h2>{text[titleKeys[mode]]}</h2>
    <p class="dialog-description">{description}</p>

    {#if errors().length}
      <div class="form-errors" role="alert">
        {#each errors() as error}<p>{error}</p>{/each}
      </div>
    {/if}

    {#if mode === 'folder'}
      <label class="field-label" for="folder-name">{text['action.folderName']}</label>
      <input id="folder-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" />
    {:else if mode === 'create-file'}
      <label class="field-label" for="new-file-name">{text['action.fileName']}</label>
      <input id="new-file-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" placeholder="notes.txt" />
    {:else if mode === 'upload'}
      <label class="file-picker" for="upload-file">
        <span class="file-picker-icon" aria-hidden="true">↑</span>
        <span>{selectedFileNames.length ? (selectedFileNames.length === 1 ? text['dialog.oneFileSelected'] : text['dialog.manyFilesSelected'].replace('{count}', String(selectedFileNames.length))) : text['dialog.chooseFiles']}</span>
        <span class="file-picker-help">{text['action.selectFiles']}</span>
      </label>
      {#if selectedFileNames.length}<p class="selected-files">{selectedFileNames.join(', ')}</p>{/if}
      <input id="upload-file" class="visually-hidden" type="file" multiple onchange={selectFiles} required />
    {:else if mode === 'rename'}
      <label class="field-label" for="new-name">{text['action.newName']}</label>
      <input id="new-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" />
    {:else if mode === 'move' || mode === 'copy'}
      <label class="field-label" for="destination">{text['action.destination']}</label>
      <input id="destination" class="text-field" name="destination" bind:value={form.destination} autocomplete="off" placeholder={text['action.rootHint']} />
      <p class="field-help">{text['dialog.destinationHelp']}</p>
    {:else if mode === 'delete'}
      <div class="delete-summary"><span class="delete-item-icon" aria-hidden="true">⌁</span><span>{target?.name}</span></div>
    {/if}

    {#if mode === 'upload' && form.progress}
      <div class="upload-progress" aria-live="polite"><span style={`width: ${form.progress.percentage}%`}></span></div>
      <p class="field-help">{text['common.uploading'].replace('{percent}', String(form.progress.percentage))}</p>
    {/if}

    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close}>{text['action.cancel']}</button>
      <button type="submit" class:button-danger={mode === 'delete'} class="button button-primary" disabled={form.processing || (mode === 'upload' && !form.files.length)}>
        {form.processing ? text['dialog.working'] : mode === 'delete' ? text['common.delete'] : mode === 'folder' ? text['dialog.createFolderButton'] : mode === 'create-file' ? text['dialog.createFileButton'] : mode === 'upload' ? `${text['files.uploadShort']}${form.files.length ? ` ${form.files.length}` : ''}` : mode === 'rename' ? text['dialog.saveName'] : mode === 'move' ? text['files.move'] : text['common.copy']}
      </button>
    </div>
  </form>
</dialog>
