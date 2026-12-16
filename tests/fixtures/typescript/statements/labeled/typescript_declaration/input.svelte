<script lang="ts">
	// a label can precede a TypeScript declaration a single-statement body takes
	a: abstract class A {}

	b: declare class B {}

	c: declare abstract class C {}

	d: declare const d: number;

	e: declare let e: string;

	f: @dec
	abstract class F {}

	g: @dec
	declare class G {}
</script>
