<script lang="ts">
	// Arrow parameter defaults holding a statement whose header's `)`, or a `for` header's `of`,
	// is followed by a regex — the scan for the `)` that closes the parameter list reads the
	// `/` as the regex it opens, so the regex's own `)` closes nothing.

	// After a statement header's `)`
	const a = (
		x = () => {
			if (c) /\)/.test(d);
		}
	) => x;
	const b = (
		x = () => {
			if (c) {
			} else if (d) /\)/.test(e);
		}
	) => x;
	const e = (
		x = () => {
			while (c) /\)/.test(d);
		}
	) => x;
	const f = (
		x = () => {
			for (;;) /\)/.test(d);
		}
	) => x;
	const g = (
		x = () => {
			for (y in z) /\)/.test(d);
		}
	) => x;
	const h = (
		x = () => {
			for (y of z) /\)/.test(d);
		}
	) => x;
	const i = (
		x = async () => {
			for await (y of z) /\)/.test(d);
		}
	) => x;
	const j = (
		x = () => {
			label: if (c) /\)/.test(d);
		}
	) => x;
	const k = (
		x = () => {
			if (c) /[)]/.test(d);
		}
	) => x;
	const l = (
		x = () => {
			if (c) /\(/.test(d);
		}
	) => x;
	const m = (
		x = () => {
			if (c) /* c */ /\)/.test(d);
		}
	) => x;

	// After a `for` header's `of`
	const n = (
		x = () => {
			for (y of /\)/.exec(s));
		}
	) => x;
	const o = (
		x = () => {
			for (const y of /\)/.exec(s));
		}
	) => x;
	const p = (
		x = () => {
			for (of of /\)/.exec(s));
		}
	) => x;
	const q = (
		x = () => {
			for (let of of /\)/.exec(s));
		}
	) => x;
	const r = (
		x = () => {
			for ([y] of /\)/.exec(s));
		}
	) => x;
	const ab = (
		x = () => {
			for (y of <RegExp>/[)]/.exec(s));
		}
	) => x;
	const ac = (
		x = () => {
			for (using of /\)/.exec(s));
		}
	) => x;
	const ae = (
		x = () => {
			for (const c of 'ab' / f(1 / 3) / 4) x = 1 / 2;
		}
	) => x;

	// An async head, a return type, a call argument, a template interpolation
	const s = async (
		x = () => {
			if (c) /\)/.test(d);
		}
	) => x;
	const t = (
		x = () => {
			if (c) /\)/.test(d);
		}
	): void => {};
	fn(
		(
			x = () => {
				if (c) /\)/.test(d);
			}
		) => x
	);
	const u = (
		x = `${(() => {
			if (c) /[`)]/.test(d);
		})()}`
	) => x;

	// A `)` that closes no header, and an `of` that is a name, end an operand: the `/` divides
	const v = (
		x = () => {
			y = (b + c) / 2 + g(1 / 3);
		}
	) => x;
	const w = (
		x = () => {
			if (c) (b + c) / 2 + g(1 / 3);
		}
	) => x;
	const y = (x = of / 2 + g(1 / 3)) => x;
	const z = (
		x = () => {
			for (of / 2 + g(1 / 3); ;);
		}
	) => x;
	const aa = (
		x = () => {
			for (y of of / 2 + g(1 / 3));
		}
	) => x;
</script>

{(
	x = () => {
		if (c) /\)/.test(d);
	}
) => x}
{(
	x = () => {
		for (y of /\)/.exec(s));
	}
) => x}
