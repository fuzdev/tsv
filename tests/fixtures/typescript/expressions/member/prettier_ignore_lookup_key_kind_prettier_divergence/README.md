# prettier_ignore_lookup_key_kind_prettier_divergence

An own-line `prettier-ignore` before a member's lookup whose key is not an identifier name: a
numeric key, a string key, a private name.

tsv: freezes the member the lookup ends, whatever its key — the same freeze an identifier key gets
Prettier: attaches the directive to the key instead, and moves it

| Case                                    | tsv                  | Prettier                                                  |
| --------------------------------------- | -------------------- | --------------------------------------------------------- |
| `arr⏎// prettier-ignore⏎[  0  ].p`       | `[  0  ].p` kept     | `arr // prettier-ignore⏎[0].p` (two passes), inert        |
| `arr⏎// prettier-ignore⏎[  'k'  ].p`     | `[  'k'  ].p` kept   | `arr[⏎// prettier-ignore⏎'k'⏎].p`, freezing the key alone |
| `this⏎// prettier-ignore⏎.#p.q`          | `.#p.q` kept         | `this // prettier-ignore⏎.#p.q` (two passes), inert       |

## Reason

Comment preservation. Prettier honors a directive in this gap only when it can attach it to the
member, which its comment handling does for an identifier key or a dot name alone. Any other key
takes the comment as its own: a numeric literal's and a private name's move onto the object's line,
where the directive no longer stands alone and freezes nothing; any other key's move inside the
brackets onto the key's line, freezing the key but not the member.

tsv reads the gap the same whatever the key: the directive keeps the line the author gave it and
freezes the member, as it does before an identifier key.

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
