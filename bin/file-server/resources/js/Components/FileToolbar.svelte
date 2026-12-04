<script lang="ts">
  import Breadcrumbs from './Breadcrumbs.svelte';

  type Breadcrumb = { label: string; path: string };
  type Action = 'folder' | 'create-file' | 'upload' | 'shares';
  let { breadcrumbs, itemCount, canCreate, canShare, onAction }: {
    breadcrumbs: Breadcrumb[];
    itemCount: number;
    canCreate: boolean;
    canShare: boolean;
    onAction: (action: Action) => void;
  } = $props();
</script>

<div class="location-toolbar">
  <Breadcrumbs {breadcrumbs} />
  <div class="toolbar-actions">
    {#if canCreate}
      <button type="button" class="button button-secondary" onclick={() => onAction('create-file')}>New file</button>
      <button type="button" class="button button-secondary" onclick={() => onAction('folder')}>
        <span aria-hidden="true">＋</span><span>New folder</span>
      </button>
      <button type="button" class="button button-primary" onclick={() => onAction('upload')}>
        <svg viewBox="0 0 20 20" fill="none" aria-hidden="true"><path d="M10 13V3m0 0L6.5 6.5M10 3l3.5 3.5M4 12v3.5A1.5 1.5 0 0 0 5.5 17h9a1.5 1.5 0 0 0 1.5-1.5V12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
        <span>Upload</span>
      </button>
    {/if}
    {#if canShare}
      <button type="button" class="button button-secondary" onclick={() => onAction('shares')}>Manage links</button>
    {/if}
  </div>
</div>
<div class="results-summary"><span>{itemCount} {itemCount === 1 ? 'item' : 'items'}</span><span class="summary-separator" aria-hidden="true">·</span><span>Files and folders</span></div>
