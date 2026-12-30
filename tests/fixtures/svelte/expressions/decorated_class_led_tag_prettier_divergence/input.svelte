<script lang="ts">
	import { dec } from './a.js';
</script>

<!-- a tag whose expression prints a decorated class first keeps a pair around the class -->
<div>
	{(
		@dec
		class {}
	).b}
</div>

<div>
	{(
		@dec
		class {}
	)}
</div>

<div>
	{(
		@dec
		class {}
	)
		? c
		: d}
</div>

<!-- so does an attribute value -->
<div
	title={(
		@dec
		class {}
	).b}
></div>

<!-- so does a directive's value -->
<div
	on:click={
		(
			@dec
			class {}
		).b
	}
></div>

<input
	bind:value={
		(
			@dec
			class {}
		).b
	}
/>

<!-- a prefixed tag is no such position, and neither is one a comment opens -->
<div>
	{@html @dec
	class {}.b}
</div>

<div>
	{/* c */ @dec
	class {}.b}
</div>
