# prettier_ignore_lookup_call_tail_prettier_divergence

An own-line `prettier-ignore` before a member's identifier lookup, in a chain that holds a call.

tsv: freezes the member the lookup ends (`arr⏎// prettier-ignore⏎[  k  ]`) and formats what follows
it, the same freeze it gives the member whatever follows
Prettier: reformats the lookup, and moves the directive off its line where a member call follows

| Case                                     | tsv                | Prettier                                      |
| ---------------------------------------- | ------------------ | --------------------------------------------- |
| `arr⏎// prettier-ignore⏎[  k  ](1)`       | `[  k  ](1)` kept  | `[k](1)`, directive kept on its line          |
| `arr⏎// prettier-ignore⏎[  k  ].p()`      | `[  k  ].p()` kept | `arr[k] // prettier-ignore⏎.p()` (two passes) |
| `a.b().c()⏎// prettier-ignore⏎.  k.p.q()` | `.  k.p.q()` kept  | `.k.p.q()`, the chain broken                  |

## Reason

Design choice. The directive sits alone on its line in the member's object→lookup gap, and that
placement is what honors it everywhere else: for an identifier key or a dot name, prettier freezes
the same member when nothing, a member access, a computed lookup, a `!` or a template tag follows
it, and when the call is a test call (`describe⏎// prettier-ignore⏎.  only('x', …)`), whose callee
its test-call printer prints (`member/prettier_ignore_lookup_tail/`). It stops honoring it only
because any other call puts the chain through its member-chain printer, which prints each lookup
itself and never asks about the directive — a consequence of which printer runs, not a rule about
calls.

tsv gives the gap one answer: the frozen member is the chain's base, printed verbatim, and the
links after it — calls included — format as they would after any base.

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
