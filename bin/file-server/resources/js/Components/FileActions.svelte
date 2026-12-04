<script lang="ts">
  type Entry = { name: string; path: string; kind: 'directory' | 'file' };
  type Workflow = { id: string; label: string };
  type Action = 'preview' | 'download' | 'checksum' | 'edit' | 'rename' | 'move' | 'copy' | 'extract' | 'share' | 'delete';
  let { entry, permissions, workflows = [], onAction, onWorkflow }: {
    entry: Entry;
    permissions: { canBrowse: boolean; canDownload: boolean; canWrite: boolean; canCreate?: boolean; canRename?: boolean; canModify?: boolean; canDelete?: boolean; canExecute?: boolean; canShare: boolean };
    workflows?: Workflow[];
    onAction: (action: Action, entry: Entry) => void;
    onWorkflow: (workflow: Workflow, entry: Entry) => void;
  } = $props();
  let menuElement: HTMLDetailsElement;

  const fileHref = (path: string) => `/download/${path.split('/').map(encodeURIComponent).join('/')}`;
  const editable = (name: string) => /\.(txt|md|markdown|json|csv|xml|yaml|yml|toml|log|ini|conf|sh|rs|py|js|ts|css|html)$/i.test(name);
  const extractable = (name: string) => /\.(tar|zip)$/i.test(name);

  function closeMenu() {
    menuElement.open = false;
  }
  function perform(action: Action) {
    closeMenu();
    onAction(action, entry);
  }
</script>

<details class="row-actions" bind:this={menuElement}>
  <summary aria-label={`Actions for ${entry.name}`}><span aria-hidden="true">•••</span></summary>
  <div class="row-action-menu">
    {#if entry.kind === 'file'}
      {#if permissions.canDownload}<button type="button" onclick={() => perform('preview')}>Preview</button>{/if}
      {#if permissions.canDownload}<a href={fileHref(entry.path)} download onclick={closeMenu}>Download</a>{/if}
      {#if permissions.canDownload}<button type="button" onclick={() => perform('checksum')}>Show SHA-256 checksum</button>{/if}
      {#if (permissions.canModify ?? permissions.canWrite) && permissions.canDownload && editable(entry.name)}<button type="button" onclick={() => perform('edit')}>Edit text</button>{/if}
      {#if (permissions.canCreate ?? permissions.canWrite) && permissions.canDownload && extractable(entry.name)}<button type="button" onclick={() => perform('extract')}>Extract archive</button>{/if}
    {/if}
    {#if permissions.canShare && permissions.canDownload && entry.kind === 'file'}<button type="button" onclick={() => perform('share')}>Create share link</button>{/if}
    {#if permissions.canExecute && permissions.canDownload && entry.kind === 'file' && workflows.length}
      <div class="row-action-divider" role="separator"></div>
      {#each workflows as workflow (workflow.id)}
        <button type="button" onclick={() => { closeMenu(); onWorkflow(workflow, entry); }}>Run {workflow.label}…</button>
      {/each}
    {/if}
    {#if (permissions.canRename ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('rename')}>Rename</button>
    {/if}
    {#if (permissions.canRename ?? permissions.canWrite) && (permissions.canCreate ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('move')}>Move</button>
    {/if}
    {#if (permissions.canCreate ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('copy')}>Make a copy</button>
    {/if}
    {#if (permissions.canDelete ?? permissions.canWrite)}
      <button type="button" class="danger-action" onclick={() => perform('delete')}>Delete</button>
    {/if}
  </div>
</details>
