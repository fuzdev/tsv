<script lang="ts">
	// The pair's head ends on a forced break and its tail fits after it, so the tail stays there
	const a =
		ok &&
		(list.some((item) => {
			return test(item);
		}) ??
			false);

	const b =
		ok ||
		(list.some((item) => {
			return test(item);
		}) ??
			false);

	const c =
		ok &&
		(list.some((item) => {
			return test(item);
		}) ||
			false);

	const d =
		(list.some((item) => {
			return test(item);
		}) ??
			false) &&
		ok;

	const e =
		ok &&
		(call({
			key: 1
		}) ??
			false);

	const check = (item: Item): boolean =>
		ok(item) &&
		(item.list?.some((d) => {
			return test(d);
		}) ??
			false);

	if (
		ok &&
		(list.some((item) => {
			return test(item);
		}) ??
			false)
	) {
		run();
	}

	// Both formatters already keep the tail glued under a non-logical operator
	const f =
		ok +
		(list.some((item) => {
			return test(item);
		}) ?? false);

	// More than one tail operand, or the forced break in the tail: both formatters break the pair
	const g =
		ok &&
		(list.some((item) => {
			return test(item);
		}) ??
			fallback ??
			false);

	const h =
		ok &&
		(fallback ??
			list.some((item) => {
				return test(item);
			}));
</script>
