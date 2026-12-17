<script lang="ts">
	// an own-line directive before a lookup freezes the member that lookup ends - its
	// object and the lookup - and what follows the member formats as usual
	const a = arr
	// prettier-ignore
	[  k  ].p;

	const b = arr
	/* prettier-ignore */
	[  k  ][j];

	const c = obj
	// prettier-ignore
	.  k!.p;

	const d = obj
	// prettier-ignore
	?.[  k  ].p;

	// a frozen member deeper in the chain
	const e = x.y().z
	// prettier-ignore
	[  k  ].p.q;

	// on a parenthesized object, and past the links a chain walks without recursing
	const h = (arr)
	// prettier-ignore
	[  k  ].p;

	const i = arr
	// prettier-ignore
	[  k  ].a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r;

	// a comment in the object's stripped parens is the slice's, printed once
	const j = (// c
	arr)
	// prettier-ignore
	[  k  ].p;

	const l = typeof (// c
	arr)
	// prettier-ignore
	[  k  ].p;

	// the value breaks after the `=` once the object's line is too long
	const aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	// prettier-ignore
	[  k  ].p;

	g(arr
	// prettier-ignore
	[  k  ].p);

	// a test call's callee freezes the same member
	describe
	// prettier-ignore
	.  only('x', () => {
		x();
	});

	function f() {
		return (
			arr
		// prettier-ignore
		[  k  ].p
		);
	}
</script>

<p>
	{arr
	// prettier-ignore
	[  k  ].p}
</p>
