<script module lang="ts">
	fn(  1  );
	const b = {
		x:  1,   y:  2
	};   // prettier-ignore
	export const a  = [1,  2];   // prettier-ignore
</script>

<!-- a directive trailing the body's last statement, and one in a handler's block -->
<div>
	<script>
		fn( a );   // prettier-ignore
	</script>
</div>
<Comp
	prop={() => {
		fn( a );   // prettier-ignore
		fn(  b  );
	}}
/>
