<script lang="ts">
	// a wrapper's own type arguments break on width - 100 stays flat
	beforeEach(
		fakeAsync<AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA, B>(() => {
			a();
		})
	);

	// 101 - the type-argument list breaks
	beforeEach(
		fakeAsync<AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA, B>(() => {
			a();
		})
	);
</script>
