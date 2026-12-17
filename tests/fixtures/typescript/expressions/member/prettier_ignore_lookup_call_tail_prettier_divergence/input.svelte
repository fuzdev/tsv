<script lang="ts">
	// the directive freezes the member its lookup ends wherever a call follows the
	// member, where prettier formats it
	const a = arr
	// prettier-ignore
	[  k  ](1);

	const b = arr
	// prettier-ignore
	[  k  ].p();

	a.b().c()
	// prettier-ignore
	.  k.p.q();
</script>
