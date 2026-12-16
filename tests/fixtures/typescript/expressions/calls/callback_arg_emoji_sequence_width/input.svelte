<script lang="ts">
	// An emoji sequence is one 2-column glyph at the print width boundary (100 chars)
	{
		{
			// Text-default emoji + U+FE0F (⚠️, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevaluev⚠️')));

			// Text-default emoji + U+FE0F (⚠️, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva⚠️'))
			);

			// Text-default emoji + U+FE0F (❤️, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva❤️'))
			);

			// Keycap (1️⃣ = 1 + U+FE0F + U+20E3, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevaluev1️⃣')));

			// Keycap (1️⃣ = 1 + U+FE0F + U+20E3, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva1️⃣'))
			);

			// In a block comment (⚠️, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevalueval') /* v⚠️ */));

			// In a block comment (⚠️, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevalueval') /* va⚠️ */)
			);

			// In a template literal (⚠️, width 2): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes(`valuevaluevaluevaluevaluevaluev⚠️`)));

			// In a template literal (⚠️, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes(`valuevaluevaluevaluevaluevalueva⚠️`))
			);

			// Keycap (#️⃣ = # + U+FE0F + U+20E3, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva#️⃣'))
			);

			// Unqualified keycap (#⃣ = # + U+20E3, width 2): 101 visual width - breaks
			fn(
				a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva#⃣'))
			);

			// Bare text-default emoji (⚠, width 1): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva⚠')));

			// Text-default emoji + U+FE0E (⚠︎, width 1): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva⚠︎')));

			// Digit + U+FE0F, no keycap (1️, width 1): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva1️')));

			// Non-emoji + U+FE0F (→️, width 1): 100 visual width - stays inline
			fn(a.method((x) => typeof x === 'string' && x.includes('valuevaluevaluevaluevaluevalueva→️')));
		}
	}
</script>
