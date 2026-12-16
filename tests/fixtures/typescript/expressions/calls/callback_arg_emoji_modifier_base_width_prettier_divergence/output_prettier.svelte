<script lang="ts">
	// A bare text-default emoji modifier base (☝) is one column, like the other text-default emoji
	{
		{
			// Bare ☝ (width 1): 100 visual width - stays inline
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva☝'))
			);

			// Bare ☝ (width 1): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevaluevaa☝'))
			);

			// Bare 🕵 (width 1, outside the BMP): 100 visual width - stays inline
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva🕵'))
			);

			// ☝ + U+FE0F (☝️, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevaluev☝️')));

			// ☝ + skin tone (☝🏽, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevaluev☝🏽')));
		}
	}
</script>
