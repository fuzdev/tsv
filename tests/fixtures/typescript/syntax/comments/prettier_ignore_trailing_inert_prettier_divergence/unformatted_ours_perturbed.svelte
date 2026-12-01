<script lang="ts">
	// a member is not a statement - a directive trailing one is inert
	class A {
		a  =  1; // prettier-ignore
		m(  b  ) {  } // prettier-ignore
	}
	enum B {
		C  =  1, // prettier-ignore
		D  =  2 // prettier-ignore
	}
	const a =  1, // prettier-ignore
		b = 2;

	// between two statements on one line it leads the second, glued, and is inert
	fn1(  a  ); /* prettier-ignore */ fn2(  a  );

	// alone on its line with no statement after it, it is inert
	function f() {
		fn1(  a  );
		// prettier-ignore
	}
</script>
