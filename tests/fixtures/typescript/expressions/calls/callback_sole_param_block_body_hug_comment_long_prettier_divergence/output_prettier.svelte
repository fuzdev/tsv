<script lang="ts">
	// A single-line block comment inside the sole parameter's flat object type rides in the type
	// like a member. At 100 the broken-out argument line holds the flat object type, so the
	// arguments break out and the object type stays flat
	fn(
		lead,
		(a: { b: C; /* c */ d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
			g(a);
		}
	);

	// At 101 it does not, so its break counts as authored: the arrow keeps the hug and the object
	// type expands inside it, the comment kept before its member
	fn(
		lead,
		(a: {
			b: C;
			/* c */ d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// A comment after the `{`, in a `function`: 100, then 101
	fn(
		lead,
		function (a: { /* c */ b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			g(a);
		}
	);

	fn(
		lead,
		function (a: {
			/* c */ b: C;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) {
			g(a);
		}
	);

	// A comment before the `}`, in a generic `function`: 100, then 101
	fn(lead, function <
		T
	>(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE /* c */ }) {
		g(a);
	});

	fn(lead, function <
		T
	>(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE /* c */ }) {
		g(a);
	});

	// A comment between the annotation's `:` and the object type, in a member chain: 100, then 101
	obj
		.a()
		.fn(
			lead,
			(a: /* c */ { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
				g(a);
			}
		);

	obj
		.a()
		.fn(
			lead,
			(a: /* c */ {
				b: C;
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) => {
				g(a);
			}
		);

	// A doc block, in a lone argument: 100, then 101
	fn(
		(a: { /** c */ b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
			g(a);
		}
	);

	fn(
		(a: {
			/** c */ b: C;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// A comment elsewhere in the signature rides along too — between the parameters' `)` and the
	// `=>`: 100, then 101
	fn(
		lead,
		(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) /* c */ => {
			g(a);
		}
	);

	fn(
		lead,
		(a: {
			b: C;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) /* c */ => {
			g(a);
		}
	);

	// … and inside a generic `function`'s type parameters: 100, then 101
	fn(lead, function <
		T /* c */
	>(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
		g(a);
	});

	fn(lead, function <
		T /* c */
	>(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
		g(a);
	});

	// The hug of a generic `function` must hold the line of each member holding a nested type,
	// a comment on that line included: at 100 the hug holds it, at 101 the arguments break out
	fn(lead, function <
		T
	>(a: { /* c */ b: { c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC; e: E }; d: D }) {
		g(a);
	});

	fn(
		lead,
		function <T>(a: {
			/* c */ b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			};
			d: D;
		}) {
			g(a);
		}
	);

	// A comment leading a later member that holds the nested type counts toward its line too: at
	// 100 the hug holds it, at 101 the arguments break out
	fn(lead, function <
		T
	>(a: { d: D; /* c */ b: { c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC; e: E } }) {
		g(a);
	});

	fn(
		lead,
		function <T>(a: {
			d: D;
			/* c */ b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			};
		}) {
			g(a);
		}
	);

	// One leading the member after it prints on that member's line, so it does not count: the
	// nested member's line is 93 columns, 101 with the comment
	fn(lead, function <
		T
	>(a: { b: { c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC; e: E }; /* c */ d: D }) {
		g(a);
	});

	// Under `new` the hug keeps the parameters breakable: at 101 both formatters hug
	new Fn(lead, function (a: {
		b: C;
		/* c */ d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// Controls: a line comment breaks the object type in every printing, and a comment ahead of
	// the parameter declines the parameter's hug — both keep the arguments broken out
	fn(
		lead,
		(a: {
			b: C; // c
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	fn(
		lead,
		(
			/* c */ a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }
		) => {
			g(a);
		}
	);
</script>
