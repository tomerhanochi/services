<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { router } from '@inertiajs/svelte';
  import ActionDialog from '../../Components/ActionDialog.svelte';
  import AppHeader from '../../Components/AppHeader.svelte';
  import FileTable from '../../Components/FileTable.svelte';
  import BulkTransferDialog from '../../Components/BulkTransferDialog.svelte';
  import FileEditor from '../../Components/FileEditor.svelte';
  import PreviewDialog from '../../Components/PreviewDialog.svelte';
  import FileToolbar from '../../Components/FileToolbar.svelte';
  import ShareDialog from '../../Components/ShareDialog.svelte';
  import ShareManager from '../../Components/ShareManager.svelte';
  import ExtractDialog from '../../Components/ExtractDialog.svelte';
  import ChecksumDialog from '../../Components/ChecksumDialog.svelte';
  import StorageUsage from '../../Components/StorageUsage.svelte';
  import WorkflowDialog from '../../Components/WorkflowDialog.svelte';

  type Entry = { name: string; path: string; kind: 'directory' | 'file'; size?: number; modifiedAt?: string };
  type Workflow = { id: string; label: string };
  type Action = 'folder' | 'create-file' | 'upload' | 'shares' | 'preview' | 'download' | 'checksum' | 'edit' | 'rename' | 'move' | 'copy' | 'extract' | 'share' | 'delete';
  type DialogState = { mode: 'folder' | 'create-file' | 'upload' | 'rename' | 'move' | 'copy' | 'delete'; target?: Entry };

  let { mount, path, entries, breadcrumbs, user, permissions = { canBrowse: true, canDownload: false, canWrite: false, canCreate: false, canRename: false, canModify: false, canDelete: false, canExecute: false, canShare: false }, searchQuery = '', nextCursor = null, hasMore = false }: {
    mount: { name: string };
    path: string;
    entries: Entry[];
    breadcrumbs: Array<{ label: string; path: string }>;
    user?: { name: string } | null;
    permissions?: { canBrowse: boolean; canDownload: boolean; canWrite: boolean; canCreate?: boolean; canRename?: boolean; canModify?: boolean; canDelete?: boolean; canExecute?: boolean; canShare: boolean };
    searchQuery?: string;
    nextCursor?: string | null;
    hasMore?: boolean;
  } = $props();

  let displayedEntries = $state<Entry[]>(untrack(() => entries));
  let listingIdentity = untrack(() => `${path}\u0000${searchQuery}`);
  let loadingMore = $state(false);
  let dialog = $state<DialogState | null>(null);
  let shareEntry = $state<Entry | null>(null);
  let editorEntry = $state<Entry | null>(null);
  let extractEntry = $state<Entry | null>(null);
  let checksumEntry = $state<Entry | null>(null);
  let workflows = $state<Workflow[]>([]);
  let workflowRun = $state<{ workflow: Workflow; entry: Entry } | null>(null);
  let showShareManager = $state(false);
  let previewEntry = $state<Entry | null>(null);
  let bulkWorking = $state(false);
  let bulkError = $state('');
  let uploadStatus = $state('');
  let pendingFiles = $state<File[]>([]);
  let transfer = $state<{ mode: 'move' | 'copy'; paths: string[] } | null>(null);

  onMount(() => {
    if (!permissions.canExecute || !permissions.canDownload) return;
    const controller = new AbortController();
    void fetch('/workflows', { credentials: 'same-origin', headers: { Accept: 'application/json' }, signal: controller.signal })
      .then(async (response) => {
        if (!response.ok) return;
        const payload = await response.json() as { workflows?: Workflow[] };
        workflows = Array.isArray(payload.workflows)
          ? payload.workflows.filter((item) => typeof item.id === 'string' && typeof item.label === 'string')
          : [];
      })
      .catch(() => { if (!controller.signal.aborted) workflows = []; });
    return () => controller.abort();
  });

  $effect(() => {
    const identity = `${path}\u0000${searchQuery}`;
    if (identity !== listingIdentity) {
      listingIdentity = identity;
      displayedEntries = entries;
    }
  });

  function handleAction(action: Action, entry?: Entry) {
    if (action === 'folder' || action === 'create-file' || action === 'upload') {
      if (action !== 'upload') pendingFiles = [];
      dialog = { mode: action };
      return;
    }
    if (action === 'shares') {
      showShareManager = true;
      return;
    }
    if (!entry) return;
    if (action === 'preview') {
      previewEntry = entry;
      return;
    }
    if (action === 'download') {
      window.location.assign(`/download/${entry.path.split('/').map(encodeURIComponent).join('/')}`);
      return;
    }
    if (action === 'share') {
      shareEntry = entry;
      return;
    }
    if (action === 'edit') {
      editorEntry = entry;
      return;
    }
    if (action === 'extract') {
      if (!(permissions.canCreate ?? permissions.canWrite) || !permissions.canDownload || !/\.(tar|zip)$/i.test(entry.name)) return;
      extractEntry = entry;
      return;
    }
    if (action === 'checksum') {
      if (!permissions.canDownload) return;
      checksumEntry = entry;
      return;
    }
    dialog = { mode: action, target: entry };
  }

  function openWorkflow(workflow: Workflow, entry: Entry) {
    if (!permissions.canExecute || !permissions.canDownload || entry.kind !== 'file') return;
    workflowRun = { workflow, entry };
  }

  function searchFiles(value: string) {
    if (value) {
      router.get('/search', { q: value }, { preserveState: true, preserveScroll: true });
      return;
    }
    const destination = path ? `/files/${path.split('/').map(encodeURIComponent).join('/')}` : '/';
    router.get(destination, {}, { preserveState: false });
  }

  function loadMore() {
    if (!nextCursor || loadingMore) return;
    loadingMore = true;
    const url = searchQuery ? '/search' : path ? `/files/${path.split('/').map(encodeURIComponent).join('/')}` : '/';
    const query = searchQuery ? { q: searchQuery, cursor: nextCursor } : { cursor: nextCursor };
    router.get(url, query, {
      preserveState: true,
      preserveScroll: true,
      only: ['entries', 'nextCursor', 'hasMore'],
      onSuccess: (page) => {
        const nextEntries = (page.props as { entries?: Entry[] }).entries ?? [];
        const known = new Set(displayedEntries.map((entry) => entry.path));
        displayedEntries = [...displayedEntries, ...nextEntries.filter((entry) => !known.has(entry.path))];
      },
      onFinish: () => { loadingMore = false; },
    });
  }

  async function handleBulkAction(action: 'archive' | 'delete' | 'move' | 'copy', paths: string[]) {
    if (action === 'move' || action === 'copy') {
      transfer = { mode: action, paths: [...paths] };
      return;
    }
    if (action === 'delete' && !window.confirm(`Permanently delete ${paths.length} selected item${paths.length === 1 ? '' : 's'}?`)) return;
    bulkWorking = true;
    bulkError = '';
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    try {
      if (action === 'archive') {
        const response = await fetch('/archive', {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json', Accept: 'application/x-tar', 'X-CSRF-TOKEN': csrf },
          body: JSON.stringify({ paths }),
        });
        if (!response.ok) throw new Error(`Could not create archive (${response.status}).`);
        const blobUrl = URL.createObjectURL(await response.blob());
        const link = document.createElement('a');
        link.href = blobUrl;
        link.download = 'files.tar';
        link.click();
        window.setTimeout(() => URL.revokeObjectURL(blobUrl), 1000);
      } else {
        for (const itemPath of paths) {
          const encoded = itemPath.split('/').map(encodeURIComponent).join('/');
          const response = await fetch(`/files/${encoded}`, {
            method: 'DELETE',
            credentials: 'same-origin',
            headers: { Accept: 'application/json', 'X-CSRF-TOKEN': csrf },
          });
          if (!response.ok) throw new Error(`Could not delete ${itemPath} (${response.status}).`);
        }
        router.reload();
      }
    } catch (cause) {
      bulkError = cause instanceof Error ? cause.message : 'The selected action could not be completed.';
      if (action === 'delete') router.reload();
    } finally {
      bulkWorking = false;
    }
  }

  type DroppedFile = { file: File; relativePath: string };
  type DirectoryEntry = FileSystemEntry & { createReader(): { readEntries(success: (entries: FileSystemEntry[]) => void, failure: (error: DOMException) => void): void } };
  type FileEntry = FileSystemEntry & { file(success: (file: File) => void, failure: (error: DOMException) => void): void };

  function safeSegment(name: string) {
    return !!name && name !== '.' && name !== '..' && !name.includes('/') && !name.includes('\\') && !name.includes('\0');
  }

  function readDirectory(directory: DirectoryEntry): Promise<FileSystemEntry[]> {
    const reader = directory.createReader();
    return new Promise((resolve, reject) => {
      const entries: FileSystemEntry[] = [];
      const readBatch = () => reader.readEntries((batch) => {
        if (!batch.length) return resolve(entries);
        entries.push(...batch);
        readBatch();
      }, reject);
      readBatch();
    });
  }

  async function collectDroppedEntry(entry: FileSystemEntry, prefix: string, files: DroppedFile[], folders: Set<string>) {
    if (!safeSegment(entry.name)) throw new Error('A dropped item has an invalid name.');
    const relativePath = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isDirectory) {
      folders.add(relativePath);
      const children = await readDirectory(entry as DirectoryEntry);
      for (const child of children) await collectDroppedEntry(child, relativePath, files, folders);
      return;
    }
    const file = await new Promise<File>((resolve, reject) => (entry as FileEntry).file(resolve, reject));
    files.push({ file, relativePath });
  }

  async function uploadDroppedFolder(items: DataTransferItem[]) {
    const files: DroppedFile[] = [];
    const folders = new Set<string>();
    // Snapshot every browser-owned DataTransferItem before the first await;
    // browsers can invalidate the drag data store after the drop event returns.
    const droppedItems = items.map((item) => ({ entry: item.webkitGetAsEntry?.(), file: item.getAsFile() }));
    for (const { entry, file: droppedFile } of droppedItems) {
      if (entry) {
        await collectDroppedEntry(entry, '', files, folders);
        continue;
      }
      const file = droppedFile;
      if (!file) continue;
      const relativePath = (file as File & { webkitRelativePath?: string }).webkitRelativePath || file.name;
      const segments = relativePath.split('/');
      if (segments.some((segment) => !safeSegment(segment))) throw new Error('A dropped item has an invalid folder path.');
      files.push({ file, relativePath: segments.join('/') });
      for (let i = 1; i < segments.length; i += 1) folders.add(segments.slice(0, i).join('/'));
    }
    if (!files.length && !folders.size) return;
    if (!folders.size) {
      pendingFiles = files.map(({ file }) => file);
      dialog = { mode: 'upload' };
      return;
    }

    bulkWorking = true;
    bulkError = '';
    uploadStatus = 'Preparing folders…';
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    const headers = { Accept: 'application/json', 'X-CSRF-TOKEN': csrf };
    try {
      const orderedFolders = [...folders].sort((a, b) => a.split('/').length - b.split('/').length || a.localeCompare(b));
      for (const folder of orderedFolders) {
        const segments = folder.split('/');
        const name = segments.pop()!;
        const parent = [path, ...segments].filter(Boolean).join('/');
        const response = await fetch('/files/folders', {
          method: 'POST', credentials: 'same-origin', headers: { ...headers, 'Content-Type': 'application/json' },
          body: JSON.stringify({ path: parent, name }),
        });
        // A 409 can mean the folder already exists. A conflicting file will be
        // caught when the server validates the destination of the upload.
        if (!response.ok && response.status !== 409) throw new Error(`Could not create folder “${folder}” (${response.status}).`);
      }

      const groups = new Map<string, File[]>();
      for (const item of files) {
        const segments = item.relativePath.split('/');
        const name = segments.pop()!;
        const relativeParent = segments.join('/');
        const destination = [path, relativeParent].filter(Boolean).join('/');
        if (item.file.name !== name) throw new Error(`Could not preserve the name of “${item.file.name}”.`);
        groups.set(destination, [...(groups.get(destination) ?? []), item.file]);
      }

      let overwrite = false;
      let uploaded = 0;
      for (const [destination, destinationFiles] of groups) {
        uploadStatus = `Uploading ${uploaded + 1} of ${groups.size} folders…`;
        const send = (replace: boolean) => {
          const data = new FormData();
          data.append('path', destination);
          if (replace) data.append('overwrite', 'true');
          for (const file of destinationFiles) data.append('files[]', file, file.name);
          return fetch('/files/upload/multiple', { method: 'POST', credentials: 'same-origin', headers, body: data });
        };
        let response = await send(overwrite);
        if (response.status === 409 && !overwrite) {
          if (!(permissions.canModify ?? permissions.canWrite)) throw new Error('A file already exists and this account cannot replace existing files.');
          if (!window.confirm('Some dropped files already exist. Replace conflicting files? This cannot be undone.')) throw new Error('Upload stopped. Some folders may already have been created.');
          overwrite = true;
          response = await send(true);
        }
        if (!response.ok) throw new Error(`Could not upload files into “${destination || 'Files'}” (${response.status}). Some folders or files may already have been added.`);
        uploaded += 1;
      }
      uploadStatus = '';
      router.reload();
    } catch (cause) {
      bulkError = cause instanceof Error ? cause.message : 'Could not upload the dropped folder.';
      uploadStatus = '';
      router.reload();
    } finally {
      bulkWorking = false;
    }
  }

  async function handleDroppedFiles(items: DataTransferItem[]) {
    if (!(permissions.canCreate ?? permissions.canWrite) || !items.length) return;
    try {
      await uploadDroppedFolder(items);
    } catch (cause) {
      bulkError = cause instanceof Error ? cause.message : 'Could not read the dropped files.';
    }
  }

  function finishTransfer(destination: string) {
    transfer = null;
    const target = destination ? `/files/${destination.split('/').map(encodeURIComponent).join('/')}` : '/';
    router.get(target, {}, { preserveState: false });
  }
