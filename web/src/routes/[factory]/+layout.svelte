<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { Snippet } from 'svelte';
	import Bead from '#lib/components/Bead.svelte';
	import Control from '#lib/components/Control.svelte';
	import Replay from '#lib/components/Replay.svelte';
	import { live } from '#lib/live.svelte.ts';

	let { children }: { children: Snippet } = $props();

	const id = $derived(page.params['factory'] ?? '');
	const base = $derived(`/${encodeURIComponent(id)}`);
	const processes = $derived(page.url.pathname.endsWith('/processes'));
	const map = $derived(page.route.id === '/[factory]');
	const errors = $derived(live.factory?.problems.filter((p) => p.severity === 'error') ?? []);

	$effect(() => {
		void live.open(id);
	});
</script>

<svelte:head><title>{live.factory?.name ?? id}, swarmit</title></svelte:head>

<div class="page">
	<header>
		<div class="who">
			<a href="/">Projects</a>
			{#if live.list.length > 1}
				<select
					aria-label="Project"
					value={id}
					onchange={(event) =>
						void goto(
							`/${encodeURIComponent(event.currentTarget.value)}${processes ? '/processes' : ''}`
						)}
				>
					{#each live.list as one (one.id)}<option value={one.id}>{one.name}</option>{/each}
				</select>
			{:else}
				<h1>{live.factory?.name ?? id}</h1>
			{/if}
			{#if !live.work}<p>{live.factory?.about ?? ''}</p>{/if}
		</div>
		{#if live.work}<Control work={live.work} {base} />{/if}
		<nav aria-label="Views">
			<a href={base} aria-current={map ? 'page' : undefined}>Map</a>
			<a href="{base}/processes" aria-current={processes ? 'page' : undefined}>Processes</a>
			{#if live.work?.may_act}
				<a
					href="{base}/settings"
					aria-current={page.route.id === '/[factory]/settings' ? 'page' : undefined}
				>
					Settings
				</a>
			{/if}
		</nav>
		<ul class="key" aria-label="Who does a step">
			{#each [['agent', 'agent'], ['command', 'command'], ['human', 'you']] as const as [does, word] (does)}
				<li>
					<svg width="18" height="18" viewBox="-9 -9 18 18" aria-hidden="true">
						<Bead {does} r={5.5} />
					</svg>{word}
				</li>
			{/each}
			{#if map}
				<li>
					<svg width="28" height="18" aria-hidden="true">
						<path class="longest" d="M0 9H28" /><path class="slack" d="M0 9H28" />
					</svg>longest chain left
				</li>
			{/if}
		</ul>
	</header>

	{#if live.work?.standing.message}
		<p class="notice" role="alert">
			<strong>The work stopped.</strong>
			{live.work.standing.message}
		</p>
	{/if}
	{#if live.lost}
		<p class="notice" role="status">
			swarmit is not answering, so this may be old. Is it still running in your terminal?
		</p>
	{:else if live.error}
		<div class="notice" role="alert">
			<strong>This factory can't be read.</strong>
			<pre>{live.error}</pre>
		</div>
	{:else if live.factory && live.factory.problems.length > 0}
		<details class="notice">
			<summary>
				{errors.length > 0
					? `${errors.length} ${errors.length === 1 ? 'mistake' : 'mistakes'} to fix in the files`
					: `${live.factory.problems.length} to look at in the files`}
			</summary>
			<ul>
				{#each live.factory.problems as problem, i (i)}
					<li><strong>{problem.about}</strong> {problem.message}</li>
				{/each}
			</ul>
		</details>
	{/if}

	<main>
		{#if live.factory}
			{#key id}{@render children()}{/key}
		{/if}
	</main>

	{#if live.factory && live.factory.moments.length > 1 && (map || processes)}
		<Replay moments={live.factory.moments} />
	{/if}
</div>

<style>
	.page {
		height: 100dvh;
		display: flex;
		flex-direction: column;
	}
	header {
		display: flex;
		align-items: center;
		gap: 0.5rem 2rem;
		flex-wrap: wrap;
		padding: 0.6rem 1.25rem;
		background: var(--surface);
	}
	.who {
		display: flex;
		align-items: baseline;
		gap: 0.75rem;
		min-width: 0;
	}
	h1,
	select {
		font-size: 1.375rem;
		font-weight: 750;
		letter-spacing: -0.015em;
	}
	select {
		field-sizing: content;
		border: 0;
		background: var(--surface);
		padding: 0.1rem 0;
		cursor: pointer;
	}
	.who p {
		color: var(--muted);
	}
	nav {
		display: flex;
		gap: 0.25rem;
		margin-left: auto;
	}
	nav a {
		padding: 0.4rem 0.9rem;
		border-radius: 8px;
		text-decoration: none;
	}
	nav a:hover {
		background: var(--ground);
	}
	nav a[aria-current] {
		background: var(--text);
		color: var(--surface);
	}
	.key {
		display: flex;
		gap: 1rem;
		list-style: none;
		color: var(--muted);
		font-size: 0.875rem;
		--ground: var(--surface);
	}
	.key li {
		display: flex;
		align-items: center;
		gap: 0.35rem;
	}
	.longest {
		stroke: var(--text);
		stroke-width: 7;
		opacity: 0.22;
	}
	.slack {
		stroke: var(--slack);
		stroke-width: 2;
	}
	.notice {
		padding: 0.6rem 1.25rem;
		border-top: 1px solid var(--rule);
		background: var(--surface);
	}
	.notice summary {
		cursor: pointer;
		font-weight: 700;
	}
	.notice ul {
		padding: 0.5rem 0 0 1.1rem;
		max-height: 30vh;
		overflow: auto;
	}
	pre {
		margin: 0.5rem 0 0;
		overflow: auto;
	}
	main {
		position: relative;
		flex: 1;
		min-height: 0;
		display: flex;
	}
	@media (max-width: 52rem) {
		.who p,
		.key {
			display: none;
		}
	}
</style>
