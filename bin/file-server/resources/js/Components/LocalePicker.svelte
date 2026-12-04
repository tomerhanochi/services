<script lang="ts">
  import { availableLocales, locale, messages, setLocale } from '../i18n';

  const text = $derived(messages[$locale]);

  function change(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value;
    if (availableLocales.includes(value as (typeof availableLocales)[number])) {
      setLocale(value as (typeof availableLocales)[number]);
    }
  }
</script>

<label class="locale-picker">
  <span>{text['locale.label']}</span>
  <select aria-label={text['locale.label']} value={$locale} onchange={change}>
    <option value="en">{text['locale.english']}</option>
    <option value="he">{text['locale.hebrew']}</option>
  </select>
</label>

<style>
  .locale-picker { display: inline-flex; align-items: center; gap: 6px; color: inherit; font-size: 12px; }
  select { border: 1px solid var(--border, #d0d5dd); border-radius: 6px; padding: 5px 7px; color: inherit; background: var(--surface, #fff); font: inherit; }
</style>
