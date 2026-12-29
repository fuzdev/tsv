<!-- comment1 -->
<script lang="ts">
	let a: number = 1;
</script>

<!-- comment2 -->
<script module lang="js">
	const b = 2;
</script>

<div>{a as number}</div>

<div>{b}</div>

<style>
	div {
		color: red;
	}
</style>