</script>

<svelte:head>
  <title>{searchQuery ? `Search · ${mount.name}` : `${mount.name} · File browser`}</title>
  <meta name="description" content="Browse and manage files securely." />
</svelte:head>

<div class="app-shell">
  <AppHeader {user} query={searchQuery || ''} onSearch={searchFiles} />

  <main class="workspace">
    <div class="workspace-heading">
      <div>
        <p class="eyebrow">Your workspace</p>
        <h1>{searchQuery ? 'Search results' : mount.name}</h1>
        <p class="workspace-description">{searchQuery ? `Showing matches for “${searchQuery}”` : 'Keep your files organized and close at hand.'}</p>
      </div>
      <span class="mount-badge"><span class="mount-dot" aria-hidden="true"></span>Private mount</span>
    </div>

    <FileToolbar {breadcrumbs} itemCount={displayedEntries.length} canCreate={(permissions.canCreate ?? permissions.canWrite) && !searchQuery} canShare={permissions.canShare && permissions.canDownload} onAction={(action) => handleAction(action)} />
    {#if bulkError}<p class="bulk-error" role="alert">{bulkError}</p>{/if}
    {#if uploadStatus}<p class="field-help" role="status" aria-live="polite">{uploadStatus}</p>{/if}
    <FileTable entries={displayedEntries} {permissions} {workflows} {bulkWorking} onAction={(action, entry) => handleAction(action, entry)} onWorkflow={openWorkflow} onBulkAction={handleBulkAction} onDropFiles={handleDroppedFiles} />
    {#if hasMore}<div class="load-more-wrap"><button type="button" class="button button-secondary" onclick={loadMore} disabled={loadingMore}>{loadingMore ? 'Loading…' : 'Load more'}</button></div>{/if}
    <footer class="workspace-footer"><span>{displayedEntries.length} {displayedEntries.length === 1 ? 'item' : 'items'} loaded here</span><StorageUsage /></footer>
  </main>

  {#if dialog}
    {#key `${dialog.mode}:${dialog.target?.path ?? path}`}
      <ActionDialog mode={dialog.mode} currentPath={path} target={dialog.target} initialFiles={pendingFiles} onClose={() => { dialog = null; pendingFiles = []; }} />
    {/key}
  {/if}
  {#if shareEntry}
    <ShareDialog entry={shareEntry} onClose={() => { shareEntry = null; }} />
  {/if}
  {#if showShareManager}
    <ShareManager onClose={() => { showShareManager = false; }} />
  {/if}
  {#if previewEntry}
    <PreviewDialog entry={previewEntry} onClose={() => { previewEntry = null; }} />
  {/if}
  {#if transfer}
    <BulkTransferDialog mode={transfer.mode} paths={transfer.paths} onClose={() => { transfer = null; }} onSuccess={finishTransfer} onPartial={() => router.reload()} />
  {/if}
  {#if editorEntry}
    <FileEditor entry={editorEntry} onClose={() => { editorEntry = null; }} />
  {/if}
  {#if extractEntry}
    <ExtractDialog entry={extractEntry} onClose={() => { extractEntry = null; }} />
  {/if}
  {#if checksumEntry}
    <ChecksumDialog entry={checksumEntry} onClose={() => { checksumEntry = null; }} />
  {/if}
  {#if workflowRun}
    <WorkflowDialog entry={workflowRun.entry} workflow={workflowRun.workflow} onClose={(success) => { workflowRun = null; if (success) router.reload(); }} />
  {/if}
</div>
