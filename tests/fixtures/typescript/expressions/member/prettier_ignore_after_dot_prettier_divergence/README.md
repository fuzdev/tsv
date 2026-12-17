# prettier_ignore_after_dot_prettier_divergence

A `prettier-ignore` written after a member link's `.` (`.// prettier-ignore⏎k`): a token precedes it on
its line, so the directive is inert — it freezes nothing.

tsv: keeps it inert. Where it can trail what precedes the gap, it does (`arr // prettier-ignore⏎.k`),
also behind a block printed on that line (`a /* c */ /* prettier-ignore */.k`); where a `//` or a
comment printed on a line of its own ends that line, it stays behind the `.` where the author put it
(`.b() // c⏎.// prettier-ignore⏎k.q`). A comment between the `.` and the directive
stays with it, in order.
Prettier: moves it onto a line of its own ahead of the lookup, or behind the object, and the
remaining layout moves over more than one pass.

| Case                                    | tsv                                    | Prettier                                  |
| --------------------------------------- | -------------------------------------- | ----------------------------------------- |
| `a.b()⏎.// prettier-ignore⏎k`            | `a.b().k; // prettier-ignore`          | `a.b() // prettier-ignore⏎.k`             |
| `a.b()⏎./* c */ // prettier-ignore⏎k.q`  | `./* c */ // prettier-ignore⏎k.q` kept | `.b() /* c */ // prettier-ignore⏎.k.q`    |
| `a.b() // c⏎.// prettier-ignore⏎k.q`     | `.// prettier-ignore⏎k.q` kept         | `// prettier-ignore⏎.k.q`, own line       |
| `arr⏎.// prettier-ignore⏎k.p`            | `arr // prettier-ignore⏎.k⏎.p`          | `arr // prettier-ignore⏎.k.p`             |
| `a⏎/* c */⏎./* prettier-ignore */ k`     | `a /* c */ /* prettier-ignore */.k`    | `/* c */⏎a./* prettier-ignore */ k`       |

## Reason

Comment preservation. Printed alone on a line of its own, the directive would be honored on the next
pass and freeze the member the source left free, so the first pass's output would not be a fixed point.
Behind the `.` it stays where the author wrote it and as inert as the author wrote it.

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
