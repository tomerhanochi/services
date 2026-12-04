<script lang="ts">
  import { onMount } from 'svelte';
  import { Link } from '@inertiajs/svelte';
  import FileActions from './FileActions.svelte';
  import { locale, messages } from '../i18n';
  const text = $derived(messages[$locale]);
  type Entry = {
    name: string;
    path: string;
    kind: 'directory' | 'file';
    size?: number;
    modifiedAt?: string;
  };
  type SortKey = 'name' | 'modifiedAt' | 'size';
  type Action = 'preview' | 'download' | 'checksum' | 'edit' | 'rename' | 'move' | 'copy' | 'extract' | 'delete';

  let { entries, mount, permissions, onAction, onBulkAction, onDropFiles, bulkWorking = false }: {
    entries: Entry[];
    mount: string;
    permissions: { canBrowse: boolean; canDownload: boolean; canWrite: boolean; canCreate?: boolean; canRename?: boolean; canModify?: boolean; canDelete?: boolean };
    onAction: (action: Action, entry: Entry) => void;
    onBulkAction: (action: 'archive' | 'delete' | 'move' | 'copy', paths: string[]) => void;
    onDropFiles: (items: DataTransferItem[]) => void;
    bulkWorking?: boolean;
  } = $props();

  let sortKey = $state<SortKey>('name');
  let sortDirection = $state<'asc' | 'desc'>('asc');
  let viewMode = $state<'list' | 'grid'>('list');
  let selectedPaths = $state<string[]>([]);
  let allSelected = $derived(entries.length > 0 && entries.every((entry) => selectedPaths.includes(entry.path)));
  let sortedEntries = $derived([...entries].sort((a, b) => {
    if (a.kind !== b.kind) return a.kind === 'directory' ? -1 : 1;
    let result = 0;
    if (sortKey === 'name') result = a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' });
    if (sortKey === 'modifiedAt') result = Number(a.modifiedAt ?? 0) - Number(b.modifiedAt ?? 0);
    if (sortKey === 'size') result = (a.size ?? 0) - (b.size ?? 0);
    return sortDirection === 'asc' ? result : -result;
  }));

  const fileHref = (entryPath: string) => `/download/${encodeURIComponent(mount)}/${entryPath.split('/').map(encodeURIComponent).join('/')}`;
  const directoryHref = (entryPath: string) => `/m/${encodeURIComponent(mount)}/${entryPath.split('/').map(encodeURIComponent).join('/')}`;

  $effect(() => {
    const visible = new Set(entries.map((entry) => entry.path));
    const current = selectedPaths.filter((path) => visible.has(path));
    if (current.length !== selectedPaths.length) selectedPaths = current;
  });

  function toggleSelection(path: string, checked: boolean) {
    selectedPaths = checked ? [...new Set([...selectedPaths, path])] : selectedPaths.filter((item) => item !== path);
  }
  function toggleAll(event: Event) {
    selectedPaths = (event.currentTarget as HTMLInputElement).checked ? entries.map((entry) => entry.path) : [];
  }
  let dragDepth = 0;
  let dragActive = $state(false);
  function handleDragEnter(event: DragEvent) {
    if (!(permissions.canCreate ?? permissions.canWrite) || !event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    dragDepth += 1;
    dragActive = true;
  }
  function handleDragOver(event: DragEvent) {
    if (!(permissions.canCreate ?? permissions.canWrite) || !event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
  }
  function handleDragLeave(event: DragEvent) {
    if (!(permissions.canCreate ?? permissions.canWrite) || !event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    dragDepth = Math.max(0, dragDepth - 1);
    if (!dragDepth) dragActive = false;
  }
  function handleDrop(event: DragEvent) {
    if (!(permissions.canCreate ?? permissions.canWrite) || !event.dataTransfer?.items.length) return;
    event.preventDefault();
    dragDepth = 0;
    dragActive = false;
    onDropFiles(Array.from(event.dataTransfer.items));
  }
  function handleSelectionKeys(event: KeyboardEvent) {
    const target = event.target;
    const editing = target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
    if (editing) return;
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a') {
      event.preventDefault();
      selectedPaths = entries.map((entry) => entry.path);
    } else if (event.key === 'Escape' && selectedPaths.length) {
      selectedPaths = [];
    }
  }

  function formatBytes(value?: number) {
    if (value == null) return '—';
    if (value < 1024) return `${value} B`;
    const units = ['KB', 'MB', 'GB', 'TB'];
    let size = value;
    let unit = -1;
    do { size /= 1024; unit += 1; } while (size >= 1024 && unit < units.length - 1);
    return `${size.toFixed(size >= 10 ? 0 : 1)} ${units[unit]}`;
  }
  function formatDate(timestamp?: string) {
    if (!timestamp) return '—';
    const date = new Date(Number(timestamp) * 1000);
    return Number.isNaN(date.getTime()) ? '—' : date.toLocaleDateString($locale, { month: 'short', day: 'numeric', year: 'numeric' });
  }
  const extension = (name: string) => name.includes('.') ? name.split('.').pop()?.slice(0, 4).toUpperCase() ?? '' : '';

  onMount(() => {
    try {
      const savedView = localStorage.getItem('fileserver-view');
      if (savedView === 'list' || savedView === 'grid') viewMode = savedView;
    } catch { /* The list view remains available when storage is disabled. */ }

    function handleViewShortcut(event: KeyboardEvent) {
      const target = event.target;
      const editing = target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
      if (editing || event.metaKey || event.ctrlKey || event.altKey || event.key.toLowerCase() !== 'g') return;
      if (document.querySelector('dialog[open]')) return;
      event.preventDefault();
      setViewMode(viewMode === 'list' ? 'grid' : 'list');
    }
    window.addEventListener('keydown', handleViewShortcut);
    return () => window.removeEventListener('keydown', handleViewShortcut);
  });

  function setViewMode(mode: 'list' | 'grid') {
    viewMode = mode;
    try { localStorage.setItem('fileserver-view', mode); } catch { /* Keep this session's choice when storage is unavailable. */ }
  }
</script>

{#if selectedPaths.length}
  <div class="selection-toolbar" aria-live="polite">
    <span>{text['files.selected'].replace('{count}', String(selectedPaths.length))}</span>
    <div class="selection-actions">
      {#if permissions.canDownload}<button type="button" class="button button-secondary" disabled={bulkWorking} onclick={() => onBulkAction('archive', selectedPaths)}>{bulkWorking ? text['files.working'] : text['files.downloadArchive']}</button>{/if}
      {#if (permissions.canRename ?? permissions.canWrite) && (permissions.canCreate ?? permissions.canWrite)}<button type="button" class="button button-secondary" disabled={bulkWorking} onclick={() => onBulkAction('move', selectedPaths)}>{text['files.moveSelected']}</button>{/if}
      {#if (permissions.canCreate ?? permissions.canWrite)}<button type="button" class="button button-secondary" disabled={bulkWorking} onclick={() => onBulkAction('copy', selectedPaths)}>{text['files.copySelected']}</button>{/if}
      {#if (permissions.canDelete ?? permissions.canWrite)}<button type="button" class="button button-danger" disabled={bulkWorking} onclick={() => onBulkAction('delete', selectedPaths)}>{text['files.deleteSelected']}</button>{/if}
      <button type="button" class="button button-secondary" disabled={bulkWorking} onclick={() => selectedPaths = []}>{text['files.clearSelection']}</button>
    </div>
  </div>
{/if}

<div class="file-list-controls">
  <div class="file-sort-controls">
    <label for="sort-files">{text['files.sortBy']}</label>
    <select id="sort-files" class="sort-select" bind:value={sortKey}>
      <option value="name">{text['files.sortName']}</option>
      <option value="modifiedAt">{text['files.sortModified']}</option>
      <option value="size">{text['files.sortSize']}</option>
    </select>
    <button type="button" class="sort-direction" aria-label={text['files.direction'].replace('{direction}', sortDirection === 'asc' ? text['files.ascending'] : text['files.descending'])} onclick={() => sortDirection = sortDirection === 'asc' ? 'desc' : 'asc'}>{sortDirection === 'asc' ? '↑' : '↓'}</button>
  </div>
  <div class="file-view-controls" role="group" aria-label={text['files.fileView']}>
    <span>{viewMode === 'list' ? text['files.listView'] : text['files.gridView']}</span>
    {#if viewMode === 'grid' && entries.length}<button type="button" class="select-all-button" onclick={() => selectedPaths = entries.map((entry) => entry.path)}>{text['files.selectAllShort']}</button>{/if}
    <button type="button" aria-label={text['files.listView']} aria-pressed={viewMode === 'list'} aria-keyshortcuts="G" onclick={() => setViewMode('list')}>☰</button>
    <button type="button" aria-label={text['files.gridView']} aria-pressed={viewMode === 'grid'} aria-keyshortcuts="G" onclick={() => setViewMode('grid')}>▦</button>
  </div>
</div>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="file-card" role="application" aria-label={text['files.andFolders']} tabindex="0" ondragenter={handleDragEnter} ondragover={handleDragOver} ondragleave={handleDragLeave} ondrop={handleDrop} onkeydown={handleSelectionKeys}>
  {#if dragActive}<div class="drop-overlay" aria-live="polite"><span aria-hidden="true">↑</span><strong>{text['files.dropUpload']}</strong><small>{text['files.dropHint']}</small></div>{/if}
  {#if viewMode === 'list' && sortedEntries.length}
  <table class="file-table">
    <thead>
      <tr>
        <th scope="col" aria-sort={sortKey === 'name' ? (sortDirection === 'asc' ? 'ascending' : 'descending') : 'none'}><span class="name-heading"><input class="selection-checkbox" type="checkbox" checked={allSelected} onchange={toggleAll} aria-label={text['files.selectVisible']} />{text['files.sortName']}</span></th>
        <th scope="col" class="date-column" aria-sort={sortKey === 'modifiedAt' ? (sortDirection === 'asc' ? 'ascending' : 'descending') : 'none'}>{text['files.sortModified']}</th>
        <th scope="col" class="size-column" aria-sort={sortKey === 'size' ? (sortDirection === 'asc' ? 'ascending' : 'descending') : 'none'}>{text['files.sortSize']}</th>
        <th scope="col"><span class="sr-only">{text['files.actions']}</span></th>
      </tr>
    </thead>
    <tbody>
      {#each sortedEntries as entry (entry.path)}
          <tr>
            <td>
              <div class="file-name-cell">
              <input class="selection-checkbox" type="checkbox" checked={selectedPaths.includes(entry.path)} onchange={(event) => toggleSelection(entry.path, (event.currentTarget as HTMLInputElement).checked)} aria-label={text['files.selectEntry'].replace('{kind}', entry.kind === 'directory' ? text['files.folder'] : text['files.file']).replace('{name}', entry.name)} />
              {#if entry.kind === 'directory'}
                <Link class="file-link" href={directoryHref(entry.path)}>
                  <span class="file-type-icon folder-icon" aria-hidden="true">
                    <svg viewBox="0 0 24 24" fill="none"><path d="M3.5 7.5A2.5 2.5 0 0 1 6 5h4l2 2h6A2.5 2.5 0 0 1 20.5 9.5v7A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5v-9Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>
                  </span>
                  <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{text['files.folder']}</span></span>
                </Link>
              {:else if permissions.canDownload}
                <a class="file-link" href={fileHref(entry.path)} download>
                  <span class="file-type-icon document-icon" aria-hidden="true">
                    <svg viewBox="0 0 24 24" fill="none"><path d="M7 3.75h6.5L19 9.25v10A1.75 1.75 0 0 1 17.25 21h-10A1.75 1.75 0 0 1 5.5 19.25v-13.75A1.75 1.75 0 0 1 7.25 3.75Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M13 4v5.5h5.5M8.5 13h7M8.5 16h7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>
                  </span>
                  <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{extension(entry.name) || text['files.file']}</span></span>
                </a>
              {:else}
                <span class="file-link file-link-disabled" aria-label={text['files.noDownload'].replace('{name}', entry.name)}>
                  <span class="file-type-icon document-icon" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none"><path d="M7 3.75h6.5L19 9.25v10A1.75 1.75 0 0 1 17.25 21h-10A1.75 1.75 0 0 1 5.5 19.25v-13.75A1.75 1.75 0 0 1 7.25 3.75Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M13 4v5.5h5.5M8.5 13h7M8.5 16h7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg></span>
                  <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{extension(entry.name) || text['files.file']}</span></span>
                </span>
              {/if}
              </div>
            </td>
            <td class="date-column file-date">{formatDate(entry.modifiedAt)}</td>
            <td class="size-column file-size">{entry.kind === 'directory' ? '—' : formatBytes(entry.size)}</td>
            <td class="actions-cell">
              <FileActions {entry} {mount} {permissions} {onAction} />
            </td>
          </tr>
      {/each}
    </tbody>
  </table>
  {:else if viewMode === 'grid' && sortedEntries.length}
    <ul class="file-grid" aria-label={text['files.andFolders']}>
      {#each sortedEntries as entry (entry.path)}
        <li class="file-tile">
          <div class="file-tile-top">
            <input class="selection-checkbox tile-selection-checkbox" type="checkbox" checked={selectedPaths.includes(entry.path)} onchange={(event) => toggleSelection(entry.path, (event.currentTarget as HTMLInputElement).checked)} aria-label={text['files.selectEntry'].replace('{kind}', entry.kind === 'directory' ? text['files.folder'] : text['files.file']).replace('{name}', entry.name)} />
            {#if entry.kind === 'directory'}
              <Link class="file-link" href={directoryHref(entry.path)} aria-label={text['files.openFolder'].replace('{name}', entry.name)}>
                <span class="file-type-icon folder-icon" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none"><path d="M3.5 7.5A2.5 2.5 0 0 1 6 5h4l2 2h6A2.5 2.5 0 0 1 20.5 9.5v7A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5v-9Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg></span>
                <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{text['files.folder']}</span></span>
              </Link>
            {:else if permissions.canDownload}
              <a class="file-link" href={fileHref(entry.path)} download>
                <span class="file-type-icon document-icon" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none"><path d="M7 3.75h6.5L19 9.25v10A1.75 1.75 0 0 1 17.25 21h-10A1.75 1.75 0 0 1 5.5 19.25v-13.75A1.75 1.75 0 0 1 7.25 3.75Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M13 4v5.5h5.5M8.5 13h7M8.5 16h7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg></span>
                <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{extension(entry.name) || text['files.file']}</span></span>
              </a>
            {:else}
              <span class="file-link file-link-disabled" aria-label={text['files.noDownload'].replace('{name}', entry.name)}>
                <span class="file-type-icon document-icon" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none"><path d="M7 3.75h6.5L19 9.25v10A1.75 1.75 0 0 1 17.25 21h-10A1.75 1.75 0 0 1 5.5 19.25v-13.75A1.75 1.75 0 0 1 7.25 3.75Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M13 4v5.5h5.5M8.5 13h7M8.5 16h7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg></span>
                <span class="file-name-wrap"><span class="file-name">{entry.name}</span><span class="file-subtitle">{extension(entry.name) || text['files.file']}</span></span>
              </span>
            {/if}
            <FileActions {entry} {mount} {permissions} {onAction} />
          </div>
          <div class="file-tile-meta"><span>{entry.kind === 'directory' ? text['files.folder'] : formatBytes(entry.size)}</span><span>{formatDate(entry.modifiedAt)}</span></div>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="empty-state"><span class="empty-illustration" aria-hidden="true">✦</span><h2>{text['files.empty']}</h2><p>{(permissions.canCreate ?? permissions.canWrite) ? text['files.emptyCanCreate'] : text['files.emptyReadOnly']}</p></div>
  {/if}
</div>
