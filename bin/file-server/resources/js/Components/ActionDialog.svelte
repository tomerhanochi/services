<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { useForm } from '@inertiajs/svelte';

  type Entry = { name: string; path: string; kind: 'directory' | 'file' };
  type Mode = 'folder' | 'create-file' | 'upload' | 'rename' | 'move' | 'copy' | 'delete';

  let { mode, currentPath, target, initialFiles = [], onClose }: {
    mode: Mode;
    currentPath: string;
    target?: Entry;
    initialFiles?: File[];
    onClose: () => void;
  } = $props();

  let dialogElement: HTMLDialogElement;
  let selectedFileNames = $state<string[]>(untrack(() => initialFiles.map((file) => file.name)));
  const form = useForm(() => ({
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

  const titles: Record<Mode, string> = {
    folder: 'Create a folder', 'create-file': 'Create a file', upload: 'Upload files', rename: 'Rename', move: 'Move item', copy: 'Make a copy', delete: 'Delete item',
  };
  const description = $derived(mode === 'folder'
    ? 'Choose a name for the new folder.'
    : mode === 'create-file'
      ? 'Create an empty file. You can add text after opening it in the editor.'
      : mode === 'upload'
        ? 'Choose one or more files to add to this folder.'
      : mode === 'rename'
        ? `Enter a new name for “${target?.name ?? 'this item'}”.`
        : mode === 'move'
          ? `Choose where to move “${target?.name ?? 'this item'}”.`
          : mode === 'copy'
            ? `Choose where to copy “${target?.name ?? 'this item'}”.`
            : `“${target?.name ?? 'This item'}” will be permanently deleted.`);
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
        if (!window.confirm('An item with this name already exists. Replace it? This cannot be undone.')) return true;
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
    if (mode === 'delete' && target) form.delete(`/files/${target.path.split('/').map(encodeURIComponent).join('/')}`, options);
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
      <button type="button" class="icon-button dialog-close" aria-label="Close dialog" onclick={close}>×</button>
    </div>
    <h2>{titles[mode]}</h2>
    <p class="dialog-description">{description}</p>

    {#if errors().length}
      <div class="form-errors" role="alert">
        {#each errors() as error}<p>{error}</p>{/each}
      </div>
    {/if}

    {#if mode === 'folder'}
      <label class="field-label" for="folder-name">Folder name</label>
      <input id="folder-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" />
    {:else if mode === 'create-file'}
      <label class="field-label" for="new-file-name">File name</label>
      <input id="new-file-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" placeholder="notes.txt" />
    {:else if mode === 'upload'}
      <label class="file-picker" for="upload-file">
        <span class="file-picker-icon" aria-hidden="true">↑</span>
        <span>{selectedFileNames.length ? `${selectedFileNames.length} file${selectedFileNames.length === 1 ? '' : 's'} selected` : 'Choose files'}</span>
        <span class="file-picker-help">Select one or more files from your device</span>
      </label>
      {#if selectedFileNames.length}<p class="selected-files">{selectedFileNames.join(', ')}</p>{/if}
      <input id="upload-file" class="visually-hidden" type="file" multiple onchange={selectFiles} required />
    {:else if mode === 'rename'}
      <label class="field-label" for="new-name">New name</label>
      <input id="new-name" class="text-field" name="name" bind:value={form.name} autocomplete="off" required maxlength="255" />
    {:else if mode === 'move' || mode === 'copy'}
      <label class="field-label" for="destination">Destination folder</label>
      <input id="destination" class="text-field" name="destination" bind:value={form.destination} autocomplete="off" placeholder="Files root" />
      <p class="field-help">Enter an existing folder path relative to Files, such as <code>Archive/2026</code>. Leave blank for the Files root.</p>
    {:else if mode === 'delete'}
      <div class="delete-summary"><span class="delete-item-icon" aria-hidden="true">⌁</span><span>{target?.name}</span></div>
    {/if}

    {#if mode === 'upload' && form.progress}
      <div class="upload-progress" aria-live="polite"><span style={`width: ${form.progress.percentage}%`}></span></div>
      <p class="field-help">Uploading {form.progress.percentage}%</p>
    {/if}

    <div class="dialog-actions">
      <button type="button" class="button button-secondary" onclick={close}>Cancel</button>
      <button type="submit" class:button-danger={mode === 'delete'} class="button button-primary" disabled={form.processing || (mode === 'upload' && !form.files.length)}>
        {form.processing ? 'Working…' : mode === 'delete' ? 'Delete' : mode === 'folder' ? 'Create folder' : mode === 'create-file' ? 'Create file' : mode === 'upload' ? `Upload${form.files.length ? ` ${form.files.length}` : ''}` : mode === 'rename' ? 'Save name' : mode === 'move' ? 'Move' : 'Copy'}
      </button>
    </div>
  </form>
</dialog>
