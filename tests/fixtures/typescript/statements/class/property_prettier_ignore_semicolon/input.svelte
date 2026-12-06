<script lang="ts">
	// a frozen class property takes its `;` back, as a frozen statement does
	class A {
		// prettier-ignore
		a  = 1;
		// prettier-ignore
		static  b  = [1,   2];
		// prettier-ignore
		#c  = x;
		// prettier-ignore
		accessor  d  = 1;
		// prettier-ignore
		e  =  () => {  };
		f = 1;
	}
</script>
