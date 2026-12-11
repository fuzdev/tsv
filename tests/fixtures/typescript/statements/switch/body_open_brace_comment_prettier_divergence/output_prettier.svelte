<script lang="ts">
	// a `//` on the body's `{` line stays there, as at every block body, and a
	// directive there is inert in either spelling — the first case formats normally
	switch (
		x // c
	) {
		case 1:
			a();
	}
	switch (
		x // prettier-ignore
	) {
		case 1:
			a();
	}
	switch (x /* prettier-ignore */) {
		case 1:
			a();
	}
</script>
