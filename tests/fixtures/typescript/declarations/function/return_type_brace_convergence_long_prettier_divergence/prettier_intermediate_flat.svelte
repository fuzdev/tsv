<script lang="ts">
	// The return type's line up to the body's `{`: at 100 the object type fits there below the
	// broken-out parameter, at 101 the object type breaks and the parameter stays
	function fn100(
		id: string
	): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }> {
		return a;
	}

	function fn101(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	// Class method, object method, function expression
	class A100 {
		async method(
			id: string
		): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }> {
			return a;
		}
	}

	class A101 {
		async method(
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}> {
			return a;
		}
	}

	const o = {
		async method(
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}> {
			return a;
		}
	};

	f = async function (
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	};

	// One type parameter
	function gen<T>(
		id: T
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	// Parameter forms: a default, an optional, a rest, a `this`
	function p1(
		id = 'x'
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function p2(
		id?: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function p3(
		...ids: string[]
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function p4(
		this: T
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	// A hugged object pattern: the line starts at its `}`
	function pat100({
		c,
		d
	}: P): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }> {
		return a;
	}

	function pat101({
		c,
		d
	}: P): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function bare({
		c,
		d
	}): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	// The object type on the return type's own line
	function r1(
		id: string
	): {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}[] {
		return a;
	}

	function r2(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} | null> {
		return a;
	}

	function r3(
		id: string
	): B & {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} {
		return a;
	}

	function r4(
		id: string
	): () => {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} {
		return a;
	}

	function r5(
		id: string
	): Promise<{
		[k in K]: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
	}> {
		return a;
	}

	function r6(
		id: string
	): readonly {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}[] {
		return a;
	}

	function r7(
		id: string
	): id is {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} {
		return a;
	}

	function r8(
		id: string
	): {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}['c'] {
		return a;
	}

	function r9(
		id: string
	): {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} | null {
		return a;
	}

	function r10(
		id: string
	): import('m').B<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function r11(
		id: string
	): new () => {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} {
		return a;
	}

	function r12(
		id: string
	): (d: D) => {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	} {
		return a;
	}

	// The object type on a line of its own inside a broken type list
	function l1100(
		id: string
	): Map<
		K,
		{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }
	> {
		return a;
	}

	function l1101(
		id: string
	): Map<
		K,
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}
	> {
		return a;
	}

	function l2100(
		id: string
	): Map<
		{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number },
		K
	> {
		return a;
	}

	function l2101(
		id: string
	): Map<
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		},
		K
	> {
		return a;
	}

	function l3(
		id: string
	): [
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}
	] {
		return a;
	}

	function l4(
		id: string
	): Promise<
		Array<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>
	> {
		return a;
	}

	function l5(
		id: string
	): Map<
		K,
		{
			[k in K]: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
		}
	> {
		return a;
	}

	function l6(
		id: string
	): [
		c: {
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}
	] {
		return a;
	}

	function l7(
		id: string
	): [
		...{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}[]
	] {
		return a;
	}

	function l8(
		id: string
	): [
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}?
	] {
		return a;
	}

	function l9100(
		id: string
	): Promise<
		[{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }]
	> {
		return a;
	}

	function l9101(
		id: string
	): Promise<
		[
			{
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
				b: number;
			}
		]
	> {
		return a;
	}

	function l10(
		id: string
	): Map<
		K,
		Map<
			K,
			Map<
				K,
				Map<
					K,
					Map<
						K,
						{
							aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
							b: number;
						}
					>
				>
			>
		>
	> {
		return a;
	}

	// A union breaks into its members, the last of them running on into the body's `{`
	function u1100(
		id: string
	): Promise<
		| { c: true }
		| { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }
	> {
		return a;
	}

	function u1101(
		id: string
	): Promise<
		| { c: true }
		| {
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
				b: number;
		  }
	> {
		return a;
	}

	function u2100(
		id: string
	):
		| { c: true }
		| { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number } {
		return a;
	}

	function u2101(
		id: string
	):
		| { c: true }
		| {
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
				b: number;
		  } {
		return a;
	}

	function u3100(
		id: string
	):
		| { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }
		| { c: true } {
		return a;
	}

	function u3101(
		id: string
	):
		| {
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
				b: number;
		  }
		| { c: true } {
		return a;
	}

	// A reference holding the object type, in a union that hugs: the reference's line through the
	// union's end, or the element's own
	function u4100(
		id: string
	): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }> | null {
		return a;
	}

	function u4101(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> | null {
		return a;
	}

	function u5101(
		id: string
	): null | Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function u6100(
		id: string
	): null | Map<
		{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number },
		unknown
	> {
		return a;
	}

	function u6101(
		id: string
	): null | Map<
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		},
		unknown
	> {
		return a;
	}

	function u7101(
		id: string
	): Promise<
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}[]
	> | null {
		return a;
	}

	// Controls: two parameters, none, a constrained type parameter, a destructured parameter
	// whose own object type hugs, a default written open, an index that breaks, and a union that
	// takes the next line whole
	function c1(
		id: string,
		b: B
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function c2(): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function c3<T extends B>(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function c4<T extends B>(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}> {
		return a;
	}

	function c5({
		c,
		d
	}: {
		c: C;
		d: D;
	}): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }> {
		return a;
	}

	function c6(
		id = {
			a: 1
		}
	): Promise<{ a: string; b: number }> {
		return a;
	}

	function c7(
		id: string
	): { c: C }[Map<
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
		B
	>] {
		return a;
	}

	function c8(
		id: string
	): () =>
		C | D | { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number } {
		return a;
	}
</script>
