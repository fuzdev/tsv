<script lang="ts">
	// the whole statement freezes, header and body, whatever its kind
	import { a ,b } from  './a'; // prettier-ignore
	import c  = require('./c'); // prettier-ignore

	if (cond) fn1( a ); // prettier-ignore
	if (cond) {   fn1( a )   } // prettier-ignore
	if (cond)  fn1( a );
	else  fn2( a ); // prettier-ignore
	if (cond)       fn1( a ); // prettier-ignore
	else if (cond2) fn2( a ); // prettier-ignore
	else            fn3( a ); // prettier-ignore
	for (  ;;  ) fn1( a ); // prettier-ignore
	for (const b of  c) fn1( b ); // prettier-ignore
	for (const b in  c) fn1( b ); // prettier-ignore
	while ( cond )  ; // prettier-ignore
	do {  fn1( a )  } while ( cond ); // prettier-ignore
	lll:  for (;;) { break  lll } // prettier-ignore
	try {  fn1( a )  } catch {  fn2( a )  } // prettier-ignore
	switch (a) { case 1:  fn1( a ) } // prettier-ignore
	debugger; // prettier-ignore

	function g1() {
		"use strict"; // prettier-ignore
		fn1(a);
	}
	function g2() {
		"use strict" // prettier-ignore
		fn1(a);
	}
	function g3() {
		"use strict"; /* prettier-ignore */
		"a"; // prettier-ignore
		fn1(a);
	}

	function f1( a ) {  } // prettier-ignore
	function f2( a : 1 ) : void; // prettier-ignore
	function f2( a : 2 ) : void; // prettier-ignore
	function f2(a: any) {}
	class A  { x = 1 } // prettier-ignore
	abstract class B  { x = 1 } // prettier-ignore
	@dec( a ) class C  { x = 1 } // prettier-ignore
	@dec( a )
	export class D  { x = 1 } // prettier-ignore

	type E  =  { x : 1 }; // prettier-ignore
	type F =
		| 1   | 2
		| 10  | 20; // prettier-ignore
	interface G  { x : 1 } // prettier-ignore
	enum H  { x = 1 } // prettier-ignore
	declare const i : 1; // prettier-ignore
	declare function j( a : 1 ) : void; // prettier-ignore
	namespace K  { fn1( a ) } // prettier-ignore

	export const l  = [1,  2]; // prettier-ignore
	export type M  = 1 | 2; // prettier-ignore
	export { a ,b }; // prettier-ignore
	export * from  './n'; // prettier-ignore
	export default  fn1( a ); // prettier-ignore
</script>
