<div></div>

<style>
	/* every math function requires whitespace around + and -, so the gap prints as authored */
	div {
		width: min(1px + pi, 2px);
		height: max(1px + pi);
		inset: clamp(1px, 2vw + pi, 4px);
		margin: round(up, 1px + pi);
		padding: calc(min(e + pi));
		/* a substitution function's fallback is substituted into the math around it */
		gap: calc(var(--x, pi + e));
		top: min(env(safe-area-inset-top, 1px + pi));
		left: calc(--f(1px + pi));
	}
</style>
