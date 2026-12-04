<script lang="ts">
  import { useForm } from '@inertiajs/svelte';

  type Access = { canBrowse: boolean; canDownload: boolean; canCreate: boolean; canRename: boolean; canModify: boolean; canDelete: boolean; canShare: boolean; canExecute: boolean; pathPrefix?: string };
  type Permission = Exclude<keyof Access, 'pathPrefix'>;
  type User = { id: number; issuer: string; subject: string; name: string; email?: string | null; isAdmin: boolean; access: Access };

  let { user }: { user: User } = $props();
  const form = useForm(() => ({ ...user.access, pathPrefix: user.access.pathPrefix ?? '', isAdmin: user.isAdmin }));
  const permissionLabels: Array<[Permission, string, string]> = [
    ['canBrowse', 'Browse', 'View folders and files'],
    ['canDownload', 'Download', 'Download file contents'],
    ['canCreate', 'Create and copy', 'Upload files, create folders and make copies'],
    ['canRename', 'Rename and move', 'Change names; moving items also requires create access'],
    ['canModify', 'Edit text', 'Modify supported text files'],
    ['canDelete', 'Delete', 'Remove files and folders'],
    ['canExecute', 'Run workflows', 'Run configured commands on files; requires download access'],
    ['canShare', 'Share', 'Create public links (requires download access)'],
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
    <span class="user-id-label">User {user.id}</span>
  </div>

  <p class="identity-issuer">{user.issuer} · subject {user.subject}</p>

  <form onsubmit={save}>
    <fieldset class="access-fieldset">
      <legend>Files mount access</legend>
      {#each permissionLabels as [key, label, help]}
        <label class="permission-row">
          <span class="permission-copy"><strong>{label}</strong><small>{help}</small></span>
          <input class="permission-checkbox" type="checkbox" bind:checked={form[key]} disabled={key === 'canShare' && !form.canDownload && !form.canShare} aria-label={`${label} permission for ${user.name}`} />
        </label>
      {/each}
      <label class="scope-field">
        <span><strong>Allowed folder</strong><small>Limit access to a folder inside Files; leave blank for the full mount</small></span>
        <input class="text-field" type="text" bind:value={form.pathPrefix} autocomplete="off" placeholder="Files root" aria-label={`Allowed folder for ${user.name}`} />
      </label>
      <label class="permission-row admin-permission-row">
        <span class="permission-copy"><strong>Administrator</strong><small>Manage access for all users</small></span>
        <input class="permission-checkbox" type="checkbox" bind:checked={form.isAdmin} aria-label={`Administrator access for ${user.name}`} />
      </label>
    </fieldset>

    {#if Object.values(form.errors).some(Boolean)}
      <div class="form-errors" role="alert">{#each Object.values(form.errors).filter(Boolean) as error}<p>{error}</p>{/each}</div>
    {/if}

    <div class="user-card-actions">
      {#if form.recentlySuccessful}<span class="saved-indicator" role="status">Access saved</span>{/if}
      <button class="button button-primary" type="submit" disabled={form.processing}>{form.processing ? 'Saving…' : 'Save access'}</button>
    </div>
  </form>
</article>
