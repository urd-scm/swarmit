<!-- One package, with room to read what it changes and what its workers say. -->
<script lang="ts">
	import { page } from '$app/state';
	import { processOf } from '#lib/words.ts';
	import About from '#lib/components/About.svelte';
	import Activity from '#lib/components/Activity.svelte';
	import Answer from '#lib/components/Answer.svelte';
	import Diff from '#lib/components/Diff.svelte';
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Change } from '#lib/types.ts';

	const item = $derived(live.factory?.packages.find((p) => p.id === page.params['package']));
	const process = $derived(live.factory && item ? processOf(live.factory, item) : undefined);

	let change = $state.raw<Change | null>(null);
	let error = $state('');
	let chosen = $state<'change' | 'runs' | null>(null);
	// While it runs one wants to see it run; after, what it made.
	const view = $derived(chosen ?? (item?.status === 'running' ? 'runs' : 'change'));

	/** What the last step says of the change, which a diff can't. */
	const told = $derived(item?.log.findLast((entry) => entry.note && entry.result !== 'started'));
	const teller = $derived(process?.steps.find((s) => s.id === told?.step)?.title ?? told?.step);
	const id = $derived(item?.id);
	const events = $derived(item?.log.length);
	$effect(() => {
		void events;
		if (id === undefined || !live.work) return;
		void live.of<Change>(id, 'change').then((answer) => {
			error = failed(answer) ? answer.error : '';
			change = failed(answer) ? null : answer;
		});
	});
</script>

{#if item && process}
	<div class="package">
		<div class="about">
			<h2>{item.title}</h2>
			<Answer {item} {process} />
			<About {item} {process} />
		</div>
		<div class="made">
			<div class="views" role="group" aria-label="Show">
				<button aria-pressed={view === 'change'} onclick={() => (chosen = 'change')}>
					Change{change?.files.length
						? `, ${change.files.length} ${change.files.length === 1 ? 'file' : 'files'}`
						: ''}
				</button>
				<button aria-pressed={view === 'runs'} onclick={() => (chosen = 'runs')}>Runs</button>
			</div>
			{#if !live.work}
				<p>swarmit only shows this project. Start it with <code>swarmit work</code>.</p>
			{:else if view === 'runs'}
				<Activity {item} {process} />
			{:else}{#if told && live.at === null}
					<section class="told">
						<h3>{teller} {told.result}{told.by ? `, by ${told.by}` : ''}</h3>
						<p>{told.note}</p>
					</section>
				{/if}{#if error}
					<p role="alert">The change can't be read: {error}</p>
				{:else if change?.files.length}
					<Diff {change} />
				{:else if change}
					<p class="none">It has changed no file.</p>
				{/if}{/if}
		</div>
	</div>
{:else}
	<p class="missing">No package has this name.</p>
{/if}

<style>
	.package {
		flex: 1;
		min-width: 0;
		display: grid;
		grid-template-columns: minmax(20rem, 27rem) minmax(0, 1fr);
	}
	.about {
		overflow-y: auto;
		padding: 1.5rem;
		background: var(--surface);
		border-top: 1px solid var(--rule);
	}
	h2 {
		margin-bottom: 1rem;
		font-size: 1.625rem;
		line-height: 1.15;
		letter-spacing: -0.01em;
		text-wrap: balance;
	}
	.made {
		display: flex;
		flex-direction: column;
		overflow-y: auto;
		padding: 1rem 1.5rem 1.5rem;
	}
	.made > :global(*) {
		flex-shrink: 0;
	}
	.made > :global(.said) {
		flex-shrink: 1;
	}
	.views {
		display: flex;
		gap: 0.25rem;
		margin-bottom: 1rem;
	}
	.views button {
		padding: 0.4rem 0.9rem;
		border: 0;
		border-radius: 8px;
		background: none;
		cursor: pointer;
	}
	.views button:hover {
		background: var(--surface);
	}
	.views button[aria-pressed='true'] {
		background: var(--text);
		color: var(--surface);
	}
	.told {
		margin-bottom: 1rem;
		padding: 0 0.25rem;
	}
	.told h3 {
		font-size: 1.0625rem;
	}
	.told p {
		max-width: 46rem;
		max-height: 18rem;
		overflow: auto;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.none {
		color: var(--muted);
	}
	.missing {
		padding: 2rem;
	}
	@media (max-width: 52rem) {
		.package {
			display: block;
			overflow-y: auto;
		}
		.about,
		.made {
			overflow: visible;
		}
		.made > :global(.said) {
			max-height: 70vh;
		}
	}
</style>
