# Localization
Status: complete
Add maintainable localization for the Svelte interface and locale selection; test and document supported languages.

Implemented typed English and Hebrew message dictionaries, browser language detection, saved locale selection, a reusable header picker, and document `lang`/`dir` updates. Hebrew applies RTL alignment to the file table, action menus, sort controls, and access form. The locale README lists supported languages and explains how to add another locale.

Localized the active file pages, file list, action menu, dialogs, error page, and application header, including accessible labels and status messages. Dates and character counts use the selected locale. A TypeScript key check ensures both locale dictionaries stay complete.

Verification: `npm run check` passed with zero errors/warnings; `npm run build` succeeded with Vite 8.4.1.
