<script lang="ts">
	class A {
		// own-line block comment between an own-line decorator and the `...`
		fn1(
			@dec
			.../* c */
			a
		) {}

		// own-line line comment there
		fn2(
			@dec
			...// c
			b
		) {}
	}
</script>
