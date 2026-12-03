<Comp
	prop={fn('a', ({ a }) =>
		async (b) => {
			go();
		})}
/>

{fn('a', ({ a }) =>
	async (b) => {
		go();
	})}

<div
	{@attach a.fn(({ a }) =>
		(b) => {
			go();
		})}
></div>
