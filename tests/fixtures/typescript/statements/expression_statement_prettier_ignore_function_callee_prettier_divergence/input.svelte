<script lang="ts">
	// a frozen statement that opens on `function` keeps the pair around it
	(
		// prettier-ignore
		function  () {}()
	);

	(
		// prettier-ignore
		function  () {}`t`
	);

	(
		// prettier-ignore
		function  () {}() + 1
	);

	(
		// prettier-ignore
		function  () {}.a
	);

	// a pair inside the frozen text already guards the keyword
	// prettier-ignore
	(function  () {})();
</script>
