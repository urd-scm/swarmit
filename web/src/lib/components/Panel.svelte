<!-- What is known of the thing chosen in a drawing, beside it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	let { title, close, children }: { title: string; close: string; children: Snippet } = $props();
</script>

<aside aria-label={title}>
	<header>
		<h2>{title}</h2>
		<a href={close} aria-label="Close" data-sveltekit-noscroll data-sveltekit-keepfocus>
			<svg width="16" height="16" aria-hidden="true"><path d="M2 2l12 12M14 2L2 14" /></svg>
		</a>
	</header>
	{@render children()}
</aside>

<style>
	aside {
		width: 25rem;
		flex: none;
		overflow-y: auto;
		background: var(--surface);
		padding: 1.5rem;
	}
	header {
		display: flex;
		justify-content: space-between;
		align-items: start;
		gap: 1rem;
		margin-bottom: 1rem;
	}
	h2 {
		font-size: 1.5rem;
		line-height: 1.15;
		letter-spacing: -0.01em;
		text-wrap: balance;
	}
	a {
		display: grid;
		place-items: center;
		width: 2.5rem;
		height: 2.5rem;
		margin: -0.5rem -0.75rem 0 0;
		border-radius: 8px;
	}
	a:hover {
		background: var(--ground);
	}
	path {
		stroke: currentColor;
		stroke-width: 2;
		stroke-linecap: round;
	}
	@media (max-width: 52rem) {
		aside {
			position: absolute;
			inset: 35% 0 0 0;
			width: auto;
			z-index: 2;
			border-top: 1px solid var(--rule);
		}
	}
</style>
