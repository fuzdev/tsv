<script lang="ts">
	class A {
		// inline block comment between the decorator and the `...`
		fn1(@dec /* c */ ...a) {}

		// block comment before the decorator
		fn2(/* c */ @dec ...b) {}

		// block comment inside the decorator's own parens
		fn3(@dec(/* c */) ...c) {}

		// block comment between two decorators
		fn4(@dec1 /* c */ @dec2 ...d) {}

		// block comment between `...` and the binding
		fn5(@dec .../* c */ e) {}

		// line comment trailing the decorator
		fn6(
			@dec // c
			...f
		) {}

		// a format-ignore directive before the decorator freezes the whole parameter
		fn7(
			// prettier-ignore
			@dec   ...g
		) {}
	}
</script>
