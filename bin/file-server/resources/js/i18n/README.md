# Interface localization

The interface currently supports English (`en`) and Hebrew (`he`). The browser language selects the initial locale (Hebrew for `he-*`, English otherwise); a saved selection takes precedence. The application header includes the locale picker from `Components/LocalePicker.svelte`.

Translation messages live in `messages.ts`. Keep both dictionaries complete: the TypeScript key check catches missing or extra keys. In Svelte components, derive the active dictionary from the `locale` store (`const text = $derived(messages[$locale])`) and use `text['namespace.key']`. Add each new key to every locale. The locale module persists selection under `fileserver-locale` and updates the root document's `lang` and `dir` attributes. Hebrew uses RTL layout rules for the file table, menus, sort controls, and access form.

To add a locale, add its complete message dictionary and language choice to `LocalePicker.svelte`; no runtime package is needed.
