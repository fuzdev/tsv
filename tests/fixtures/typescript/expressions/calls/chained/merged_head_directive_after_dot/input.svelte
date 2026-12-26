<script lang="ts">
	// A block that spells a directive, on the member's line ahead of the call a short head joins:
	// it freezes nothing there, and keeps its line as a plain block does

	// `this`
	this
		/* prettier-ignore */ .a();

	// Short identifier in a statement
	x
		/* prettier-ignore */ .a();

	// Factory name
	Foo
		/* prettier-ignore */ .a();

	// Declarator
	const v = this
		/* prettier-ignore */ .a();

	// Behind another comment
	this
		/* c */ /* prettier-ignore */ .a();
</script>
