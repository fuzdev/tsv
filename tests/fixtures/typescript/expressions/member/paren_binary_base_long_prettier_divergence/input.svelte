<script lang="ts">
	// 100 - the whole expression fits, so nothing breaks
	const a = ((aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || cccccccccccccc).toString();

	// 101 - the parens break onto their own lines; the operand chain stays flat
	const b = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || ccccccccccccccc
	).toString();

	// an arithmetic base takes the same shape
	const c = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbb) / ccccccccccccccccc
	).toString();

	// so does a base mixing `??` with `&&`
	const d = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) ?? ccccccccccccccc
	).toString();

	// the shape does not change with what follows the base - a non-null
	// assertion and an optional access lay out identically
	const e = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || cccccccccccccc
	)!.toString();

	const f = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || cccccccccccccc
	)?.toString();

	// a flat chain has no nested operand to hold together, so every operand breaks
	const g = (
		aaaaaaaaaaaaaaaaaaaaaaaaa &&
		bbbbbbbbbbbbbbbbbbbbbbbbb &&
		ccccccccccccccccc
	).toString();

	// a computed lookup takes the same shape - the parens hang and the index stays welded
	// to the `)`; 100 fits
	const h = ((aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || cccccccccccccccccccccc)[0];

	// 101 - a numeric index never breaks its brackets, so the parens hang
	const i = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || ccccccccccccccccccccccc
	)[0];

	// an optional computed lookup, 100 and 101
	const j = ((aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || cccccccccccccccccccc)?.[0];

	const k = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || ccccccccccccccccccccc
	)?.[0];

	// a long key hangs the parens too, once the base cannot fit before the `[`
	const l = (
		(aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || ccccccccccccccccccccccccccc
	)[keyAaaaaaaaaaaaaaaaaa];

	// while the base fits before the `[`, the brackets break instead (both formatters)
	const m = ((aaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbb) || ccc)[
		keyAaaaaaaaaaaaaaaaaa
	];

	// before a computed lookup a flat chain hangs the parens as well
	const n = (
		aaaaaaaaaaaaaaaaaaaaaaaaa &&
		bbbbbbbbbbbbbbbbbbbbbbbbb &&
		ccccccccccccccccccccccccc
	)[0];

	// and so does a chain whose operands hug an object
	const o = (
		aaaaaaaaaaaaaaaaaaaaaaaaa && { kkkkkkkkkkkk: 1, llllllllllll: 2 } &&
		dddddddddddddd
	)[0];
</script>
