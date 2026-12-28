<!-- object default: comment after the `=` -->
{#each items as { a = 1 }}<div>{a}</div>{/each}

<!-- object default: comment before the `=` (stays on the binding) -->
{#each items as { b = 1 }}<div>{b}</div>{/each}

<!-- object: leading (after {), between properties, and trailing (before }) -->
{#each items as { c, d }}<div>{c} {d}</div>{/each}

<!-- object rename key:value: comment before and after the colon -->
{#each items as { e: f }}<div>{f}</div>{/each}

{#each items as { g: h }}<div>{h}</div>{/each}

<!-- object computed key: comment inside the brackets -->
{#each items as { [k]: v }}<div>{v}</div>{/each}

<!-- object rest: comment between ... and the binding -->
{#each items as { ...rest }}<div>x</div>{/each}

<!-- array: leading (after [), between elements, trailing (before ]) -->
{#each items as [m, n]}<div>{m} {n}</div>{/each}

<!-- array rest -->
{#each items as [...tail]}<div>x</div>{/each}

<!-- nested: comment in an inner object default -->
{#each items as [{ p = 1 }]}<div>{p}</div>{/each}

<!-- default VALUE is an object/array expression: interior comment preserved, kept inline -->
{#each items as { r = { s: 1 } }}<div>{r}</div>{/each}

{#each items as { t = [1] }}<div>{t}</div>{/each}

<!-- comment glued BEFORE an object/array default value -->
{#each items as { u = { v: 1 } }}<div>{u}</div>{/each}

{#each items as { w = [1] }}<div>{w}</div>{/each}

<!-- glued before a nested object/array PATTERN: rename value and array element -->
{#each items as { x: { y } }}<div>{y}</div>{/each}

{#each items as [{ z }]}<div>{z}</div>{/each}

<!-- line comment: it breaks the pattern, laid out like the same pattern in a TypeScript declaration -->
{#each items as { q = 1 }}
	<div>{q}</div>
{/each}

<!-- keyed each: the pattern's comment stays in the pattern, never on the (key) -->
{#each items as { j }, i (j)}<div>{j}{i}</div>{/each}

<!-- an empty pattern holding only a block comment -->
{#each items as { }}<div>x</div>{/each}

{#each items as []}<div>x</div>{/each}

<!-- a blank line never opens the pattern, below a comment or not -->
{#each items as { a, b }}<div>{a} {b}</div>{/each}
