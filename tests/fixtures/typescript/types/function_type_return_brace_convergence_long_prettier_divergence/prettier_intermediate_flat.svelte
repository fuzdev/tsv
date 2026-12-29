<script lang="ts">
	// Function and constructor types
	type A100 = (
		id: string
	) => Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }>;

	type A101 = (
		id: string
	) => Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}>;

	type B = new (
		id: string
	) => Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}>;

	type C = <T>(
		id: T
	) => Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}>;

	// Interface members
	interface D100 {
		method(
			id: string
		): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }>;
	}

	interface D101 {
		method(
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	interface E {
		method<T>(
			id: T
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	interface F {
		(
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	interface G {
		new (
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	interface H100 {
		prop: (
			id: string
		) => Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }>;
	}

	interface H101 {
		prop: (
			id: string
		) => Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	// Bodyless signatures
	declare function fn100(
		id: string
	): Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }>;

	declare function fn101(
		id: string
	): Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}>;

	abstract class I {
		abstract method(
			id: string
		): Promise<{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}>;
	}

	// A type list the object type does not hug, and a union
	type J100 = (
		id: string
	) => Map<
		K,
		{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }
	>;

	type J101 = (
		id: string
	) => Map<
		K,
		{
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
			b: number;
		}
	>;

	type L100 = (
		id: string
	) => Promise<
		| { c: true }
		| { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }
	>;

	type L101 = (
		id: string
	) => Promise<
		| { c: true }
		| {
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
				b: number;
		  }
	>;

	// A destructured parameter
	type M100 = ({
		c,
		d
	}: P) => Promise<{ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string; b: number }>;

	type M101 = ({
		c,
		d
	}: P) => Promise<{
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: string;
		b: number;
	}>;
</script>
