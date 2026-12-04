<script lang="ts">
  import { Link } from '@inertiajs/svelte';
  import { locale, messages } from '../i18n';

  const text = $derived(messages[$locale]);

  let { error }: { error: { status: number; message: string } } = $props();
</script>

<svelte:head>
  <title>{error.status} · {text['app.name']}</title>
</svelte:head>

<main class="error-page">
  <p class="error-code">{error.status}</p>
  <h1>{text['error.title']}</h1>
  <p class="error-message">{error.message}</p>
  <Link href="/" class="back-link">{text['error.back']}</Link>
</main>

<style>
  .error-page { width: min(100% - 40px, 480px); margin: 18vh auto 0; text-align: center; }
  .error-code { margin: 0 0 12px; color: #315fce; font-size: 14px; font-weight: 700; letter-spacing: .12em; }
  h1 { margin: 0 0 12px; color: #17202e; font-size: 28px; letter-spacing: -.04em; }
  .error-message { margin: 0 0 24px; color: #667085; line-height: 1.6; }
  :global(.back-link) { display: inline-block; padding: 10px 14px; border-radius: 7px; color: #fff; background: #315fce; font-weight: 600; }
  :global(.back-link:focus-visible) { outline: 3px solid #a9c0ff; outline-offset: 3px; }
</style>
