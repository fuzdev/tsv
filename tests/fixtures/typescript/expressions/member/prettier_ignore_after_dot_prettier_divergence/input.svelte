<script lang="ts">
	const v = a.b().k; // prettier-ignore

	const w = a
		.b()
		./* c */ // prettier-ignore
		k.q;

	g(
		a
			.b() // c
			.// prettier-ignore
			k.q
	);

	const x = arr // prettier-ignore
		.k
		.p;

	const y = a /* c */ /* prettier-ignore */.k;
</script>
