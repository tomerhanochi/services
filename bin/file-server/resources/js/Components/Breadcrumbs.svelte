<script lang="ts">
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);
  import { Link } from '@inertiajs/svelte';

  type Breadcrumb = { label: string; path: string };
  let { breadcrumbs }: { breadcrumbs: Breadcrumb[] } = $props();

  const hrefFor = (routePath: string) => routePath.split('/').map((segment, index) =>
    index === 0 ? '' : encodeURIComponent(segment),
  ).join('/');
</script>

<nav class="breadcrumbs" aria-label={text['dialog.breadcrumb']}>
  {#each breadcrumbs as crumb, index (crumb.path)}
    {#if index > 0}
      <span class="crumb-chevron" aria-hidden="true">
        <svg viewBox="0 0 16 16" fill="none"><path d="m6 3 5 5-5 5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
      </span>
    {/if}
    {#if index === breadcrumbs.length - 1}
      <span class="crumb-current" aria-current="page">{crumb.label}</span>
    {:else}
      <Link href={hrefFor(crumb.path || '/')}>{crumb.label}</Link>
    {/if}
  {/each}
</nav>
