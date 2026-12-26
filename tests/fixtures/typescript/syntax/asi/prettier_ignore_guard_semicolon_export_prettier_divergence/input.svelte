<script lang="ts">
	// a directive below a frozen exported declaration freezes the next statement
	export
		// prettier-ignore
		const a  =  x;
	// prettier-ignore
	[b,   c].map( fn );

	export
		// prettier-ignore
		let d  =  y;

	/* prettier-ignore */
	[b,   c].map( fn );
</script>
