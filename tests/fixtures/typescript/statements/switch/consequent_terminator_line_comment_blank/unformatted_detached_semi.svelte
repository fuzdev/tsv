<script lang="ts">
	// a statement whose line comment sits ahead of its `;` keeps the blank line the author left
	// below it, as in any other statement list

	switch (a) {
		case 1:
			type A = 1 // c1
			;

			fn();
		case 2:
			let b = 2 // c2
			;

			fn();
		case 3:
			type C = 3 // c3
			;

			// c4
			fn();
		default:
			type D = 4 // c5
			;

			type E = 5 // c6
			;

			fn();
	}
	function f() {
		switch (a) {
			case 1:
				return b // c7
				;

				fn();
			case 2:
				throw b // c8
				;

				fn();
		}
	}

	// a comment on a line of its own ahead of the `;`
	switch (a) {
		case 1:
			type F = 6
			// c9
			;

			fn();
	}

	// one blank line where the author wrote one on each side of the `;`
	switch (a) {
		case 1:
			type G = 7 // c10

			;

			fn();
		case 2:
			type H = 8
			// c11

			;

			fn();
	}

	// CONTROL: none written, none printed
	switch (a) {
		case 1:
			type I = 9 // c12
			;
			fn();
	}

	// CONTROL: a block's list
	{
		type J = 10 // c13
		;

		fn();
	}
</script>
