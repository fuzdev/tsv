<script>
	// A non-empty object or array as a MIDDLE operand hugs the operator before it, like a last
	// one: the chain breaks at its other operators and the literal breaks inside itself
	const a  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyy }  &&
			c  ;

	// Every logical operator, an array, and an assignment
	a  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ||
			[xxxxxxxxxxxxxxxxxxxxxx, yyyyyyyyyyyyyyyyyyyyyyyyyyyy]  ||
			c  ;
	const b  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyy }  ??
			c  ;

	// A hugged middle beside ordinary operands: only the literal's operator hugs
	const d  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyy }  &&
			c  &&
			[1]  &&
			ddddd  ;

	// Return, arrow body, object property value and statement condition
	function f() {
		return bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
				{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyyyyyyyyy }  &&
				c  ;
	}
	const g  =  () => bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			[xxxxxxxxxxxxxxxxxxxxxx, yyyyyyyyyyyyyyyyyyyyyyyyyy]  &&
			c  ;
	const obj  =  { prop: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyyyy }  ??
			c }  ;
	if (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{ x: xxxxxxxxxxxxxxxxxxxxxx, y: yyyyyyyyyyyyyyyyyyyyyyyyyy }  &&
			c) {
		f()  ;
	}

	// An empty literal does not hug: it is an ordinary operand
	const e  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{}  &&
			ccccccccccccccccccccccccccccccccccccccccccccc  ;
	const k  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ||
			[]  ||
			ccccccccccccccccccccccccccccccccccccccccccccc  ;

	// Nor does a literal after an operator that is not logical
	const l  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + [xxxxxxxxxxxxxxxxxxxxxx, yyyyyyyyyyyyyyyyyyyyyyyyyy] + c  ;

	// 100 chars - the hugged literal stays inline on its operator's line
	const h  =  cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{ x: 1, y: 2 }  &&
			c  ;

	// 101 chars - the hugged literal breaks inside itself
	const i  =  cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  &&
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			{ x: 1, y: 2 }  &&
			c  ;
</script>
