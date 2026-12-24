<!-- The map: every package as a thread, joined to what it needs. -->
<script lang="ts">
	import { page } from '$app/state';
	import Canvas from '#lib/components/Canvas.svelte';
	import Panel from '#lib/components/Panel.svelte';
	import Thread from '#lib/components/Thread.svelte';
	import Trace from '#lib/components/Trace.svelte';
	import { family, place } from '#lib/graph.ts';
	import { live } from '#lib/live.svelte.ts';
	import type { Package, Status } from '#lib/types.ts';
	import { STATES, standing, stepsOf, when } from '#lib/words.ts';

	const NODE = 216;
	const TALL = 100;
	const factory = $derived(live.factory);
	const packages = $derived(factory?.packages ?? []);
	const graph = $derived(place(packages, { node: NODE, gap: 84, row: 112, lane: 26 }));
	const byId = $derived(new Map(packages.map((p) => [p.id, p])));

	const nodes = $derived(
		graph.nodes.flatMap(({ id, x, y }) => {
			const item = byId.get(id);
			return item ? [{ item, x, y }] : [];
		})
	);

	const chosen = $derived(byId.get(page.url.searchParams.get('package') ?? ''));
	const process = $derived(factory?.processes.find((p) => p.id === chosen?.process));
	let only = $state<Status | null>(null);
	const counts = $derived(
		STATES.map((s) => ({ ...s, count: packages.filter((p) => p.status === s.status).length }))
	);
	const lit = $derived(
		chosen
			? family(packages, chosen.id)
			: only
				? new Set(packages.filter((p) => p.status === only).map((p) => p.id))
				: null
	);

	const middle = (id: string) => {
		const node = graph.nodes.find((n) => n.id === id);
		return node ? { x: node.x + NODE / 2, y: node.y } : null;
	};
	const focus = $derived(chosen ? middle(chosen.id) : null);
	const home = $derived.by(() => {
		const active = packages
			.filter((p) => p.status === 'running' || p.status === 'waiting')
			.map((p) => middle(p.id))
			.filter((at) => at !== null);
		const x = active.reduce((sum, at) => sum + at.x, 0) / active.length;
		const y = active.reduce((sum, at) => sum + at.y, 0) / active.length;
		return active.length ? { x, y } : { x: 0, y: graph.height / 2 };
	});
	const finished = (item: Package | undefined) => item?.status === 'done';
</script>

<svelte:window
	onkeydown={(event: KeyboardEvent) => {
		if (event.key === 'Escape') only = null;
	}}
/>

