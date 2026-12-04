<script lang="ts">
  import { onMount } from 'svelte';
  type Entry = { name: string; path: string };
  let { entry, onClose }: { entry: Entry; onClose: () => void } = $props();
  let dialogElement: HTMLDialogElement;

  const previewType = $derived.by(() => {
    const extension = entry.name.split('.').pop()?.toLowerCase() ?? '';
    if (['jpg', 'jpeg', 'png', 'gif', 'webp', 'avif'].includes(extension)) return 'image';
    if (['mp3', 'ogg', 'wav', 'm4a'].includes(extension)) return 'audio';
    if (['mp4', 'webm', 'ogv'].includes(extension)) return 'video';
    if (extension === 'pdf') return 'pdf';
    if (['txt', 'md', 'markdown', 'csv', 'json', 'xml', 'yaml', 'yml', 'toml', 'log', 'ini', 'conf'].includes(extension)) return 'text';
    return 'unsupported';
  });
  const source = $derived(`/preview/${entry.path.split('/').map(encodeURIComponent).join('/')}`);
  const captions = $derived(`/preview/${entry.path.replace(/\.[^/.]+$/, '.vtt').split('/').map(encodeURIComponent).join('/')}`);

  onMount(() => {
    dialogElement.showModal();
    return () => dialogElement.close();
  });

  function close() {
    dialogElement.close();
    onClose();
  }
</script>

<dialog class="action-dialog preview-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <div class="dialog-topline">
    <div><p class="eyebrow">Preview</p><h2 class="preview-title">{entry.name}</h2></div>
    <button type="button" class="icon-button dialog-close" aria-label="Close preview" onclick={close}>×</button>
  </div>
  <div class="preview-content">
    {#if previewType === 'image'}
      <img class="preview-image" src={source} alt={entry.name} />
    {:else if previewType === 'audio'}
      <div class="preview-media-card"><span class="preview-media-icon" aria-hidden="true">♫</span><p>{entry.name}</p><audio controls preload="metadata" src={source}>Audio playback is not supported by this browser.</audio></div>
    {:else if previewType === 'video'}
      <video class="preview-video" controls preload="metadata" src={source}>
        <track kind="captions" src={captions} srclang="en" label="Captions (if available)" />
        Video playback is not supported by this browser.
      </video>
    {:else if previewType === 'pdf'}
      <iframe class="preview-frame" src={source} title={`PDF preview: ${entry.name}`} sandbox="" referrerpolicy="no-referrer"></iframe>
    {:else if previewType === 'text'}
      <iframe class="preview-frame text-preview-frame" src={source} title={`Text preview: ${entry.name}`} sandbox="" referrerpolicy="no-referrer"></iframe>
    {:else}
      <div class="preview-unsupported"><span aria-hidden="true">⌁</span><h3>Preview is unavailable</h3><p>This file type can’t be displayed here.</p></div>
    {/if}
  </div>
  <div class="dialog-actions"><button type="button" class="button button-secondary" onclick={close}>Close</button></div>
</dialog>
