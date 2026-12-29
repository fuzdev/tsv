<svelte:head>
	<title
		>text1 {aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbb(
				cccccccccccccccccccccccccccccccccccccccc
			)}</title
	>
</svelte:head>

<!-- a nested element in a container that opens on it: one level in from the container's `>` -->
<pre><code
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			><span>y</span></code
	></pre>

<!-- two and three containers deep, one level each -->
<pre><code
		><b
				><span
						class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
						id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
					></b
			></code
	></pre>
<pre><code
		><i
				><b
						><span
								class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
								id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
							></b
					></i
			></code
	></pre>

<!-- control: the elements directly in `<pre>` -->
<pre><span
		class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
	><span>y</span></pre>

<!-- content that ends on whitespace, and content that opens on it -->
<pre><code
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			> </code></pre>
<pre><code> <span
			class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
			id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
		></code
	></pre>

<!-- the container's own attributes wrap too -->
<pre><code
		class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			></code
	></pre>

<!-- a block between the two, and a block around both -->
<pre><code
		>{#if c}<span
					class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
					id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
				>{/if}</code
	></pre>
<pre>{#if c}<code
			><span
					class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
					id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
				></code
		>{/if}</pre>

<!-- a component and a special element as the container -->
<pre><Comp
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			></Comp
	></pre>
<pre><svelte:element this="b"
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			></svelte:element
	></pre>

<!-- a self-closing component and an empty element -->
<pre><code
		><Comp
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
			/></code
	></pre>
<pre><code
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"></span></code
	></pre>

<!-- text around the element, and text that holds a line break -->
<pre><code
		>text1 <span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
			> text2</code
	></pre>
<pre><code
		><span
				class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
				id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
				>x
y</span
			> text1</code
	></pre>

<!-- an expression that breaks -->
<pre><code
		>{aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbb(
				cccccccccccccccccccccccccccccccccccccccc
			)}</code
	></pre>
<pre><code
		>{fn(() => {
				c();
			})}</code
	></pre>

<!-- inside an element -->
<div>
	<pre><code
			><span
					class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
					id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb">x</span
				></code
		></pre>
</div>

<!-- a `<textarea>` -->
<textarea
	>{aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbb(
			cccccccccccccccccccccccccccccccccccccccc
		)}</textarea
>
<textarea
	class="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	id="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
	>{aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbb(
			cccccccccccccccccccccccccccccccccccccccc
		)} text1</textarea
>
