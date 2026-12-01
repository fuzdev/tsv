<style>
	/* a C1 control (U+0085 here) is no identifier character, so it ends an at-rule's name and opens
	the prelude */
	@unknown ;
	@unknown a;
	@unknown a;
	@media  (a) {
		b {
			color: red;
		}
	}
</style>
