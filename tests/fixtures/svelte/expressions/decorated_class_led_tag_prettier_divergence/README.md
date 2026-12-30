# Decorated-class-led expression tag

An unprefixed `{…}` whose expression prints a decorated class first keeps a pair around the
class: `{(@dec class {}).b}`. In text and in an attribute value Svelte reads `{@` as the start
of a tag such as `{@html}`, so the bare form does not parse.

tsv: `{(⏎\t@dec⏎\tclass {}⏎).b}`
Prettier: `{@dec⏎class {}.b}`, which Svelte, tsv and prettier's own next pass reject

## Reason

◆parser_compat ◆prettier_bug. The pair stands around the class alone and breaks open, the form
a decorated class takes at the start of a statement or an arrow body
([body_leftmost_decorated_class](../../../typescript/expressions/arrow/body_leftmost_decorated_class_prettier_divergence/)).
A prefixed tag (`{@html @dec class {}}`) and a comment ahead of the class
(`{/* c */ @dec class {}}`) already keep the `@` off the brace, and both formatters print the
class bare there.

See
[conformance_prettier_svelte.md §Svelte: Decorated-class-led expression tag](../../../../../docs/conformance_prettier_svelte.md#svelte-decorated-class-led-expression-tag).
