<script lang="ts">
	async function statements() {
		// The inner pair fits, so it stays on the line in every position
		await (
			await w()
		)();
		await (
			await w()
		)(a, b);
		await (
			await w()
		)?.();
		await (
			await w()
		)<T>();
		await (
			await (
				await w()
			)()
		)();
		throw await (
			await w()
		)();
	}

	async function returned() {
		return await (
			await w()
		)();
	}

	async function values() {
		// Both formatters keep these on one line already
		const v = await (await w())();
		x = await (await w())();
		fn(await (await w())());
		if (a) await (await w())();
		await (await w()).x();
	}

	const arrow = async () => await (await w())();

	async function calledPastWidth() {
		// Called with arguments past the width, the pair stays glued and the arguments break
		await (
			await wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww()
		)(a, b);
		await (
			await wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww()
		)(a, b);
		const u = await (await wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww())(a, b);
		const v = await (
			await wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww()
		)(a, b);
		return await (
			await wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww()
		)(a, b);
	}
</script>

{await (
	await w()
)()}
