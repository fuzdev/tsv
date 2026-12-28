<script lang="ts">
	// A call of `unique`, then an arrow
	switch (a) {
		case b:
			unique(c);
			(d) => e;
	}

	// A call, a `break`, and an arrow in the next clause
	switch (a) {
		case b:
			keyof(c);
			break;
		case d:
			(e) => f;
	}

	// A name, then an arrow
	switch (a) {
		case b:
			c;
			(d) => e;
	}

	// An arrow as the next clause's test
	switch (a) {
		case b:
		case (c) => d:
			e;
	}

	// A sequence as the test
	switch (a) {
		case (b, c):
		case (d) => e:
			f;
	}

	// Async arrow
	switch (a) {
		case b:
			async (c) => d;
	}

	// An arrow as a statement keyword's operand
	switch (a) {
		case b:
			throw (c) => d;
	}

	// A variable without an initializer
	switch (a) {
		case b:
			var c;
			(d) => e;
	}

	// An assertion to a function type
	switch (a) {
		case b:
			c as (d) => e;
	}

	// An annotated arrow as the test
	switch (a) {
		case (b): C => d:
			e;
	}

	// A statement, then an arrow whose parameter is `is`
	switch (a) {
		case b:
			unique(c);
			(is) => d;
	}

	// A name, a statement `is`, and an arrow
	switch (a) {
		case b:
			c;
			is;
			(d) => e;
	}

	// `is` as the statement
	switch (a) {
		case b:
			is;
			(d) => e;
	}

	// `abstract` as the statement
	switch (a) {
		case b:
			abstract;
			(d) => e;
	}

	// A property named `is`
	switch (a) {
		case b:
			c.is;
			(d) => e;
	}

	// A property named as a type operator is
	switch (a) {
		case b:
			c.keyof;
			(d) => e;
	}

	// A method named as a type operator is
	switch (a) {
		case b:
			c.typeof(d);
			(e) => f;
	}
</script>
