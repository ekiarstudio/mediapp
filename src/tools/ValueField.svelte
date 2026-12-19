<script lang="ts">
  // A value typed as text: a time or a number. It is taken when the field is
  // left or Enter is pressed; text that is not a value is said and put back.
  import { translate, type Language } from '../i18n/index.ts';

  type Props = {
    id: string;
    label: string;
    language: Language;
    /** The value as text; empty when there is none. */
    text: string;
    /** Reads the typed text: a value, or null when it is not one. */
    parse: (text: string) => number | null;
    least?: number;
    most?: number;
    /** Given null when the field is left empty, if `optional`. */
    onvalue: (value: number | null) => void;
    optional?: boolean;
    placeholder?: string;
  };
  let {
    id,
    label,
    language,
    text,
    parse,
    least = 0,
    most = Infinity,
    onvalue,
    optional = false,
    placeholder,
  }: Props = $props();

  let wrong = $state(false);

  function take(input: HTMLInputElement) {
    const typed = input.value.trim();
    if (typed === text) {
      wrong = false;
      return;
    }
    const value = typed === '' && optional ? null : parse(typed);
    wrong = value === null && !(typed === '' && optional);
    if (!wrong) onvalue(value === null ? null : Math.min(Math.max(value, least), most));
    // What is kept is shown, also when it was limited or refused.
    queueMicrotask(() => (input.value = text));
  }
</script>

<div class="field-box">
  <label for={id}>{label}</label>
  <input
    {id}
    type="text"
    inputmode="decimal"
    autocomplete="off"
    spellcheck="false"
    class="text-field"
    value={text}
    {placeholder}
    aria-invalid={wrong ? 'true' : undefined}
    aria-describedby={wrong ? `${id}-wrong` : undefined}
    onchange={(event) => take(event.currentTarget)}
    onkeydown={(event) => {
      if (event.key === 'Enter') take(event.currentTarget);
    }}
  />
  {#if wrong}<span class="wrong" id={`${id}-wrong`} role="alert">{translate(language, 'tools.wrongValue')}</span>{/if}
</div>

<style>
  .field-box {
    display: flex;
    flex-direction: column;
    flex: 1 1 var(--field-min);
    gap: var(--space-1);
    min-width: 0;
  }

  label {
    font-size: var(--text-sm);
    color: var(--colour-text-muted);
  }

  .wrong {
    font-size: var(--text-sm);
    color: var(--colour-failed);
  }
</style>
