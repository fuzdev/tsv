# prettier_ignore_after_dot_private_prettier_divergence

A `prettier-ignore` written after a member link's `.` before a private name, after a `//` that has
already ended the object's line (`this // c⏎.// prettier-ignore⏎#p.q`). The `.` before it on its line
leaves the directive inert.

tsv: keeps it behind the `.` where the author put it, inert, the `#` glued to the name after it
(`.// prettier-ignore⏎#p`)
Prettier: never reaches a fixed point

## Reason

Comment preservation — the private-name case of
[prettier_ignore_after_dot_prettier_divergence](../prettier_ignore_after_dot_prettier_divergence/):
printed on a line of its own, the directive would be honored on the next pass.

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
