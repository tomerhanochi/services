import { writable } from 'svelte/store';
import { messages, type Locale } from './messages';
export { messages } from './messages';
export type { Locale, MessageKey } from './messages';

const storageKey = 'fileserver-locale';
const supportedLocales = Object.keys(messages) as Locale[];

function initialLocale(): Locale {
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved && supportedLocales.includes(saved as Locale)) return saved as Locale;
  } catch {
    // Storage can be unavailable in private browsing or hardened environments.
  }

  const language = typeof navigator === 'undefined' ? '' : navigator.language.toLowerCase();
  return language.startsWith('he') ? 'he' : 'en';
}

const currentLocale = writable<Locale>(initialLocale());

currentLocale.subscribe((value) => {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = value;
  document.documentElement.dir = value === 'he' ? 'rtl' : 'ltr';
});

export const locale = { subscribe: currentLocale.subscribe };
export const availableLocales = supportedLocales;

export function setLocale(value: Locale): void {
  currentLocale.set(value);
  try {
    localStorage.setItem(storageKey, value);
  } catch {
    // The selected locale remains active for this session.
  }
}
