<script lang="ts">
  import Breadcrumbs from './Breadcrumbs.svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  type Breadcrumb = { label: string; path: string };
  type Action = 'folder' | 'create-file' | 'upload';
  let { breadcrumbs, mount, mounts, itemCount, canCreate, onAction }: {
    breadcrumbs: Breadcrumb[];
    mount: { id: string; name: string };
    mounts: string[];
    itemCount: number;
    canCreate: boolean;
    onAction: (action: Action) => void;
  } = $props();
</script>

<div class="location-toolbar">
  <Breadcrumbs {breadcrumbs} />
  <div class="toolbar-actions">
    {#if mounts.length > 1}
      <label class="mount-picker">
        <span class="sr-only">{text['files.mount']}</span>
        <select class="sort-select" aria-label={text['files.mount']} value={mount.id} onchange={(event) => {
          const selected = (event.currentTarget as HTMLSelectElement).value;
          if (selected !== mount.id) window.location.assign(`/m/${encodeURIComponent(selected)}`);
        }}>
          {#each mounts as mountId (mountId)}<option value={mountId}>{mountId}</option>{/each}
        </select>
      </label>
    {/if}
    {#if canCreate}
      <button type="button" class="button button-secondary" onclick={() => onAction('create-file')}>{text['files.newFile']}</button>
      <button type="button" class="button button-secondary" onclick={() => onAction('folder')}>
        <span aria-hidden="true">＋</span><span>{text['files.newFolder']}</span>
      </button>
      <button type="button" class="button button-primary" onclick={() => onAction('upload')}>
        <svg viewBox="0 0 20 20" fill="none" aria-hidden="true"><path d="M10 13V3m0 0L6.5 6.5M10 3l3.5 3.5M4 12v3.5A1.5 1.5 0 0 0 5.5 17h9a1.5 1.5 0 0 0 1.5-1.5V12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
        <span>{text['files.uploadShort']}</span>
      </button>
    {/if}
  </div>
</div>
<div class="results-summary"><span>{itemCount} {itemCount === 1 ? text['files.item'] : text['files.items']}</span><span class="summary-separator" aria-hidden="true">·</span><span>{text['files.andFolders']}</span></div>
