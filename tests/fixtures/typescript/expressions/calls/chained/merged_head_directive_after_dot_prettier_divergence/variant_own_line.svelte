<script lang="ts">
	// A block that spells a directive, behind the `.` of a head the call joins: it freezes nothing
	// there, and the call stays on the head's line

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
