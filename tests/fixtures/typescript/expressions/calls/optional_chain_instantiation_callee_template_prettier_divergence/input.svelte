<script lang="ts">
	// the script reads an optional call over an instantiation the same way
	(T<U>)?.(a).b;
</script>

<p>{(T<U>)?.(a).b}</p>
<p>{(T/* c */ <U>)?.(b).a}</p>
