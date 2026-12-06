{#if cond}yes{/if}
{#if a}a{:else if b}b{/if}
{#each items as item}{item}{/each}
{#each items as item (item.id)}{item}{/each}
{#await promise then val}{val}{/await}
{#key expr}text{/key}
<div {...expr}></div>
<input bind:value={val} />
<div {@attach fn}></div>
<div data-attr={expr}></div>
{@html expr}
{@const x = expr) /* c */}
<button on:click={fn}>text</button>
<div class:class1={cond}></div>
<div use:fn={expr}></div>
{foo}
{@render fn()}
<div style:color={expr}></div>
<div transition:fn={expr}></div>
<div animate:fn={expr}></div>
<Comp let:v={expr}></Comp>
<svelte:element this={tag} /* c */></svelte:element>
<svelte:component this={Comp} /* c */></svelte:component>
