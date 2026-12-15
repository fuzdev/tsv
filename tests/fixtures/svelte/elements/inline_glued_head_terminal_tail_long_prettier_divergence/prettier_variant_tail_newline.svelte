<!-- An element glued to the word before it that must wrap keeps its closing tag whole, and the text
that ends the run follows that tag on its line when it fits there. -->

<!-- 100: the whole line fits -->
<p>
	text1<span class="class1">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</span>
	text2 text3
</p>

<!-- 101: the element does not fit -->
<p>
	text1<span class="class1">
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	</span>
	text2 text3
</p>

<!-- wrapped attributes -->
<p>
	text1<a
		href="/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	>
		inline1
	</a>
	text2 text3
</p>

<!-- a component -->
<p>
	text1<Comp
		attr1="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		attr2="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	/>
	text2 text3
</p>

<!-- in an inline element -->
<span>
	text1<span class="class1">
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	</span>
	text2 text3
</span>
