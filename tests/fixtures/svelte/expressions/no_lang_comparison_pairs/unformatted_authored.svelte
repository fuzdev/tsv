<script>
	let { a, b, c, d, e, fn } = $props();
</script>

<!-- a pair no reader needs goes, its comment stays -->
{fn((/* 1 */ a < b), c > (d))}
{fn((a < b /* 1 */), c > (d))}
{fn((a < b), (/* 1 */ c > d))}
{fn(a < b, c > (d /* 1 */))}
{fn(a < b, c > (/* 1 */ d))}

<!-- a type-cast comment's pair stays -->
{fn(/** @type {A} */ (a < b), (c > (d)))}
{fn((a < b), c > /** @type {A} */ (d))}
{fn(a < b, /** @type {A} */ (c > d))}

<!-- a pair precedence needs, or that only shows it, stays -->
{fn((a < b) + c, (d > e) + a)}
{fn(!(a < b), !(c > d))}
{fn((a = b < c), (d = e > a))}
{fn((a < b), (c > (d ?? e)))}
{fn(a < b, c > (d % e) + a)}
{fn((a) => (b < c), d > (e))}
{fn((a < b) && c, d > (e, a))}
{fn((a << b), (c >> (d)))}
{((a < b), (c > (d)))}

<button onclick={async () => fn((a < b), (c > (await d)))}>{a}</button>
