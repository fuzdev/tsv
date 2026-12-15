<!-- The text that ends a run never moves the inline sibling before it: the sibling keeps its line
while the element itself fits there, and the text wraps after it. -->

<!-- two elements -->
<p>
	<span>inline1</span>
	<span>inline2</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>

<!-- an expression tag and an element -->
<p>
	{expr1}
	<span>inline2</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>

<!-- three elements -->
<p>
	<span>inline1</span>
	<span>inline2</span>
	<span>inline3</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>

<!-- after a text -->
<p>
	text1 <span>inline1</span>
	<span>inline2</span>
	text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>

<!-- in an inline element -->
<span>
	<span>inline1</span>
	<span>inline2</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</span>

<!-- 100: the second element ends at print width and stays -->
<p>
	<span>inline1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</span>
	<span>inline2</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>

<!-- 101: the second element takes its own line and the text flows after it -->
<p>
	<span>inline1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</span>
	<span>inline2</span>
	text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15 text16
</p>
