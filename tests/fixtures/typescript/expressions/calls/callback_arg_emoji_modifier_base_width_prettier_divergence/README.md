# callback_arg_emoji_modifier_base_width_prettier_divergence

A **bare** text-default emoji that is also an emoji modifier base (`☝ ⛹ ✌ ✍ 🏋 🏌 🕴 🕵 🖐`)
measures one column in tsv, like every other bare text-default emoji (`⚠`, `❤`, `©`).
Prettier's table of one-column emoji leaves these out, so it measures them at two.

```
tsv       fn(a.method((x) => … x.includes('…valueva☝')));   100 → stays inline
Prettier  fn(⏎  a.method((x) => … x.includes('…valueva☝'))⏎);  101 → breaks
```

The first and third cells (`☝`, and `🕵` outside the BMP) sit at exactly 100 by tsv's measure
and 101 by prettier's, so prettier breaks them; one pad character more (the second cell) and
tsv breaks too. With U+FE0F (`☝️`) or a skin tone (`☝🏽`) the cluster is an emoji sequence
and both formatters measure it at two: the last two cells sit at 100 in both and agree.
Prettier's output is `output_prettier.svelte`; tsv normalizes it back to `input`.

The emoji-sequence widths tsv matches are pinned in the sibling
[callback_arg_emoji_sequence_width](../callback_arg_emoji_sequence_width/).

See [conformance_prettier.md §Width: Bare Emoji Modifier Bases](../../../../../../docs/conformance_prettier.md#width-bare-emoji-modifier-bases).
