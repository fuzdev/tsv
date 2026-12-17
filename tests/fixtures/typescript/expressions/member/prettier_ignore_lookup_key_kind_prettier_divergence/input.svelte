<script lang="ts">
	// the directive freezes the member whatever its key, where prettier hands it to the key
	const a = arr
	// prettier-ignore
	[  0  ].p;

	const b = arr
	// prettier-ignore
	[  'k'  ].p;

	class A {
		#p = 1;

		m() {
			return (
				this
		// prettier-ignore
		.#p.q
			);
		}
	}
</script>
