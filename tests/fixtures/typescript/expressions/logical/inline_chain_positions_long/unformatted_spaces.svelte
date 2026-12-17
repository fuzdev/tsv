<script>
	// A call argument, last or not: the hugged literal breaks inside itself and the chain's
	// continuation indents past the argument
	f(  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
				x:  xxxxxxxxxxxxxxxxxxxxxx,  
				y:  yyyyyyyyyyyyyyyyyyyyyyyyyyyy  
			}  &&  
			c,  
		d  
	);  
	f(  
		d,  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ||  [  
				xxxxxxxxxxxxxxxxxxxxxx,  
				yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy  
			]  ||  
			c  
	);  

	// Inside the parens of a member object or a callee, the last operand hugs as well
	const  a  =  (  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
			x:  xxxxxxxxxxxxxxxxxxxxxx,  
			y:  yyyyyyyyyyyyyyyyyyyyy  
		}  &&  
		c  
	).d;  
	const  b  =  (  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??  {  
			x:  xxxxxxxxxxxxxxxxxxxxxx,  
			y:  yyyyyyyyyyyyyyyyyyyyy  
		}  
	).d;  
	const  c  =  (  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  [  
			xxxxxxxxxxxxxxxxxxxxxx,  
			yyyyyyyyyyyyyyyyyyyyyyyyy  
		]  &&  
		c  
	)();  

	// A boolean coercion and a conditional branch
	const  d  =  !!(  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
			x:  xxxxxxxxxxxxxxxxxxxxxx,  
			y:  yyyyyyyyyyyyyyyyyyyy  
		}  &&  
		c  
	);  
	const  e  =  cond  
		?  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
				x:  xxxxxxxxxxxxxxxxxxxxxx,  
				y:  yyyyyyyyyyyyyyyyyy  
			}  &&  
			c  
		:  d;  

	// 100 chars - inside member parens the hugged literal stays inline on its operator's line
	const  g  =  (  
		cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  x:  1  }  &&  
		c  
	).d;  

	// 101 chars - the hugged literal breaks inside itself
	const  h  =  (  
		cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&  
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&  {  
			x:  1  
		}  &&  
		c  
	).d;  
</script>
