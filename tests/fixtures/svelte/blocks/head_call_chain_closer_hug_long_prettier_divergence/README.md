# head_call_chain_closer_hug_long_prettier_divergence

A block head that is a chain of calls, too long for its line, where the clause and the `}`
continue the last line because it opens with a closing delimiter at the tag's indent.

**tsv**: breaks the last call's arguments (`)` ends the head) or the array the chain starts
from (`].concat(d)` ends it), and continues that line with ` as x}` or `}`.

**Prettier**: width-wraps nothing in a block head but a member chain of enough calls, so it
keeps these heads on one line past the print width.

The last three cases are the control. A chain broken one call per line ends one indent in, so
its last line is not at the tag's indent and tsv drops the clause and `}` to a line of their
own, where prettier glues them to the last call. A head under a format-ignore directive is a
verbatim slice whose last line is the author's, so its `}` drops too, wherever that line starts.

## Reason

Print width is a hard limit in a head as everywhere else, and a line that already starts with
a closer is not broken again. The same chain broken by a block-bodied callback breaks in both
formatters, which then agree: [head_call_chain_closer_hug](../head_call_chain_closer_hug/).

See [conformance_prettier_svelte.md](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks) §Svelte: Blocks (Head `}` dangle + closer hug).
