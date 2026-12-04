import { createInertiaApp } from '@inertiajs/svelte';
import { mount, type Component } from 'svelte';
import './i18n';
import './styles.css';

// Apply the saved appearance before Inertia mounts so the page does not flash
// the light palette on a dark-theme visit.
try {
  const savedTheme = localStorage.getItem('fileserver-theme');
  const theme = savedTheme === 'light' || savedTheme === 'dark'
    ? savedTheme
    : window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  document.documentElement.dataset.theme = theme;
} catch {
  document.documentElement.dataset.theme = 'light';
}

const pages = import.meta.glob('./Pages/**/*.svelte', { eager: true });

void createInertiaApp({
  resolve: (name) => {
    const page = pages[`./Pages/${name}.svelte`] as { default: Component } | undefined;
    if (!page) throw new Error(`Unknown Inertia page: ${name}`);
    return page;
  },
  setup({ el, App, props }) {
    if (!el) throw new Error('Inertia root element was not found');
    mount(App, { target: el, props });
  },
});
