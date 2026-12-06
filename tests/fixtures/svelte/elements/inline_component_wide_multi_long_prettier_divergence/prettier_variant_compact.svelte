<!--
	Two wide inline components in one run: each drops to its own line and the
	words around them stay hugged on their text lines (none stranded). Pins that
	a run with repeated flow boundaries stays idempotent.
-->
<p>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 aaaaaaaaaaaaaa and <Comp
		href="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	>
		content
	</Comp> mid words and <Comp
		href="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	>
		content
	</Comp> tail1 tail2 tail3
</p>
