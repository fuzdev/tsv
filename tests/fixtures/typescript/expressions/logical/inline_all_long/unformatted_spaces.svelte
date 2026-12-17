<script>
	// When EVERY operator of a chain hugs a non-empty object or array, the chain takes no
	// continuation indent: the literals follow one another and the last one breaks inside itself
	const a  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			[1, 2]  ??
			[cccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd, eeee]  ;
	const b  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ||
			{ x: 1 }  ||
			{ y: cccccccccccccccccccccccccccc, z: dddddddddddddddddddddddddddddd }  ;
	a  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  &&
			[1, 2]  &&
			[cccccccccccccccccccccccccccc, dddddddddddddddddd]  ;

	// Return, call argument and object property value
	function f() {
		return bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
				[1, 2]  ??
				[cccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd, eeee]  ;
	}
	f(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			[1, 2]  ??
			[cccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd, eeeeeeee])  ;
	const obj  =  { prop: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			[1, 2]  ??
			[cccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd] }  ;

	// An earlier operand that does not hug brings the continuation indent back
	const c  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			cccc  ??
			[1, 2]  ??
			[cccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd, eeee]  ;

	// 100 chars - stays inline
	const d  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			[1, 2]  ??
			[3, 4]  ;

	// 101 chars - the last literal breaks inside itself
	const e  =  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ??
			[1, 2]  ??
			[3, 4]  ;
</script>
