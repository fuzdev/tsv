# signature_after_empty_member

An empty class member — a `;` standing alone, here after a method's `}` or on a line of its own — is a node to ts-blank-space, and its last byte is `;`: the bodiless member after one blanks plain, as it would after a field ending in `;`. A `;` inside a comment in the gap is no member, so after `p() {} /* ; */` and `r() {} // ;` the blanked overload starts with a `;`, as after any `}`.

## Divergence

Node writes no `;` after a `}`. The same program; tsv follows ts-blank-space's bytes.
