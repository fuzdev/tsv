# Directives

tsv honors in-source comments that suppress formatting for a piece of code, in
every language it formats — TypeScript (`<script>`
and the JS/TS family: `.ts` / `.svelte.ts` / `.mts` / `.cts` / `.js` / `.mjs` /
`.cjs`), CSS (`<style>` and `.css`), and Svelte templates.

Like everything else in tsv, the directives are **not configurable** — always
active.

## `format-ignore`

Put a `format-ignore` comment immediately before a construct, or at the end of a
TypeScript/JS statement's line, to emit that construct or statement verbatim instead of
formatting it. The marked construct keeps its original spacing, line
breaks, and alignment; everything else in the file is formatted normally.

"Verbatim" covers the frozen construct, not the file's line terminators: a format
run folds every `<CR>` to `<LF>` before it parses (the same fold, in the same place,
prettier and the HTML and CSS tokenizers do), so a frozen region in a CRLF file comes
out LF-terminated like the rest. (The one lone `<CR>` the fold cannot take is refused instead — see
[cli.md §Parse errors](./cli.md#parse-errors).)

Nor is it verbatim about where the construct ends up. A frozen Svelte template text
that the section reorder moves to the very end of the file (a `<script>` or
`<svelte:options>` followed it, and no `<style>` follows the template) would lose a
trailing non-breaking space, U+FEFF, form feed or other character Svelte's parser trims
from the end of a file but renders anywhere else, so that one character is written as a
character reference (`&#xA0;`), which renders the same. Nothing else inside the region
moves.

Whitespace at the trailing edge of a frozen Svelte node is boundary, not construct: a
frozen text's trailing run, and the run in front of an end tag an element leaves implied
(`<li>a⏎</ul>`), give way where the printer owns the boundary after them, and it prints
that boundary once, at its own indentation (inside a `<pre>`, where the run is content,
the slice keeps it and the implied end tags are written out after it).

```svelte
<script lang="ts">
	// format-ignore
	const matrix = [
		1, 0, 0,
		0, 1, 0,
		0, 0, 1,
	];
</script>

<style>
	/* format-ignore */
	.grid   {   grid-template:   'a b' 1fr / auto;   }
</style>

<!-- format-ignore -->
<div    class="a"    data-attr="value" />
```

The comment delimiters follow the host language — `//` or `/* … */` in
TypeScript, `/* … */` in CSS, and `<!-- … -->` in Svelte templates.

### Placement

Where the comment sits decides what it freezes. In TypeScript/JS and CSS —
where a comment is trivia attached to a line — the rule is line-based:

- **On its own line** (the only thing on its line, whitespace aside): the
  directive freezes the construct that follows it.
- **Trailing a statement** (TypeScript/JS): the directive freezes the statement
  ([On trailing directives](#on-trailing-directives)).
- **Anywhere else it is inert.** A directive sharing its line with anything
  else — trailing a rule's `}`, a list member, a separator, an opening `{` or `(`
  (`function f() { // format-ignore`, `f( /* format-ignore */`; a CSS block's `{` is
  the carve-out below), or a declaration head
  (`type A = // format-ignore`), or glued directly before a value
  (`let v: /* format-ignore */ {…}`) — is an ordinary comment: the surrounding
  code formats normally, and the formatter keeps the comment on that line rather than
  moving it onto one of its own, where it would freeze on the next pass.

In a statement list, a `;` that ends no statement prints nothing, so it is not something else on the
line, and one between a directive and the statement below it changes nothing
([typescript/syntax/asi/prettier_ignore_guard_semicolon](../tests/fixtures/typescript/syntax/asi/prettier_ignore_guard_semicolon/)).
A directive that shares its line with only such a `;` is printed on a line of its own and freezes the
statement that follows, unless it trails the statement above, which is what `fn(a);⏎; // format-ignore`
does. A `//` that already ends that statement's line (`fn(a); // c⏎; // format-ignore`) leaves it
nothing to trail.

A `;` that does end the construct above it, on a line below the directive, changes nothing either: the
directive freezes the statement after that `;`, below most statements, a header's or label's body or an
exported declaration
([typescript/syntax/asi/prettier_ignore_guard_semicolon_body](../tests/fixtures/typescript/syntax/asi/prettier_ignore_guard_semicolon_body/)),
and in a class body the member after a property's
([typescript/syntax/asi/prettier_ignore_guard_semicolon_class_property](../tests/fixtures/typescript/syntax/asi/prettier_ignore_guard_semicolon_class_property/)).
The limits:

- In a semicolon-free style the guard of `;[a, b]` often **ends** the statement above
  (`fn(a)⏎/* format-ignore */ ;[a, b]`). There it is that statement's own `;`, and a directive on its
  line stays inert. Give the directive a line of its own.
- The `;` that ends a type alias, a function or a method with no body, `import a = b`, `export =`,
  `export as namespace A`, `declare module 'a'` or an index signature takes the directive above it:
  the construct after it is formatted.
- A class body is not a statement list: a directive on a stray `;`'s line there freezes nothing.
- A string that only the `;` keeps out of a directive prologue is not frozen, since without the `;` it
  would become a directive.

**CSS carve-out: a directive on a block's opening `{` line.** To prettier a CSS comment inside a
block is a node of that block, so it honors a `prettier-ignore` written right after the `{`
(`a { /* prettier-ignore */⏎b:   c;`) on its first pass. The formatter does the same, in either
spelling: it moves the directive onto its own line ahead of the block's first item and freezes
that item — a rule's, a nested rule's or an at-rule's block alike — so the first pass already
prints the own-line form and a second changes nothing
([css/syntax/comments/prettier_ignore_brace_line](../tests/fixtures/css/syntax/comments/prettier_ignore_brace_line/)).
A line holding only comments counts as the directive's own line in CSS: a run like
`/* x */ /* prettier-ignore */` stays on one line, as prettier keeps it, and freezes the
construct after it, at the top level and in a block body alike
([css/tokens/comments/same_line_run_in_block](../tests/fixtures/css/tokens/comments/same_line_run_in_block/)).
Where in the run the directive sits does not matter — the comments after it are notes under
the same intent, the reading
[conformance_prettier_ignore.md](./conformance_prettier_ignore.md#format-ignore-directive) catalogs
for a directive with comments between it and its construct.
A CSS directive glued before the construct on its line (`/* prettier-ignore */ a > b {…}`, or
before a declaration or at-rule in a block body) is likewise not the inert glued case of the bullet
above: there is nothing ahead of it on the line, so it freezes that construct, as prettier does,
and both formatters move the directive onto a line of its own, so a second pass changes nothing
([css/syntax/comments/prettier_ignore_glued](../tests/fixtures/css/syntax/comments/prettier_ignore_glued/)).
A frozen CSS declaration keeps its `;` as written: the gap ahead of it, a `;` on a line of its own,
and no `;` at all behind the last declaration of a block
([css/syntax/comments/prettier_ignore_semicolon](../tests/fixtures/css/syntax/comments/prettier_ignore_semicolon/)).
A CSS directive trailing a declaration's `;` or a rule's `}` stays inert, as the bullet above
says, though prettier freezes the declaration or rule after it: here a construct precedes the
directive on its line, and freezing the one below would point the opposite way to a directive
trailing a TypeScript statement
([conformance_prettier_ignore.md](./conformance_prettier_ignore.md#format-ignore-directive)).

A Svelte `<script>` or `<style>` body is its own document to this rule, as it is to
prettier, which formats the body as its own text: the tag ahead of it on the physical line
does not count, so a directive glued to the tag (`<script>// format-ignore`) opens a line
and freezes the statement below it, at the top level and nested in markup alike. Likewise
only spaces or tabs between a directive and the start of a file leave it alone on its
line — a leading byte-order mark still counts as text ahead of it, so in a file that begins
`\uFEFF// prettier-ignore` the directive is inert (prettier honors it).

The formatter keeps a directive that freezes what follows it alone on its line: a comment written ahead of it
never glues onto it, even where only a comma stood between them
(`b⏎/* t */,⏎// format-ignore⏎c` prints `b,⏎/* t */⏎// format-ignore⏎c`).

In a **Svelte template**, a `<!-- format-ignore -->` is a *node*, not
line-attached trivia, so the line test doesn't apply: a directive comment node
freezes the next sibling node wherever it was authored, and the formatter puts
the directive on its own line wherever the author left whitespace to reshape —
so the output normally reads as the own-line form.

⚠️ It stops at a **glued** boundary. A directive written with no whitespace at
all between it and the node it freezes stays welded to it, on both sides: there
is no whitespace there to re-spell, so breaking would inject a rendered space
the source does not have. An authored gap is kept for the same reason — inline
it survives as the one space it renders as. The gap in front of a frozen node is
the author's: printed once, never invented, never eaten.

A frozen template node whose bytes span lines is content that renders over
several lines, so the element or block holding it lays out over several lines
too: its content moves to its own indented line, as it would around any other
multi-line content, while the frozen bytes print exactly as written.

Inside a `<pre>` — directly, or nested in any element, component, special element or block
there — a directive freezes the next node the same way, but no whitespace around the node
moves: the whitespace there is rendered text, printed exactly as written with or without a
freeze, so the directive stays wherever the author put it. As everywhere, a whitespace-only run
between the directive and the node is skipped, and a text after it is the node it freezes.

A template directive directly above a `<script>` or `<style>` freezes that section alone,
wherever the canonical section order prints it: the section below keeps its source text, and
the next section is formatted as usual, whichever order the sections were written in. Above
`<svelte:options>` a directive freezes nothing — the options tag is always normalized — and it
does not reach past it to the section that follows.

To freeze any construct, put the directive alone on the line above it.

### On trailing directives

In TypeScript and JS a directive at the end of a statement's line freezes that
statement — the outermost one of its statement list that ends there, or the whole `case` where
a `switch` case ends there — in either comment spelling, with other comments beside it or not:

```ts
const matrix = [1,  0,
                0,  1]; // format-ignore

if (cond)       fn1( a );
else            fn2( a ); // format-ignore

switch (a) {
	case 1:   fn1( a ); break; // format-ignore
	case 22:  fn2( a ); break; // format-ignore
}
```

The first freezes the two lines of `matrix` and the second the whole `if`, and each
of the last two its whole `case`. The list can be a program, a block or function body, a
`static` block, a namespace body, a `case` consequent, or a Svelte `<script>`. Nothing else is
frozen from behind:

- a **list member** — an object property, an array element, an argument, a declarator, a
  class, interface or enum member, a union or tuple member, a specifier;
- a **clause** another clause follows — an `if` consequent before its `else`, a `do` body
  before its `while`, a `try` or `catch` block: the statement has not ended there;
- a statement a comment only shares a line with: in `a(); /* format-ignore */ b();` the
  comment leads `b()`, glued, so it is inert.

A directive ahead of the `;` the author wrote on the next line trails the statement too, and
the `;` is printed in front of it: `a  = [b] // format-ignore` above `;[c].map(fn)` prints
`a  = [b]; // format-ignore`.

### On type-member lists

The directives also target individual **members** of a type-member list — a
union or intersection, a tuple, a type-parameter declaration
(`function f<T, U>`), or a type-argument list (`Foo<A, B>`, `fn<A, B>(x)`): an
own-line directive in the list's leading gap or between members freezes the
**next member** only — the rest of the list keeps formatting normally,
separators included. The member freezes **whole**, whatever its shape — a tuple
element or type argument that is itself a union freezes as one item, operators
and all.

```ts
type T =
	// format-ignore
	| { x:1, y:2 }   // ← frozen verbatim
	| B              // ← formatted normally
	| C;

type U = [
	a,
	// format-ignore
	{ x:1, y:2 },    // ← frozen verbatim; the `,` stays parent-owned
	b
];
```

### On type heads

The same placement rule works between a head token and the single type it
introduces — a type annotation's `:`, a type alias's `=`, a type parameter's
`extends` constraint or `=` default, a named tuple member's `label:`, and a
mapped type's `]:` value. An own-line directive there freezes the type that
follows (a union or intersection child follows the member rules above
instead), and the directive stays where the author put it:

```ts
let v:
	// format-ignore
	{ x:1,  y:2 };   // ← frozen verbatim
```

Inside a mapped type, a directive above the `[K in ...]: V` clause freezes the
whole clause; a directive inside the bracket freezes just the `K in ...`
binding.

### On annotation heads

A directive can also sit on the other side of a `:` — in the gap *before* it,
between a head and its annotation. That reaches four heads: a binding (class
property, parameter, variable, index-signature key), a property signature, an
index signature's value `:`, and a signature's return type. The whole `: type`
freezes there, since that is what the directive precedes — a union or
intersection value included, and an optional `?` marker too:

```ts
interface I {
	a
		// format-ignore
		: { x:1,  y:2 };   // ← the whole `: { … }` frozen verbatim
}

function fn()
	// format-ignore
	: { x:1,  y:2 } {
	return { x: 1, y: 2 };
}
```

Such a gap exists only when a line comment already pushed the `:` onto its own
line — a rare shape.

### On parameter lists

A parameter list is a member list too, so the same rule applies: an own-line
directive after the `(` or between two parameters freezes the **next parameter**
only. The whole parameter freezes — its modifiers, decorators, `?`, default,
rest `...`, and type annotation are all part of what the directive precedes:

```ts
function fn(
	p: T,
	// format-ignore
	q: { x:1,  y:2 },   // ← frozen verbatim; the `,` stays parent-owned
	r: U
) {}
```

Every parameter list is covered — functions, methods, arrows, `{#snippet}`
parameters, method / call / construct signatures, function and constructor
types, and an index signature's `[key: T]`. A single parameter that would
normally hug (`fn({ a, b }: T)`) expands instead, so the directive keeps its own
line. A directive written *between* a parameter's decorators and its binding
freezes just the binding, leaving the decorators to format normally.

### On argument and element lists

Call, `new`, and dynamic-`import()` **arguments** and array literal / array
pattern **elements** are member lists too, under the same rule: an own-line
directive after the `(` / `[` or between two items freezes the **next item**
only.

```ts
fn(
	a,
	// format-ignore
	{ x:1,  y:2 },   // ← frozen verbatim; the `,` stays parent-owned
	b
);
```

A spread or rest `...` is part of what the directive precedes, so it rides inside
the frozen slice (`...  a  .  b` is kept verbatim), grouping parens and the comments inside
them included; a comment written after the `)` stays on the `)`'s line. An argument that needs
clarity parens keeps them around the frozen slice (`(a = b  +  c)`). An
argument or element that would normally hug (`fn({ a, b })`, `new A([a, b])`)
expands instead, so the directive keeps its own line. An array hole contributes
only its comma, so the element after one still freezes.

### On module and declarator lists

Named **import / export specifiers**, a `with { … }` clause's **import
attributes**, and a variable declaration's **declarators** are member lists
too — same rule, an own-line directive freezes the **next item** only:

```ts
import {
	aaa as a1,
	// format-ignore
	bbb   as   b1,
	ccc as c1
} from './a';

const a = 1,
	// format-ignore
	b   =   2,
	c = 3;
```

The whole item freezes: an inline `type` modifier, a string specifier, an
attribute's key and value, a declarator's annotation, initializer, or
destructuring binding. A `for` header's init clause is the same declarator list.

The first item's gap opens just past the keyword, so a directive written between
`const`/`let`/`var` and the first declarator — or between `import` and a
`* as ns` namespace binding — freezes that item too. tsv keeps the directive on
its own line there, leaving the keyword alone on the line above; pulled up beside
the keyword it would be inert.

That last part holds in **every** declaration-header gap, including ones where
nothing freezes (`function`, `class`): a directive is never reflowed onto the
line above it, so its placement — the thing that decides whether it is honored —
is always the one you wrote.

### On value heads and sequence operands

A construct that holds a single value behind a delimiter of its own freezes that
**whole value** when an own-line directive sits in the gap — a `for` header's
init / test / update clauses and a for-in/for-of header's left clause, a
condition head's `(` (`if`, `else if`, `while`, `do…while`, a `switch`
discriminant, a `catch` parameter), a `return` / `throw` / `yield` operand
written in grouping parens, and a Svelte `{…}` value (`bind:`, `on:`, `class:`,
`style:`, an expression tag):

```ts
for (
	// format-ignore
	i  =  0;
	i < 10;
	i++
) {
	fn();
}

if (
	// format-ignore
	aaa  &&  bbb
) {
	fn();
}
```

```svelte
<div
	class:active={
		// format-ignore
		a  &&  b
	}
></div>
```

The delimiter that closes the value — the header's `;`, the `in`/`of` keyword,
the condition's `)`, the grouping `)`, the closing `}` — is parent-owned and
stays outside the frozen slice, and a sibling clause or attribute the freeze does
not reach still reformats. Parens the printer supplies for clarity are
parent-owned too: an assignment condition still prints as `if ((a = b))` around
the frozen slice. As in a declaration header, tsv keeps the directive on its own
line rather than pulling it up beside the `{`, where it would be inert.

A comma **sequence** is a member list inside that: an own-line directive between
two operands freezes the **next operand** only.

```ts
fn(
	(a,
	// format-ignore
	b  (  1  ),
	c)
);
```

At a sequence's leading gap the directive leads the *sequence* rather than its
first operand, so the whole sequence freezes — the value-head rule above. A
sequence prints its own grouping parens, and they are re-synthesized around a
frozen operand so its grouping survives.

#### Required pairs a freeze re-synthesizes

A frozen slice is the node's own bytes, so a paren the *printer* would have
supplied has to be re-synthesized around it. Four such pairs are not clarity
parens at all — without them the output does not reparse, or reparses as
something else:

- an **`in` binary lexically under a `for` header's init**, which the ambient
  `[~In]` rule parenthesizes wherever it sits — the clause itself, an assignment
  or compound RHS, a declarator initializer, a call argument, an array element, a
  sequence's second-or-later operand, a ternary branch (bare, `for (a in b; ;)`
  reads as a for-in head). The rule is asked ONCE per position: a position that
  routes through the paren rule already has it, and only a frozen site that
  bypasses that rule spells the wrap itself;
- a **decorated class expression at an arrow body's leftmost position**, which a
  concise body cannot start with — minted around a slice whose ROOT is the class
  (`() =>⏎// format-ignore⏎@dec class {}` prints `(@dec class {})`) and around one
  frozen from inside the erased parens (`() => (⏎// format-ignore⏎@dec class {}⏎).k`
  prints `(@dec class {}).k`). A `=>`-gap freeze over the composite
  `(@dec class {}).k` re-synthesizes nothing: the member span begins at the author's
  `(`, so that pair is already inside the slice;
- a **`new` callee the author wrote with no argument list of its own**
  (`new (new X)()`), where the printed `()` past the slice would otherwise bind
  to the inner `new` — the one pair required by the SLICE rather than by the
  position, since the unfrozen form supplies the inner `()` itself. The axis is
  the JOIN between the slice's last token and the tail's first, not the
  position's operator precedence. A bare `new X` ends in its callee's own token
  and so joins only a LEFT-BINDING suffix: a frozen `new X` takes the pair at a
  member base, a callee, a computed lookup, a `!` and a template tag
  (`(⏎// format-ignore⏎new X⏎).k` prints `(new X).k`; bare, `new X.k` is
  `new (X.k)`). Written with type arguments it ends in `>` instead, and those
  same suffixes still take the pair — but no longer all for one reason: `.k` and
  `!` are REJECTED outright by all three parsers (`An instantiation expression
  cannot be followed by a property access` / `Expression expected`), `(1)` and
  `` `t` `` rebind to the `new` as they do bare, and `[0]` rebinds through the
  relational reading (`new X<T>[0]` is `((new X) < T) > [0]`). The operator tails
  past that `>` are a rejection table of their own. `+` and `-` open the `>`'s
  right-hand side, so `new X<T> + 1` reads as `((new X) < T) > +1` everywhere —
  accepted by every parser and a different tree in every one.
  `>` / `>>` / `>>>` are rejected by tsc, by acorn-typescript and by tsv alike;
  `<` and `>=` are rejected by tsc alone, which is prettier's parser too, while
  acorn-typescript and tsv read them back as the same tree; `<<` is the mirror,
  accepted by tsc as the same tree and rejected by acorn-typescript, whose wire
  tsv is a drop-in for. Every other operator lets all three backtrack to the
  type arguments, so `new X<T> ** 2`, `new X<T> <= 1` and `new X<T> ? a : b` are
  the same tree bare and take no pair;
- the **operand's own precedence pair at a left-spine position** — a construct's
  leftmost operand, frozen from inside the grouping parens the parser erased
  ahead of it. The slice replaces the builder that asks `needs_parens` for that
  position, so the freeze re-asks it: `(⏎// format-ignore⏎() => 1⏎) + 1` prints
  `(() => 1) + 1`, and bare the arrow's body swallows the `+ 1`. This is the
  silent one — the output usually parses and simply means something else.

  At most ONE pair is emitted per frozen operand: a parenthesized operand can no
  longer open the statement's line with `{` / `function` / `class`, nor read as
  an arrow's block body, so the precedence pair subsumes both leftmost targets
  when it fires.

⚠️ The heading is the list, not an invariant over every position. A frozen slice
is emitted from the position rather than from the leftmost node that would have
asked for the pair, so every position whose leftmost child needs one has to
re-synthesize it around the slice itself: a frozen **composite** arrow body takes
its leftmost child's pair through the same seam as the expression statement
(`() => (⏎// format-ignore⏎{a: 1}⏎).k` prints `({a: 1}).k`, and the decorated-class
twin `(@dec class {}).k`).

One more pair is asked for by a comma list and not by the position: a frozen comparison the list
would read as the start of type arguments has it around the slice
([conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript), Relational chain
type-argument parens).

A position that RE-SYNTHESIZES nothing because it already prints the pair keeps
the slice INSIDE it: a chain base whose pair is required owns that pair's leading
gap, so a directive written there is emitted from inside the parens the chain
prints anyway (`(⏎// format-ignore⏎a   ?.b⏎).k`), where the reparse reads it in
the same place. Skipping that emitter would DROP the directive — the freeze arm
prints only the base's own doc, so nothing would run the pair's gap lookup.

### On assignment-family value heads

An assignment operator is a delimiter like any other, so an own-line directive in
an `=`→value or `:`→value gap freezes the **whole value** — a declarator
initializer, an assignment RHS (including a compound operator and each segment of
a chain), an object property value, a class field value, and a default value:

```ts
const aaa =
	// format-ignore
	bbb  +  ccc;

obj = {
	ddd:
		// format-ignore
		eee  +  fff
};

class Single {
	ggg =
		// format-ignore
		hhh  +  iii;
}

function fn(
	jjj =
		// format-ignore
		kkk  +  lll
) {}
```

```svelte
{@const mmm =
	// format-ignore
	nnn  +  ooo}
```

The binding, the operator and the enclosing list are parent-owned and stay
outside the frozen slice, so a sibling declarator or property the freeze does not
reach still reformats. Parens the printer supplies for clarity stay outside too:
an assignment initializer still prints as `const aaa = (bbb = ccc)` around the
frozen slice.

### On member lookups

A member access is a delimiter-led construct too: an own-line directive between a member's
object and its lookup (`.k`, `?.k`, `[k]`, `?.[k]`) freezes that **member** — the object and the
lookup, verbatim — wherever it sits in a chain. The links after it are formatted as they would be
after any other base:

```ts
const value = items
	// format-ignore
	[  key  ].name.trim();
```

The frozen member keeps its source text, line breaks included, and `.name.trim()` formats after
it. A call further along does not change what the directive freezes, nor does the key's kind: a
numeric index, a string key or a private name (`.#p`) freezes the member the same way. A
directive inside the brackets (`items[⏎// format-ignore⏎key]`) freezes the same member. One
written after the `.` (`items⏎.// format-ignore⏎name`) shares its line with the `.`, so it
freezes nothing, and stays that way: it prints behind the object where it can, and behind the
`.` where the author put it otherwise.

### On statement positions

Statements follow the same rule. In a statement **list** — a `switch` body's
cases, a case label's consequent statements, and a program or block
body — an own-line directive freezes the **following** statement or case:

```ts
switch (aaa) {
	// format-ignore
	case   1:
		fn(  bbb  );
	case 2:
		fn(ccc);
}
```

At a statement **head** it freezes the single statement, clause or body that
follows — the consequent and alternate of an `if`, any loop's body, a labeled
statement's body, a `catch` or `finally` clause, and a class body:

```ts
if (aaa)
	// format-ignore
	fn(  bbb  );

while (aaa)
	// format-ignore
	fn(  bbb  );

lll:
// format-ignore
for (;;) {
	fn(  ccc  );
	break lll;
}

try {
	fn(aaa);
}
// format-ignore
catch (  eee  ) {
	fn(  ddd  );
}

class Aaa
// format-ignore
{
	mmm(  ) {}
}
```

A `case` label rides inside its own frozen case, and a class name and `extends`
clause stay parent-owned outside the frozen body — so the siblings the freeze
does not reach still reformat.

A statement's **terminator is the printer's**, like the delimiters above: the
frozen slice ends at the statement's own content and the `;` is emitted after it.
So a terminator the author left detached — on its own line, or merely padded —
comes back glued, and one the author omitted comes back supplied wherever the
statement's kind always carries it, or wherever the next statement prints a `(` its
source did not have (`(await fn()) || b`), which would otherwise call it:

```ts
// format-ignore
const aaa  =  bbb
;

// format-ignore
debugger  ;
```

print as `const aaa  =  bbb;` and `debugger;`. A `;` the statement's kind does
**not** own is content and freezes untouched — an empty-statement body's, where
the `;` *is* the body (`for (  ;;  )` then `;` on the next line), and one on a
declaration whose kind carries no terminator rule (`type Aaa  =  Bbb`). So is a
terminator written below a `//`, which owns the rest of its line: pulling the `;`
up onto it would not move the terminator, it would comment it out.

One position is inert: a directive between a **decorator** and its declaration
freezes nothing, because the decorator belongs to the declaration and the gap is
inside the statement rather than before it.

### On declaration heads

The `export` and `export default` keywords introduce a declaration the same way,
so a directive in the gap after either freezes it. The keyword stays outside the
frozen slice; decorators written *after* it belong to the declaration and ride
inside:

```ts
export
	// format-ignore
	const  aaa  =  1;

export default
	// format-ignore
	@dec
	class  Ddd  {}
```

A decorator written *before* `export` is the inert case again: the declaration
begins at the decorator, so the `export`→class gap is inside it and a directive
there freezes nothing.

An expression statement the printer wraps in parens freezes the same way, with
the parens left outside the slice:

```ts
(
	// format-ignore
	{ aaa:  1 }
);
```

### On prefixed Svelte braced heads

A `{` that carries a prefix before its value is a head like any other, so an
own-line directive in the prefix→value gap freezes that whole value. The prefix,
the `as` clause, an `{#each}` key's parens and the closing `}` all stay outside
the slice, and a sibling the freeze does not reach still reformats:

```svelte
{@html
	// format-ignore
	aaa  +  bbb
}

<div
	{...
		// format-ignore
		ccc  .  ddd
	}
	{@attach
		// format-ignore
		fn  (  eee  )
	}
></div>

{#if
	// format-ignore
	fff  &&  ggg
}
	text1
{/if}

{#each
	// format-ignore
	hhh  .  iii
as item (
	// format-ignore
	item  .  id
)}
	text2
{/each}
```

The same holds for `{@render }`, `{@debug }`, `{:else if }`, `{#key }` and
`{#await }`. A `{@debug}`'s slice is the identifier **list**, from the first
identifier to the last. `{@const}` belongs to the assignment family above (its
`=` is the delimiter), not here.

As in a declaration header, tsv keeps the directive on its own line rather than
pulling it up beside the prefix, where it would be inert — which is why a frozen
head breaks even when it would otherwise fit. Three gaps that look like heads
are not: the name in `{#snippet ⟨name⟩}` and the patterns in
`{#each … as ⟨pattern⟩}` / `{#await … then ⟨pattern⟩}` reject a comment outright,
in Svelte's parser as well as tsv's.

## `format-ignore-start` / `format-ignore-end`

In Svelte templates, a pair of range markers preserves every node between them:

```svelte
<!-- format-ignore-start -->
<div   >  hand   laid   out  </div>
<span  >  and   this   too  </span>
<!-- format-ignore-end -->
```

Everything from the start marker through the end marker is printed byte for byte,
the whitespace in front of the end marker included — with three exceptions: a
`<script>`, `<style>` or `<svelte:options>` written inside the range still moves to
its usual place in the component, cut out of the range together with the weaker of
the whitespace runs beside it; where that cut glues two texts together and the join
would complete a character reference neither spelled (`x&amp` + `;y`), the first
character after the cut is written as a reference that decodes to itself
(`x&amp&#x3B;y`), so the joined text renders as the two did; and line endings are
folded to `\n` as everywhere else. The whitespace after the end marker is laid out
as it is after any comment: inline content glued to the marker stays glued, a space
before inline content stays a space while the line fits, a block element takes its
own line whether glued or spaced, and a line break or blank line is kept.

A range only takes effect at the top level of the template; markers nested inside
an element are treated as ordinary comments.

## `prettier-ignore` compatibility

For compatibility with prettier-authored code, tsv also honors the
`prettier-ignore` family (`prettier-ignore`, `prettier-ignore-start`,
`prettier-ignore-end`). `format-ignore` is the canonical tsv spelling;
`prettier-ignore` is kept so existing codebases keep working unchanged. The two
spellings are honored identically — which positions are honored is decided by
[placement](#placement), never by spelling.

## See also

- [conformance_prettier_ignore.md §Format-ignore directive](./conformance_prettier_ignore.md#format-ignore-directive) — why the `format-ignore` spelling diverges from prettier
