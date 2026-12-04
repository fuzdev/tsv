<svelte:options
	customElement={{
		props: {
			a: { type: 'String', reflect: true },
			b: {},
			a: { reflect: true, attribute: 'x', reflect: false },
			__proto__: { type: 'Number' }
		}
	}}
/>
