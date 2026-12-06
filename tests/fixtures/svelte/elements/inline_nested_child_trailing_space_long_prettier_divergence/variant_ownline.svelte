<!--
	Block-style: an inline <span> wraps a wide inline child <span> whose open tag overflows, plus
	trailing text. Both tags stay intact; content goes on its own indented lines. The trailing text
	hugs the child's `</span>` line when its boundary is a space; a newline boundary keeps its own
	line (variant_ownline). The compact and dangled authorings converge on this form under both
	formatters. See README.
-->
<p>
	<span>
		<span class="class1 class2 class3 class4 class5 class6 class7" style:width="6ch">
			{cond ? 'aaaa' : 'bbbb'}
		</span>
		text
	</span>
</p>
