<script lang="ts">
	// A parenthesized optional chain keeps its parens when a `!` and then a call follow:
	// they seal the chain, so the outer call throws if `a` is null, where `a?.b()!()`
	// would short-circuit it.
	( a?.b(  ) )!(  ) ;
	( a?.b(  ) )!( c ) ;
	( a?.b(  ) )!<T>(  ) ;
	// an optional call after the `!`
	( a?.b(  ) )!?.(  ) ;
	// the outer call has a chain of its own
	( a?.b(  ) )!(  )(  ) ;
	( a?.b(  ) )!(  ).c ;
	( a?.b(  ) )!( c ).d ;

	// other sealed chains that end in a call
	( a.b?.(  ) )!(  ) ;
	( a?.b<T>(  ) )!(  ) ;
	( a?.b( c )[d](  ) )!(  ) ;
	// a second `!` inside the parens
	( a?.b(  )! )!(  ) ;
	( a?.b!(  ) )!(  ) ;
	( a?.[ 0 ](  ) )!(  ) ;

	// a chain that ends in no call, under a lone template argument spanning lines
	( a?.b )!( `x
y` );

	// a sealed chain inside another
	( ( a?.b(  ) )!(  )?.c(  ) )!(  ) ;
	( ( a?.b(  ) )!(  )?.c )!(  ) ;

	// comments inside the parens stay inside
	( /* c */ a?.b(  ) )!(  ) ;
	( a?.b(  ) /* c */ )!(  ) ;

	// nested positions
	const v  =  ( a?.b(  ) )!(  ) ;
	fn( ( a?.b(  ) )!( c ).d, (  ) => ( a?.b(  ) )!(  ) ) ;
	( a?.b(  ) )!( )`c` ;
	new ( ( a?.b(  ) )!(  ) )(  ) ;
	new ( ( a?.b(  ) )!(  ).c )(  ) ;
	await  ( a?.b(  ) )!(  ) ;
	delete  ( a?.b(  ) )!(  ).c ;
	class A extends  ( a?.b(  ) )!(  )  {  }
</script>

{( a?.b(  ) )!(  )}
<Comp prop={( a?.b(  ) )!( c ).d} />
