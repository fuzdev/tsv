<script lang="ts">
	class A {
		#p = 1;

		m() {
			return this // c
				.// prettier-ignore
				#p
				.q;
		}
	}
</script>
