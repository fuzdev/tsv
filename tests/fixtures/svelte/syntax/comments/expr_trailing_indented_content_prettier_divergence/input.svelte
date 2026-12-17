<!-- a leading line comment breaks the head and indents its continuation; the trailing
	comment's own break is dedented, so the closing `}` still lands at the tag's own column -->
{#if // c1
	cond // c2
}
	text
{/if}

<!-- the control: no leading comment, so nothing indents the content — the same `}` column,
	reached without a dedent -->
{#if cond // c2
}
	text
{/if}

<!-- the same closer rule one level in, on a second block kind -->
{#if cond}
	{#key // c1
		expr // c2
	}
		text
	{/key}
{/if}

<!-- the break-after-operator layout indents a `{@const}` init the same way; its `}` lands at
	the tag's own column, not the init's -->
{#each items as item}
	{@const a =
		item && cond // c
	}
{/each}

<!-- the fluid layout of a `{@const}` init breaks after the `=` once the line up to a hugged
	object's `{` overflows; the trailing comment rides the object's last line and the `}` still
	lands at the tag's own column -->
{#each items as item}
	{@const a =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? {
			b: item.b
		} // c
	}
{/each}

<!-- the fluid layout's control: the hugged head fits, nothing breaks after the `=`, same
	`}` column -->
{#each items as item}
	{@const a = item.a ?? {
		b: item.b
	} // c
	}
{/each}

<!-- a prefixed tag hangs its content on the same leading comment, and hugs its `}` when the
	run does not end in a line comment -->
{@html // c1
	expr // c2
}
{@html // c1
	expr
}

<!-- the tag's control: no leading comment, nothing indents the content, same `}` column -->
{@html expr // c2
}
