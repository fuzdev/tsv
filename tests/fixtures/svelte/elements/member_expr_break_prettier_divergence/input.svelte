<!--
	Member expression as inline content: tsv lays it out block-style (both tags intact, content
	on its own indented line, well within printWidth here so it stays unbroken). The two cases
	pin the boundary of the dangled authoring: the first dangles the content at exactly 100 chars
	(unbroken), the second at 101 (the member expression breaks at .eeeeee). tsv's
	block-style form is identical-shape and unbroken in both — the divergence is the layout, not
	the expression break.
-->

<!-- Dangled inline form is exactly 100 chars (the member expression stays unbroken) -->
<div>
	<section>
		<table>
			<tbody>
				{#each items as item}
					<tr>
						<td>
							<a href={fn(`/${aa.bb.ccccccxyyyy}`)}>
								{aa.bb.ccccccxyyyy}{#if aa.bb.ddddddxyy.eeeeee}text{aa.bb.ddddddxyy.eeeeee}{/if}
							</a>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</section>
</div>

<!-- Dangled inline form is 101 chars (the member expression breaks to stay within width) -->
<div>
	<section>
		<table>
			<tbody>
				{#each items as item}
					<tr>
						<td>
							<a href={fn(`/${aa.bb.ccccccxyyyyy}`)}>
								{aa.bb.ccccccxyyyyy}{#if aa.bb.ddddddxyy.eeeeee}text{aa.bb.ddddddxyy.eeeeee}{/if}
							</a>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</section>
</div>
