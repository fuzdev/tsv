<script>
	// a directive trailing a clause that another clause follows is inert - the statement it is
	// part of has not ended
	if (  cond  ) fn1(  a  ); // prettier-ignore
	else fn2(  a  );
	if (  cond  ) {
		fn1(  a  );
	} // prettier-ignore
	else {
		fn2(  a  );
	}
	if (  cond  ) {
		fn1(  a  );
	} else if (cond2) {
		fn2(  a  );
	} // prettier-ignore
	else {
		fn3(  a  );
	}
	do fn1(  a  ); // prettier-ignore
	while (  cond  );
	do {
		fn1(  a  );
	} // prettier-ignore
	while (  cond  );
	try {
		fn1(  a  );
	} // prettier-ignore
	catch {
		fn2(  a  );
	} // prettier-ignore
	finally {
		fn3(  a  );
	}

	// control - trailing the last clause, it freezes the whole statement
	if (cond)       fn1( a ); // prettier-ignore
	else if (cond2) fn2( a ); // prettier-ignore
	else            fn3( a ); // prettier-ignore
	do {  fn1( a )  } // prettier-ignore
	while ( cond ); // prettier-ignore
	try {  fn1( a )  }
	catch {  fn2( a )  } // prettier-ignore
</script>
