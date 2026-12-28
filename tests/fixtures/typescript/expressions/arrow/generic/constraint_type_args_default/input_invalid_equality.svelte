<script lang="ts">
	// An equality operator is no default
	const fn = <T extends A<B>== C>(a: T) => a;
</script>
