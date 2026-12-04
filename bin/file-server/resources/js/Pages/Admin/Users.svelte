<script lang="ts">
  import AppHeader from '../../Components/AppHeader.svelte';
  import UserAccessRow from '../../Components/UserAccessRow.svelte';

  type User = {
    id: number;
    issuer: string;
    subject: string;
    name: string;
    email?: string | null;
    isAdmin: boolean;
    access: { canBrowse: boolean; canDownload: boolean; canCreate: boolean; canRename: boolean; canModify: boolean; canDelete: boolean; canShare: boolean; canExecute: boolean; pathPrefix: string };
  };

  let { users, user }: { users: User[]; user: { name: string; isAdmin: boolean } } = $props();
</script>

<svelte:head>
  <title>User access · Files</title>
  <meta name="description" content="Manage file mount access for signed-in users." />
</svelte:head>

<div class="app-shell">
  <AppHeader {user} />
  <main class="workspace admin-workspace">
    <div class="workspace-heading">
      <div>
        <p class="eyebrow">Administration</p>
        <h1>User access</h1>
        <p class="workspace-description">Control who can browse, download, create, move, edit, delete and share files.</p>
      </div>
      <a class="button button-secondary admin-back-link" href="/">Back to files</a>
    </div>

    <section class="user-access-list" aria-label="User permissions">
      {#if users.length}
        {#each users as managedUser (managedUser.id)}
          <UserAccessRow user={managedUser} />
        {/each}
      {:else}
        <div class="file-card admin-empty-state"><h2>No users yet</h2><p>Users will appear here after they sign in.</p></div>
      {/if}
    </section>
    <footer class="workspace-footer"><span>{users.length} {users.length === 1 ? 'user' : 'users'}</span><span>Access changes take effect on the next request</span></footer>
  </main>
</div>
