<script lang="ts"></script>

<!-- a statement header's `)` ends no operand: a statement begins, so a `/` opens a regex -->
<div>
	{(() => {
		if (a)
			/}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a) {
		} else if (b) /}/.test(c);
	})()}
</div>
<div>
	{(() => {
		while (a) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		do;
		while (a);
		/}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (;;) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (let i = 0; i < n; i++) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (x in y) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (x of y) /}/.test(b);
	})()}
</div>
<div>
	{(async () => {
		for await (x of y) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		label: if (a) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a) if (b) /}/.test(c);
	})()}
</div>

<!-- whatever the header holds -->
<div>
	{(() => {
		if (f<T>(a)) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a < b) /}/.test(c);
	})()}
</div>
<div>
	{(() => {
		if (a > b) /}/.test(c);
	})()}
</div>
<div>
	{(() => {
		if (`${a}`) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (/\)/.test(a)) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a!) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a as any) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (f(a)) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if ([a][0]) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if ({ a }.a) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (x of y!) /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		for (x of y as any) /}/.test(b);
	})()}
</div>

<!-- a comment or a line break between the `)` and the regex -->
<div>
	{(() => {
		if (a) /* c */ /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		if (a)
			// c
			/}/.test(b);
	})()}
</div>

<!-- a `for` header's `of` ends no operand either: an expression begins after it -->
<div>
	{(() => {
		for (x
			of
			/}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (const x of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (of of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (let of of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (const of of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (var of of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for ([a] of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for ({ a } of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (a.b of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (f().x of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for ({
			a: function () {
				b;
			}
		}.c of /}/.exec(y));
	})()}
</div>
<div>
	{(async () => {
		for await (x of /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (x /* c */ of /* d */ /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (x of !/}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		for (using of /}/.exec(y));
	})()}
</div>

<!-- a `)` that closes no header, and an `of` that is a name, end an operand: the `/` divides -->
<div>
	{(() => {
		x = (a + b) / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		if (a) (b + c) / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		if (a) f(b) / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		while (a) (b + c) / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		x = of / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		x = a.of / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		x = f(of) / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		for (of / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(() => {
		for (a; of / 2 + g({ h: 1 / 3 }););
	})()}
</div>
<div>
	{(() => {
		for (; ; of / 2 + g({ h: 1 / 3 }));
	})()}
</div>
<div>
	{(() => {
		for (x in of / 2 + g({ h: 1 / 3 }));
	})()}
</div>
<div>
	{(() => {
		for (typeof of / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(() => {
		for (void of / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(() => {
		for (y instanceof of / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(function* () {
		for (yield of / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(() => {
		for (let of = 1 / 2 + g({ h: 1 / 3 }); ;);
	})()}
</div>
<div>
	{(() => {
		for (x of of / 2 + g({ h: 1 / 3 }));
	})()}
</div>
<div>
	{(() => {
		for (of of of / 2 + g({ h: 1 / 3 }));
	})()}
</div>
<div>
	{(() => {
		for (const a of [of / 2 + g({ h: 1 / 3 })]);
	})()}
</div>
<div>
	{(() => {
		for (const a of { of: of / 2 + g({ h: 1 / 3 }) }.of);
	})()}
</div>
<div>
	{(() => {
		for (x in y) of / 2 + g({ h: 1 / 3 });
	})()}
</div>
<div>
	{(() => {
		class C {
			#if(a) {
				return a;
			}
			m() {
				return this.#if(a) / 2 + g({ h: 1 / 3 });
			}
		}
	})()}
</div>
<div>
	{(() => {
		class C {
			#of = 1;
			m() {
				for (this.#of of y) this.#of / 2 + g({ h: 1 / 3 });
			}
		}
	})()}
</div>
<div>
	{(() => {
		if (c) /}/.test(d);
		for (const c of 'ab' / f(1 / 3) / 4) x = { a: 1 / 2 };
	})()}
</div>
<p
	title="{(() => {
		for (const c of 'ab' / f(1 / 3) / 4);
	})()} /}"
></p>

<!-- the same in an attribute value, a quoted one, a template literal and block heads -->
<div
	data-a={(() => {
		if (a)
			/}/.test(b);
	})()}
></div>
<div
	title="x {(() => {
		if (a)
			/}/.test(b);
	})()}"
></div>
<div>
	{`${(() => {
		if (a) /`/.test(b);
	})()}`}
</div>
{#if fn(() => {
	if (a)
			/}/.test(b);
})}
	text/}
{/if}
{#each fn(() => {
	for (x of /}/.exec(y));
}) as item}
	text/}
{/each}
{#each xs as x (fn(() => {
	if (a) /\)/.test(b);
}))}
	/}
{/each}
{#key fn(() => {
	if (a)
			/}/.test(b);
})}
	text/}
{/key}
{@render fn(() => {
	if (a)
			/}/.test(b);
})}/}
