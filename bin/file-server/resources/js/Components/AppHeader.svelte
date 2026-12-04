<script lang="ts">
  import { Link } from '@inertiajs/svelte';
  import { onMount } from 'svelte';

  let { user, query = '', onSearch }: {
    user?: { name: string; isAdmin?: boolean } | null;
    query?: string;
    onSearch?: (query: string) => void;
  } = $props();

  let value = $state('');
  let theme = $state<'light' | 'dark'>('light');
  let showShortcuts = $state(false);
  let shortcutsDialog = $state<HTMLDialogElement | null>(null);
  $effect(() => { value = query; });
  $effect(() => {
    if (showShortcuts && shortcutsDialog && !shortcutsDialog.open) shortcutsDialog.showModal();
    if (!showShortcuts && shortcutsDialog?.open) shortcutsDialog.close();
  });

  onMount(() => {
    theme = document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
    function focusSearch(event: KeyboardEvent) {
      const target = event.target;
      const editing = target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
      if (editing) return;
      if (onSearch && event.key === '/' && !event.metaKey && !event.ctrlKey && !event.altKey) {
        event.preventDefault();
        document.querySelector<HTMLInputElement>('.global-search input')?.focus();
      } else if (onSearch && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        document.querySelector<HTMLInputElement>('.global-search input')?.focus();
      } else if (event.key === '?' && !event.metaKey && !event.ctrlKey && !event.altKey) {
        event.preventDefault();
        showShortcuts = !showShortcuts;
      }
    }
    window.addEventListener('keydown', focusSearch);
    return () => window.removeEventListener('keydown', focusSearch);
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    onSearch?.(value.trim());
  }

  function toggleTheme() {
    theme = theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem('fileserver-theme', theme); } catch { /* Keep this session's choice when storage is unavailable. */ }
  }
</script>

<header class="app-header">
  <a class="brand" href="/" aria-label="Files home">
    <span class="brand-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="none"><path d="M4 6.5A2.5 2.5 0 0 1 6.5 4H10l2 2h5.5A2.5 2.5 0 0 1 20 8.5v8a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 4 16.5v-10Z" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M4.5 9h15" stroke="currentColor" stroke-width="1.8"/></svg>
    </span>
    <span class="brand-word">Files</span>
  </a>

  {#if onSearch}
    <form class="global-search" role="search" onsubmit={submit}>
      <svg viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.8" stroke="currentColor" stroke-width="1.8"/><path d="m16 16 4 4" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>
      <input aria-label="Search files and folders" aria-keyshortcuts="/ Control+K Meta+K" title="Search files and folders (press / or Ctrl+K)" placeholder="Search files and folders" bind:value />
      {#if value}
        <button type="button" class="search-clear" aria-label="Clear search" onclick={() => { value = ''; onSearch?.(''); }}>×</button>
      {/if}
      <kbd>↵</kbd>
    </form>
  {:else}
    <div class="header-spacer"></div>
  {/if}

  <div class="header-account">
    <button type="button" class="header-tool" aria-label={`Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`} aria-pressed={theme === 'dark'} onclick={toggleTheme}>{theme === 'dark' ? '☀' : '☾'}</button>
    <button type="button" class="header-tool" aria-label="Keyboard shortcuts" aria-keyshortcuts="?" onclick={() => showShortcuts = true}>?</button>
    {#if user}
      <span class="avatar" aria-hidden="true">{user.name.trim().charAt(0).toUpperCase() || 'U'}</span>
      <span class="header-user">{user.name}</span>
      {#if user.isAdmin}<a class="admin-link" href="/admin/users">Admin</a>{/if}
      <Link href="/logout" method="post" as="button" class="sign-out">Sign out</Link>
    {:else}
      <a class="sign-in" href="/login">Sign in</a>
    {/if}
  </div>
</header>

{#if showShortcuts}
  <div class="shortcut-backdrop" role="presentation" onclick={(event) => { if (event.target === event.currentTarget) showShortcuts = false; }}>
    <dialog class="shortcut-panel" bind:this={shortcutsDialog} aria-labelledby="shortcut-title" onclose={() => showShortcuts = false} oncancel={() => showShortcuts = false}>
      <div class="dialog-topline"><span class="eyebrow">Quick reference</span><button class="icon-button" type="button" aria-label="Close keyboard shortcuts" onclick={() => showShortcuts = false}>×</button></div>
      <h2 id="shortcut-title">Keyboard shortcuts</h2>
      <dl class="shortcut-list">
        <div><dt><kbd>/</kbd> or <kbd>Ctrl K</kbd></dt><dd>Focus file search</dd></div>
        <div><dt><kbd>G</kbd></dt><dd>Toggle list and grid view</dd></div>
        <div><dt><kbd>?</kbd></dt><dd>Show this shortcut list</dd></div>
        <div><dt><kbd>Esc</kbd></dt><dd>Clear selection or close a dialog</dd></div>
      </dl>
      <button class="button button-primary" type="button" onclick={() => showShortcuts = false}>Done</button>
    </dialog>
  </div>
{/if}
