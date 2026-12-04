<script lang="ts">
  import { locale, messages } from '../i18n';
  const text = $derived(messages[$locale]);

  type Entry = { name: string; path: string; kind: 'directory' | 'file' };
  type Action = 'preview' | 'download' | 'checksum' | 'edit' | 'rename' | 'move' | 'copy' | 'extract' | 'delete';
  let { entry, mount, permissions, onAction }: {
    entry: Entry;
    mount: string;
    permissions: { canBrowse: boolean; canDownload: boolean; canWrite: boolean; canCreate?: boolean; canRename?: boolean; canModify?: boolean; canDelete?: boolean };
    onAction: (action: Action, entry: Entry) => void;
  } = $props();
  let menuElement: HTMLDetailsElement;

  const fileHref = (path: string) => `/download/${encodeURIComponent(mount)}/${path.split('/').map(encodeURIComponent).join('/')}`;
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
  <summary aria-label={text['files.actionsFor'].replace('{name}', entry.name)}><span aria-hidden="true">•••</span></summary>
  <div class="row-action-menu">
    {#if entry.kind === 'file'}
      {#if permissions.canDownload}<button type="button" onclick={() => perform('preview')}>{text['files.preview']}</button>{/if}
      {#if permissions.canDownload}<a href={fileHref(entry.path)} download onclick={closeMenu}>{text['files.download']}</a>{/if}
      {#if permissions.canDownload}<button type="button" onclick={() => perform('checksum')}>{text['files.checksum']}</button>{/if}
      {#if (permissions.canModify ?? permissions.canWrite) && permissions.canDownload && editable(entry.name)}<button type="button" onclick={() => perform('edit')}>{text['files.editText']}</button>{/if}
      {#if (permissions.canCreate ?? permissions.canWrite) && permissions.canDownload && extractable(entry.name)}<button type="button" onclick={() => perform('extract')}>{text['files.extract']}</button>{/if}
    {/if}
    {#if (permissions.canRename ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('rename')}>{text['files.rename']}</button>
    {/if}
    {#if (permissions.canRename ?? permissions.canWrite) && (permissions.canCreate ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('move')}>{text['files.move']}</button>
    {/if}
    {#if (permissions.canCreate ?? permissions.canWrite)}
      <button type="button" onclick={() => perform('copy')}>{text['files.copy']}</button>
    {/if}
    {#if (permissions.canDelete ?? permissions.canWrite)}
      <button type="button" class="danger-action" onclick={() => perform('delete')}>{text['common.delete']}</button>
    {/if}
  </div>
</details>