<div class="map">
	{#if packages.length === 0}
		<p class="empty">
			No package yet. Write the first one as a file in <code>packages/</code>, and it appears here.
		</p>
	{:else}
		<Canvas width={graph.width} height={graph.height} label="Map of the packages" {focus} {home}>
			<svg class="threads" width={graph.width} height={graph.height} aria-hidden="true">
				{#each graph.threads as thread (thread.from + ' ' + thread.to)}
					<g class={{ dim: lit && !(lit.has(thread.from) && lit.has(thread.to)) }}>
						{#if byId.get(thread.from)?.longest && byId.get(thread.to)?.longest}<path
								class="longest"
								d={thread.path}
							/>{/if}
						<path class={finished(byId.get(thread.from)) ? 'woven' : 'slack'} d={thread.path} />
					</g>
				{/each}
			</svg>
			{#each nodes as { item, x, y } (item.id)}
				{#if factory}
					<a
						class={[
							'node',
							item.status,
							{ dim: lit && !lit.has(item.id), chosen: item.id === chosen?.id }
						]}
						href="?package={encodeURIComponent(item.id)}"
						data-sveltekit-noscroll
						data-sveltekit-keepfocus
						style:left="{x}px"
						style:top="{y - TALL / 2}px"
						style:height="{TALL}px"
						style:width="{NODE}px"
					>
						<span class="title">{item.title}</span>
						<Thread {item} steps={stepsOf(factory, item)} width={NODE} />
						<span class="standing">{standing(factory, item)}</span>
					</a>
				{/if}
			{/each}
		</Canvas>
	{/if}
	<div class="states" role="group" aria-label="Show only">
		{#each counts as { status, label, count } (status)}
			{#if count > 0}
				<button
					type="button"
					class={status}
					aria-pressed={only === status}
					onclick={() => (only = only === status ? null : status)}
				>
					<b>{count}</b>
					{status === 'waiting' && count === 1 ? 'waits for you' : label}
				</button>
			{/if}
		{/each}
	</div>
</div>

{#if chosen && process && factory}
	<Panel title={chosen.title} close={page.url.pathname}>
		<div class="explain">
			{#each chosen.explain as line, i (i)}<p>{line}</p>{/each}
		</div>
		<Trace item={chosen} {process} />
		{#if chosen.body}
			<h3>Plan</h3>
			<p class="body">{chosen.body}</p>
		{/if}
		{#if chosen.touches.length > 0}
			<h3>May change</h3>
			<ul class="paths">
				{#each chosen.touches as path (path)}<li>{path}</li>{/each}
			</ul>
		{/if}
		{#if chosen.log.length > 0}
			<h3>History</h3>
			<ol class="log">
				{#each [...chosen.log].reverse() as entry, i (i)}
					<li>
						<time datetime={entry.at}>{when(entry.at)}</time>
						<span>
							{process.steps.find((s) => s.id === entry.step)?.title ?? entry.step}
							{entry.result}{entry.by ? `, by ${entry.by}` : ''}{#if entry.note}<em>
									{entry.note}
								</em>{/if}
						</span>
					</li>
				{/each}
			</ol>
		{/if}
	</Panel>
{/if}

<style>
	.map {
		position: relative;
		flex: 1;
		min-width: 0;
	}
	.empty {
		padding: 3rem;
		max-width: 34rem;
	}
	.threads {
		position: absolute;
		overflow: visible;
	}
	.threads path {
		fill: none;
		stroke: var(--slack);
		stroke-width: 2;
	}
	.threads .woven {
		stroke: var(--done);
		stroke-width: 7;
	}
	.threads .longest {
		stroke: var(--text);
		stroke-width: 7;
		opacity: 0.22;
	}
	.threads g,
	.node {
		transition: opacity 0.2s;
	}
	.dim {
		opacity: 0.2;
	}
	/* The thread is at the middle of the node, where the threads of its needs arrive. */
	.node {
		position: absolute;
		text-decoration: none;
	}
	.node :global(svg) {
		position: absolute;
		top: calc(50% - 14px);
	}
	.title,
	.standing {
		position: absolute;
		left: 0;
		right: 0;
	}
	.title {
		bottom: calc(50% + 14px);
		font-weight: 700;
		line-height: 1.2;
		text-wrap: balance;
	}
	.standing {
		top: calc(50% + 14px);
		font-size: 0.875rem;
		line-height: 1.25;
		color: var(--muted);
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}
	.node:hover .title,
	.chosen .title {
		text-decoration: underline;
		text-decoration-thickness: 2px;
		text-underline-offset: 3px;
	}
	.done .standing {
		color: var(--done-text);
	}
	.running .standing {
		color: var(--busy-text);
	}
	.waiting .standing {
		color: var(--you-text);
		font-weight: 700;
	}
	.states {
		position: absolute;
		top: 0.75rem;
		left: 1rem;
		right: 1rem;
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		pointer-events: none;
	}
	@media (max-width: 40rem) {
		.states {
			flex-wrap: nowrap;
			overflow-x: auto;
			right: 0;
			pointer-events: auto;
		}
		.states button {
			flex: none;
		}
	}
	.states button {
		pointer-events: auto;
		padding: 0.3rem 0.8rem;
		border: 2px solid transparent;
		border-radius: 99px;
		background: var(--surface);
		cursor: pointer;
	}
	.states button:hover {
		border-color: var(--slack);
	}
	.states button[aria-pressed='true'] {
		border-color: var(--text);
	}
	.states .waiting b {
		color: var(--you-text);
	}
	.states .running b {
		color: var(--busy-text);
	}
	.states .done b {
		color: var(--done-text);
	}
	.explain {
		margin-bottom: 1rem;
	}
	.explain p + p {
		margin-top: 0.35rem;
	}
	h3 {
		margin: 1.5rem 0 0.35rem;
		font-size: 1rem;
	}
	.body {
		white-space: pre-wrap;
	}
	.paths,
	.log {
		list-style: none;
	}
	.paths li {
		overflow-wrap: anywhere;
	}
	.log li {
		display: grid;
		grid-template-columns: 7rem 1fr;
		gap: 0.5rem;
		padding: 0.25rem 0;
		font-size: 0.9375rem;
	}
	time {
		color: var(--muted);
		font-variant-numeric: tabular-nums;
	}
	em {
		display: block;
		color: var(--muted);
		font-style: normal;
	}
</style>
