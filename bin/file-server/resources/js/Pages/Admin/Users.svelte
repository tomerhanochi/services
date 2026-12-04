<script lang="ts">
  import AppHeader from '../../Components/AppHeader.svelte';
  import UserAccessRow from '../../Components/UserAccessRow.svelte';
  import { locale, messages } from '../../i18n';

  const text = $derived(messages[$locale]);

  type User = {
    id: number;
    issuer: string;
    subject: string;
    name: string;
    email?: string | null;
    isAdmin: boolean;
    access: { canBrowse: boolean; canDownload: boolean; canCreate: boolean; canRename: boolean; canModify: boolean; canDelete: boolean; pathPrefix: string };
  };

  let { users, user }: { users: User[]; user: { name: string; isAdmin: boolean } } = $props();
</script>

<svelte:head>
  <title>{text['admin.userAccess']} · Files</title>
  <meta name="description" content="Manage file mount access for signed-in users." />
</svelte:head>

<div class="app-shell">
  <AppHeader {user} />
  <main class="workspace admin-workspace">
    <div class="workspace-heading">
      <div>
        <p class="eyebrow">{text['admin.title']}</p>
        <h1>{text['admin.userAccess']}</h1>
        <p class="workspace-description">{text['admin.description']}</p>
      </div>
      <a class="button button-secondary admin-back-link" href="/">{text['admin.back']}</a>
    </div>

    <section class="user-access-list" aria-label={text['admin.permissions']}>
      {#if users.length}
        {#each users as managedUser (managedUser.id)}
          <UserAccessRow user={managedUser} />
        {/each}
      {:else}
        <div class="file-card admin-empty-state"><h2>{text['admin.noUsers']}</h2><p>{text['admin.usersAfterSignIn']}</p></div>
      {/if}
    </section>
    <footer class="workspace-footer"><span>{users.length} {users.length === 1 ? text['admin.user'] : text['admin.usersPlural']}</span><span>{text['admin.nextRequest']}</span></footer>
  </main>
</div>
