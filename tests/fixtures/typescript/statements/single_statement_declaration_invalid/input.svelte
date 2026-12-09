<script lang="ts">
	// An `if` arm, a loop body and a `with` body take one `Statement`, which no
	// lexical, function or class declaration is (acorn rejects each). The TypeScript
	// declarations acorn accepts there stay: a type alias, an interface, a namespace
	// and every `declare` form. A `var` statement is a statement.
	if (a) var b = 1;
	if (a) type T = 1;
	else interface I {}
	while (a) type U = 1;
	for (;;) interface J {}
	do namespace N {}
	while (a);
	if (a) declare class D {}
	if (a) declare const c: number;
	if (a) declare function g(): void;
</script>
