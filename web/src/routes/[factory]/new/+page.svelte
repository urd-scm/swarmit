<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { failed, live } from '#lib/live.svelte.ts';

	const factory = $derived(live.factory);
	const left = $derived(factory?.packages.filter((p) => p.status !== 'done') ?? []);
	let title = $state('');
	let body = $state('');
	let process = $state('');
	let touches = $state('');
	let needs = $state<string[]>([]);
	let error = $state('');
	let sending = $state(false);
	const chosen = $derived(factory?.processes.find((p) => p.id === process));

	async function write(event: SubmitEvent) {
		event.preventDefault();
		sending = true;
		const answer = await live.send<{ id: string }>('packages', {
			title,
			body,
			needs,
			touches: touches.split('\n').flatMap((path) => path.trim() || []),
			process: process || null
		});
		sending = false;
		if (failed(answer)) {
			error = answer.error;
		} else {
			const base = `/${encodeURIComponent(page.params['factory'] ?? '')}`;
			await goto(`${base}?package=${encodeURIComponent(answer.id)}`);
		}
	}
</script>

{#if factory}
	<form onsubmit={(event) => void write(event)}>
		<h2>New package</h2>
		<label>Title <input type="text" bind:value={title} required /></label>
		<label>
			Plan
			<small>What must change, why, and how anyone can tell it is done.</small>
			<textarea rows="8" bind:value={body} required></textarea>
		</label>
		<label>
			Process
			<select bind:value={process}>
				<option value="">Let the project's rules choose</option>
				{#each factory.processes as one (one.id)}<option value={one.id}>{one.id}</option>{/each}
			</select>
			{#if chosen}
				<small>{chosen.about} {chosen.steps.map((s) => s.title).join(', ')}.</small>
			{/if}
		</label>
		<label>
			Paths it may change
			<small>One by line, such as <code>server/login/**</code>. Empty means any.</small>
			<textarea rows="3" bind:value={touches}></textarea>
		</label>
		{#if left.length > 0}
			<fieldset>
				<legend>It needs first</legend>
				{#each left as one (one.id)}
					<label class="need">
						<input type="checkbox" value={one.id} bind:group={needs} />
						{one.title}
					</label>
				{/each}
			</fieldset>
		{/if}
		{#if error}<p class="error" role="alert">It was not written: {error}.</p>{/if}
		<button class="button main" disabled={sending || !live.work?.may_act}>Write the package</button>
		{#if live.work?.standing.working}
			<small>The factory is at work: it starts as soon as it can.</small>
		{/if}
	</form>
{/if}

<style>
	form {
		flex: 1;
		overflow-y: auto;
		padding: 2rem max(1.25rem, calc(50% - 20rem));
		display: flex;
		flex-direction: column;
		align-items: start;
		gap: 1.25rem;
	}
	h2 {
		font-size: 1.625rem;
	}
	label {
		width: 100%;
		font-weight: 700;
	}
	small {
		display: block;
		font-weight: 400;
		color: var(--muted);
	}
	select {
		display: block;
		padding: 0.5rem;
		border: 1px solid var(--slack);
		border-radius: 8px;
		background: var(--surface);
	}
	input[type='text'],
	textarea,
	select {
		margin-top: 0.3rem;
		font-weight: 400;
	}
	fieldset {
		margin: 0;
		padding: 0;
		border: 0;
	}
	legend {
		padding: 0;
		font-weight: 700;
	}
	.need {
		display: flex;
		gap: 0.5rem;
		font-weight: 400;
	}
	.error {
		color: var(--you-text);
	}
</style>
