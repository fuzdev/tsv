<script lang="ts">
	// At 100 the lookup stays on one line.
	fn(function () {
		return aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc.ddddddddddddddd;
	});

	// At 101 only the last lookup moves to its own line.
	fn(function () {
		return aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc
			.dddddddddddddddd;
	});

	// An arrow callback.
	fn(() => {
		return aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc
			.dddddddddddddddd;
	});

	// Under `typeof`.
	fn(function () {
		return typeof aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc
			.ddddddddd;
	});

	// Control: a function declaration.
	function f() {
		return aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc
			.dddddddddddddddd;
	}
</script>
