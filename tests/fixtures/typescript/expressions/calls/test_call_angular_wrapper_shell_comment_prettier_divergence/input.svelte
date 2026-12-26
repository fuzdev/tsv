<script lang="ts">
	// a comment in the grouping parens around a wrapper's name prints ahead of the wrapper, where
	// it is attached to the argument, so the call is no test call and breaks its arguments out
	it(
		'text',
		/* c */ fakeAsync(() => {
			a();
		})
	);
	it(
		'text',
		/** c */ inject([A], (a) => {
			a();
		})
	);
	beforeEach(
		/* c */ fakeAsync(() => {
			a();
		})
	);
	beforeEach(
		// c
		fakeAsync(() => {
			a();
		})
	);
</script>
