<script lang="ts">
	// a block trailing a stripped shell around a chain segment defers past the `;`,
	// as it does around a 2-segment value
	x = y = (a = c /* c1 */);
	x = y = z = (a = c /* c2 */);
</script>
