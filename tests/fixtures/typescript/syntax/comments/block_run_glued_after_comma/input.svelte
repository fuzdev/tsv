<script lang="ts">
	// A run of blocks whose last one is glued to the next item leads that item whole, also where
	// a block in it spans lines
	aa(
		b,
		/* c1 */ /* c2
c2 */ c
	);
	new D(
		e,
		/* c1 */ /* c2
c2 */ f
	);
	import(
		g,
		/* c1 */ /* c2
c2 */ h
	);
	i.j(1)
		.k(
			l,
			/* c1 */ /* c2
c2 */ m
		)
		.n(2)
		.o(3);
	function p(
		q,
		/* c1 */ /* c2
c2 */ r
	) {}
	type S = (
		t: U,
		/* c1 */ /* c2
c2 */ v: W
	) => X;
	interface Y {
		z(
			a1: B1,
			/* c1 */ /* c2
c2 */ c1: D1
		): E1;
	}
	class F1 {
		g1(
			h1,
			/* c1 */ /* c2
c2 */ @i1() j1
		) {}
	}
	let k1 = 1,
		/* c1 */ /* c2
c2 */ l1 = 2;
	let m1,
		/* c1 */ /* c2
c2 */ n1;
	for (
		let o1 = 1,
			/* c1 */ /* c2
c2 */ p1 = 2;
		;
	) {}
	for (
		q1 = 1,
			/* c1 */ /* c2
c2 */ r1 = 2;
		;
	) {}
	interface S1
		extends
			T1,
			/* c1 */ /* c2
c2 */ U1 {}
	class V1
		implements
			W1,
			/* c1 */ /* c2
c2 */ X1 {}
	const y1 = [
		z1,
		/* c1 */ /* c2
c2 */ a2
	];
	const b2 = {
		c2,
		/* c1 */ /* c2
c2 */ d2
	};
	const {
		e2,
		/* c1 */ /* c2
c2 */ f2
	} = g2;
	const [
		h2,
		/* c1 */ /* c2
c2 */ i2
	] = j2;
	enum K2 {
		L2,
		/* c1 */ /* c2
c2 */ M2
	}
	export {
		b2,
		/* c1 */ /* c2
c2 */ y1
	};
	type N2 = [
		O2,
		/* c1 */ /* c2
c2 */ P2
	];
	type Q2 = R2<
		S2,
		/* c1 */ /* c2
c2 */ T2
	>;
	type U2<
		V2,
		/* c1 */ /* c2
c2 */ W2
	> = 1;

	// The same in a list that a line comment ahead breaks
	type X2 = [
		Y2, // c0
		Z2,
		/* c1 */ /* c2
c2 */ A3
	];
	type B3 = C3<
		D3, // c0
		E3,
		/* c1 */ /* c2
c2 */ F3
	>;
	type G3<
		H3, // c0
		I3,
		/* c1 */ /* c2
c2 */ J3
	> = 1;
	type K3 = (
		l3: M3, // c0
		n3: O3,
		/* c1 */ /* c2
c2 */ p3: Q3
	) => R3;

	// A run of three, a block that spans lines first or in the middle
	s3(
		t3,
		/* c1 */ /* c2
c2 */ /* c3 */ u3
	);
	function v3(
		w3,
		/* c1
c1 */ /* c2
c2 */ /* c3 */ x3
	) {}

	// The author's blank line ahead of such a run is kept where the list breaks
	const y3 = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,

		/* c1 */ /* c2 */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	];
	type Z3 = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,

		/* c1 */ /* c2 */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	];
	const a4 = [
		111111111111111111111,

		/* c1 */ /* c2 */ 222222222222222222222, 333333333333333333333, 444444444444444444444
	];
</script>
