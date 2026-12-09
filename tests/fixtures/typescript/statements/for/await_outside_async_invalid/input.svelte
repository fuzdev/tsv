<script lang="ts">
	// `for await` is an `[+Await]` production: an async function, an async arrow,
	// an async method and a module top level take it; the nearest function-like scope
	// decides, so a plain function nested in an async one does not.
	for await (const x of a) {
	}

	async function f() {
		for await (const x of a) {
		}
	}

	const g = async () => {
		for await (const x of a) {
		}
	};

	class C {
		async m() {
			for await (const x of a) {
			}
		}
	}
</script>
