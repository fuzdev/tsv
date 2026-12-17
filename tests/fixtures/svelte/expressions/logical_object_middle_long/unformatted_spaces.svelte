<!-- A non-empty object or array as a middle operand hugs its operator in an attribute value and
an expression tag too -->
<div  
	class={bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
			x:  xxxxxxxxxxxxxxxxxxxxxx,  
			y:  yyyyyyyyyyyyyyyyyy  
		}  &&  
		c}  
></div>  
<p>  
	{bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??  [  
			xxxxxxxxxxxxxxxxxxxxxx,  
			yyyyyyyyyyyyyyyyyyyyyyyyyyyyy  
		]  ??  
		c}  
</p>  

<!-- Every operator hugging: no continuation indent -->
<p  
	class={bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ||  [1,  2]  ||  [  
		cccccccccccccccccccccccccccc,  
		dddddddddddddddddddddddddd,  
		eeee  
	]}  
></p>  

<!-- 100 chars - the hugged literal stays inline on its operator's line -->
<div  
	class={cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  x:  1  }  &&  
		c}  
></div>  

<!-- 101 chars - the hugged literal breaks inside itself -->
<div  
	class={cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
			x:  1  
		}  &&  
		c}  
></div>  
