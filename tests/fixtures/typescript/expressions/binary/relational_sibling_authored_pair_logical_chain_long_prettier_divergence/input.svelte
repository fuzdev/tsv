<script lang="ts">
	// At 100 columns the pair and the list stay on one line
	fn(a && (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && c < d), e > (f, g));
	// At 101 columns the list breaks, one element a line, and the pair stays
	fn(
		a && (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && c < d),
		e > (f, g)
	);
	// An element too wide for a line breaks ahead of the pair
	fn(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
			(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && c < d),
		e > (f, g)
	);
	// A pair too wide for a line breaks inside
	fn(
		a &&
			(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb &&
				cccccccccccccccccccccccccccccc < dddddddddddddddddddddddddddddd),
		e > (f, g)
	);
</script>
