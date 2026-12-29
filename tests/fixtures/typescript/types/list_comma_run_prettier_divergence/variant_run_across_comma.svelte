<script lang="ts">
	// A run that opens on its own line before the comma leads the next item, with what follows
	// the comma
	type C = [A1 /* c3 */, /* c1 */ /* c2 */ B1];
	type D = Foo<A1 /* c3 */, /* c1 */ /* c2 */ B1>;
	type E<A1 /* c3 */, /* c1 */ /* c2 */ B1> = 1;
</script>
