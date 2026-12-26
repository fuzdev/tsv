<script lang="ts">
	// A directive behind a computed lookup's `?.` freezes nothing: the token ahead of it on its
	// line leaves it inert, and it prints where it stays that way.

	// it trails the object while the object's line is open
	const a = arr
	?.// prettier-ignore
	[k];
	const b = arr?./* prettier-ignore */ [k];

	// a `//` ended that line, so it stays behind the `?.`
	const c = arr // c
	?. // prettier-ignore
	[  k  ];
	const d = arr.b() // c
	?. // format-ignore
	[  k  ]();
	g(arr.b() // c
	?. // prettier-ignore
	[  k  ].q);
	const e = arr // c
	?. /* prettier-ignore */ [  k  ];
	const f = arr // c
	?. /* prettier-ignore */ [  'k'  ]();
	const s = arr // c
	?. /* prettier-ignore */
	[  k  ];

	// as a comment on a line of its own did
	const h = arr
	/* c */
	?. // prettier-ignore
	[  k  ];
	const i = arr
	/* c */
	?. /* prettier-ignore */ [  k  ]();

	// ahead of a `!`, and behind an object whose stripped parens held the `//`
	const q = arr.b() // c
	?. // prettier-ignore
	[  k  ]!;
	const r = (arr // c
	)?. // prettier-ignore
	[  k  ];

	// a comment written beside it stays beside it
	const j = arr // c
	?. /* d */ // prettier-ignore
	[  k  ];
	const l = arr // c
	?. // prettier-ignore
	/* d */ [  k  ];

	// a block directive on the lookup's own line leads it, behind a `//` too
	const m = arr?.
	/* prettier-ignore */ [  k  ];
	const n = arr?. // c
	/* prettier-ignore */ [  k  ];
	const o = arr?.
	/* prettier-ignore */ [  0  ]();
	const p = arr?.
	/* prettier-ignore */ [  'k'  ].q;
</script>
