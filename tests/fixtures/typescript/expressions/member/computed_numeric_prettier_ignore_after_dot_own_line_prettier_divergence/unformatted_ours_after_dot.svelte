<script lang="ts">
	// A block directive behind the `?.` of a numeric lookup, where no `//` ended the object's
	// line

	// a comment on a line of its own ended it, so the directive stays behind the `?.`
	const a = arr.b()
	/* c */
	?. /* prettier-ignore */ [  0  ];

	// glued to the lookup on a line of its own, it leads the lookup as a plain block does
	const d = arr.b()?.
	/* prettier-ignore */ [  0  ];
	const e = arr.b()?.
	/* prettier-ignore */ [  0  ]!;
	const f = arr.b()?.
	/* prettier-ignore */ [  0  ]();
</script>
