<script lang="ts">
  import { onMount } from 'svelte';

  type Entry = { name: string; path: string; kind: 'directory' | 'file' };
  type Workflow = { id: string; label: string };
  let { entry, workflow, onClose }: { entry: Entry; workflow: Workflow; onClose: (success: boolean) => void } = $props();
  let dialogElement: HTMLDialogElement;
  let running = $state(false);
  let result = $state<boolean | null>(null);
  let exitCode = $state<number | undefined>();
  let error = $state('');
  let controller: AbortController;

  onMount(() => {
    dialogElement.showModal();
    controller = new AbortController();
    return () => {
      controller.abort();
      dialogElement.close();
    };
  });

  function close() {
    if (running) return;
    dialogElement.close();
    onClose(result === true);
  }

  async function run() {
    running = true;
    error = '';
    const csrf = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    try {
      const response = await fetch(`/workflows/${encodeURIComponent(workflow.id)}/run`, {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-CSRF-TOKEN': csrf },
        body: JSON.stringify({ path: entry.path }),
        signal: controller.signal,
      });
      if (!response.ok) throw new Error(`The workflow could not run (${response.status}).`);
      const payload = await response.json() as { success: boolean; exitCode?: number };
      result = payload.success;
      exitCode = payload.exitCode;
    } catch (cause) {
      if (!controller.signal.aborted) error = cause instanceof Error ? cause.message : 'The workflow could not run.';
    } finally {
      running = false;
    }
  }
</script>

<dialog class="action-dialog" bind:this={dialogElement} oncancel={(event) => { event.preventDefault(); close(); }}>
  <div class="dialog-topline">
    <div class="dialog-symbol" aria-hidden="true">⌘</div>
    <button type="button" class="icon-button dialog-close" aria-label="Close workflow dialog" onclick={close} disabled={running}>×</button>
  </div>
  <h2>{result === null ? workflow.label : result ? 'Workflow completed' : 'Workflow failed'}</h2>
  {#if result === null}
    <p class="dialog-description">Run the administrator-configured workflow on {entry.kind} <strong>{entry.name}</strong>? No command text can be entered here.</p>
  {:else if result}
    <p class="dialog-description" role="status">The workflow completed successfully.</p>
  {:else}
    <p class="dialog-description" role="alert">The workflow exited with code {exitCode ?? 'unknown'}.</p>
  {/if}
  {#if error}<p class="form-errors" role="alert">{error}</p>{/if}
  <div class="dialog-actions">
    <button type="button" class="button button-secondary" onclick={close} disabled={running}>{result === null ? 'Cancel' : 'Close'}</button>
    {#if result === null}<button type="button" class="button button-primary" onclick={run} disabled={running}>{running ? 'Running…' : 'Run workflow'}</button>{/if}
  </div>
</dialog>
