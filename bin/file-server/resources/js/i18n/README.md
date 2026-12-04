# Interface localization

The interface currently supports English (`en`) and Hebrew (`he`). The browser language selects the initial locale (Hebrew for `he-*`, English otherwise); a saved selection takes precedence. The locale picker can be placed in the application header using `Components/LocalePicker.svelte`.

Translation messages live in `messages.ts`. Keep both dictionaries complete: the TypeScript key check catches missing or extra keys. Use `t('namespace.key')` in Svelte components and add the same key to every locale. The locale module persists selection under `fileserver-locale` and updates the root document's `lang` and `dir` attributes, including RTL direction for Hebrew.

To add a locale, add its complete message dictionary and language choice to `LocalePicker.svelte`; no runtime package is needed.
