<script lang="ts">
  import { useForm } from '@inertiajs/svelte';
  import { locale, messages, type MessageKey } from '../i18n';
  const text = $derived(messages[$locale] as Record<MessageKey, string>);

  type Access = { canBrowse: boolean; canDownload: boolean; canCreate: boolean; canRename: boolean; canModify: boolean; canDelete: boolean; pathPrefix?: string };
  type Permission = Exclude<keyof Access, 'pathPrefix'>;
  type User = { id: number; issuer: string; subject: string; name: string; email?: string | null; isAdmin: boolean; access: Access };

  let { user }: { user: User } = $props();
  const form = useForm(() => ({ ...user.access, pathPrefix: user.access.pathPrefix ?? '', isAdmin: user.isAdmin }));
  const permissionLabels: Array<[Permission, MessageKey, MessageKey]> = [
    ['canBrowse', 'admin.browse', 'admin.browseHelp'],
    ['canDownload', 'admin.download', 'admin.downloadHelp'],
    ['canCreate', 'admin.createAndCopy', 'admin.createHelp'],
    ['canRename', 'admin.renameMove', 'admin.renameMoveHelp'],
    ['canModify', 'admin.editText', 'admin.editTextHelp'],
    ['canDelete', 'admin.delete', 'admin.deleteHelp'],
  ];

  function save(event: SubmitEvent) {
    event.preventDefault();
    form.post(`/admin/users/${user.id}/access`, { preserveScroll: true });
  }
</script>

<article class="user-access-card">
  <div class="user-card-heading">
    <div class="user-identity">
      <span class="user-card-avatar" aria-hidden="true">{user.name.trim().charAt(0).toUpperCase() || 'U'}</span>
      <div>
        <h2>{user.name}</h2>
        <p>{user.email || user.subject}</p>
      </div>
    </div>
    <span class="user-id-label">{text['admin.userId'].replace('{id}', String(user.id))}</span>
  </div>

  <p class="identity-issuer">{user.issuer} · subject {user.subject}</p>

  <form onsubmit={save}>
    <fieldset class="access-fieldset">
      <legend>{text['admin.mountAccess']}</legend>
      {#each permissionLabels as [key, label, help]}
        <label class="permission-row">
          <span class="permission-copy"><strong>{text[label]}</strong><small>{text[help]}</small></span>
          <input class="permission-checkbox" type="checkbox" bind:checked={form[key]} aria-label={`${label} permission for ${user.name}`} />
        </label>
      {/each}
      <label class="scope-field">
        <span><strong>{text['admin.allowedFolder']}</strong><small>{text['admin.allowedFolderHelp']}</small></span>
        <input class="text-field" type="text" bind:value={form.pathPrefix} autocomplete="off" placeholder={text['dialog.filesRoot']} aria-label={text['admin.allowedFolderFor'].replace('{name}', user.name)} />
      </label>
      <label class="permission-row admin-permission-row">
        <span class="permission-copy"><strong>{text['admin.administrator']}</strong><small>{text['admin.manageAccess']}</small></span>
        <input class="permission-checkbox" type="checkbox" bind:checked={form.isAdmin} aria-label={`${text['admin.administrator']} · ${user.name}`} />
      </label>
    </fieldset>

    {#if Object.values(form.errors).some(Boolean)}
      <div class="form-errors" role="alert">{#each Object.values(form.errors).filter(Boolean) as error}<p>{error}</p>{/each}</div>
    {/if}

    <div class="user-card-actions">
      {#if form.recentlySuccessful}<span class="saved-indicator" role="status">{text['admin.accessSaved']}</span>{/if}
      <button class="button button-primary" type="submit" disabled={form.processing}>{form.processing ? text['admin.saving'] : text['admin.saveAccess']}</button>
    </div>
  </form>
</article>
