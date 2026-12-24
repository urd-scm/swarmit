<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Folder from '#lib/components/Folder.svelte';
	import Weave from '#lib/components/Weave.svelte';
	import { ask, failed, live, post } from '#lib/live.svelte.ts';
	import type { Status } from '#lib/types.ts';
	import { STATES } from '#lib/words.ts';

	interface Start {
		works: boolean;
		may_act: boolean;
		templates: { name: string; about: string }[];
	}
	let begin = $state.raw<Start | null>(null);
	$effect(() => {
		void ask<Start>('/api/start').then((answer) => {
			if (!failed(answer)) begin = answer;
		});
	});

	const empty = $derived(live.listed && live.list.length === 0);
	const adding = $derived(page.url.searchParams.get('add') ?? (empty ? 'create' : null));
	let folder = $state('');
	let name = $state('');
	let template = $state('software');
	let apart = $state(false);
	let repository = $state('');
	let error = $state('');
	let sending = $state(false);

	const words = (packages: Status[]) => {
		const said = STATES.flatMap(({ status, label }) => {
			const count = packages.filter((p) => p === status).length;
			if (count === 0) return [];
			return `${count} ${status === 'waiting' && count === 1 ? 'waits for you' : label}`;
		});
		return said.length > 0 ? said.join(', ') : 'No package yet';
	};

	async function add(event: SubmitEvent) {
		event.preventDefault();
		sending = true;
		const answer =
			adding === 'open'
				? await post<{ id: string }>('/api/projects/open', { folder })
				: await post<{ id: string }>('/api/projects', {
						folder,
						name,
						template,
						repository: apart ? repository : null
					});
		sending = false;
		if (failed(answer)) error = answer.error;
		else await goto(`/${encodeURIComponent(answer.id)}`);
	}

	async function close(id: string) {
		const answer = await post(`/api/factories/${encodeURIComponent(id)}/close`, {});
		error = failed(answer) ? answer.error : '';
	}
</script>

<svelte:head><title>Projects, swarmit</title></svelte:head>

<header>
	<h1>swarmit</h1>
	{#if begin?.may_act}
		<nav aria-label="Add a project">
			<a class="button main" href="/?add=create">Start a project</a>
			<a class="button" href="/?add=open">Open a folder</a>
		</nav>
	{/if}
</header>

{#if live.lost}
	<p class="notice" role="status">
		swarmit is not answering. Is it still running in your terminal?
	</p>
{/if}

<main>
	{#if begin?.may_act && adding}
		<form class="sheet" onsubmit={(event) => void add(event)}>
			{#if adding === 'open'}
				<h2>Open a folder</h2>
				<label>
					Folder
					<small>One that has a <code>factory.toml</code>.</small>
					<Folder bind:value={folder} required />
				</label>
			{:else}
				<h2>Start a project</h2>
				<label>Name <input type="text" bind:value={name} required /></label>
				<label>
					Folder
					<small>A new one, or the repository you already have.</small>
					<Folder bind:value={folder} required />
				</label>
				<fieldset>
					<legend>Start from</legend>
					{#each begin.templates as one (one.name)}
						<label class="tick">
							<input type="radio" value={one.name} bind:group={template} />
							<span>{one.name}<small>{one.about}</small></span>
						</label>
					{/each}
				</fieldset>
				<label class="tick">
					<input type="checkbox" bind:checked={apart} />
					<span>
						Its code is in another folder
						<small>The plans can then stay private while the code is public.</small>
					</span>
				</label>
				{#if apart}
					<label>
						Folder of the code
						<small>A git repository with at least one commit.</small>
						<Folder bind:value={repository} required />
					</label>
				{/if}
			{/if}
			{#if error}<p class="error" role="alert">{error}</p>{/if}
			<span class="row">
				<button class="button main" disabled={sending}>
					{adding === 'open' ? 'Open it' : 'Start it'}
				</button>
				{#if !empty}<a class="button" href="/">Cancel</a>{/if}
			</span>
			{#if adding !== 'open'}
				<small>
					This writes a <code>factory.toml</code>, its roles and a first package, and commits them.
					Nothing starts working yet.
				</small>
			{/if}
		</form>
	{:else}
		{#if error}<p class="error" role="alert">It was not closed: {error}.</p>{/if}
		{#if empty}
			<p>
				{begin?.works
					? 'No project is open. To add one, open the address swarmit printed: it holds the key.'
					: 'No project is shown.'}
			</p>
		{/if}
		<ul>
			{#each live.list as one (one.id)}
				<li>
					<a href="/{encodeURIComponent(one.id)}">
						<h2>{one.name}</h2>
						{#if one.about}<span>{one.about}</span>{/if}
						<Weave packages={one.packages} />
						<span class="state">
							{#if one.error}
								Its factory.toml can't be read
							{:else}
								{words(one.packages)}{one.working ? '. At work' : ''}
							{/if}
						</span>
						<small>{one.folder}</small>
					</a>
					{#if begin?.may_act}
						<button
							class="button"
							title="Take it off this list. Its files stay."
							aria-label="Close {one.name}"
							onclick={() => void close(one.id)}
						>
							Close
						</button>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</main>

<style>
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		padding: 0.75rem max(1.25rem, calc(50% - 27rem));
		background: var(--surface);
	}
	h1 {
		font-size: 1.375rem;
		letter-spacing: -0.015em;
	}
	nav,
	.row {
		display: flex;
		gap: 0.5rem;
	}
	.notice {
		padding: 0.6rem max(1.25rem, calc(50% - 27rem));
		border-top: 1px solid var(--rule);
		background: var(--surface);
	}
	main > ul,
	main > p {
		margin: 2rem max(1.25rem, calc(50% - 27rem));
	}
	ul {
		list-style: none;
	}
	li {
		display: flex;
		align-items: start;
		gap: 1rem;
		padding: 1.5rem 0;
	}
	li + li {
		border-top: 1px solid var(--rule);
	}
	li a {
		flex: 1;
		min-width: 0;
		display: grid;
		gap: 0.35rem;
		text-decoration: none;
	}
	li h2 {
		font-size: 1.5rem;
		line-height: 1.2;
	}
	li a:hover h2 {
		text-decoration: underline;
	}
	li small {
		color: var(--muted);
		overflow-wrap: anywhere;
	}
	.state {
		font-weight: 650;
	}
</style>
