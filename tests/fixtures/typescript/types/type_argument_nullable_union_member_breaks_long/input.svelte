<script lang="ts">
	// The first line at 100 chars - stays on the `=` line
	const aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01 = fn<Array<{
		b: string;
	}> | null>(null);

	// 101 chars - breaks after the `=`, the `<>` still hugged
	const aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa02 =
		fn<Array<{
			b: string;
		}> | null>(null);

	// the last line at 100 chars - stays
	const c03 = fn<Array<{
		b: string;
	}> | null>(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb03);

	// 101 chars - the arguments break
	const c04 = fn<Array<{
		b: string;
	}> | null>(
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb04
	);

	// an annotation, with no `=` to break after: 100 chars
	let aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa05: B<Array<{
		b: string;
	}> | null>;

	// 101 chars - the line stays over print width, the `<>` hugged
	let aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa06: B<Array<{
		b: string;
	}> | null>;
</script>
