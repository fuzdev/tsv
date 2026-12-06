# important_empty_value_prettier_divergence

A non-custom declaration whose value is empty ahead of `!important` (`a: !important;`, which
Svelte's `parseCss` accepts). tsv prints it as every other declaration, `name: value`, the
colon followed by one space; prettier glues the keyword to the colon when no value stands
between them, with or without a comment after it.

tsv (`input.svelte`):

```css
a: !important;
b: !important /* c */;
c: /* c */ !important;
```

Prettier:

```css
a:!important;
b:!important /* c */;
c: /* c */ !important;
```

Both forms are stable under their own formatter.

## Reason

**Design choice.** CSSOM's "serialize a CSS declaration"
always appends `": "` after the name, whatever the value holds, so the glued `a:!important`
is the one spelling that drops the separator the serializer writes; prettier itself keeps it
when a comment stands in the value (`c`). On a custom property (`--a: !important`) prettier
keeps whatever spacing the source has, as on the bare empty value, and tsv prints one space —
[empty_value_important](../../values/variables/empty_value_important_prettier_divergence/).
tsv keeps the one declaration shape everywhere.

See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values)
("Empty value + `!important`").
