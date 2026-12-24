<!-- A package as a person writes it, new or already there. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { failed, live, type Failure } from '#lib/live.svelte.ts';
	import type { Draft, Factory, Package } from '#lib/types.ts';

	let {
		factory,
		item,
		send,
		children
	}: {
		factory: Factory;
		/** The package to change; none for a new one. */
		item?: Package;
		send: (draft: Draft) => Promise<unknown>;
		/** The button, and what goes with it. */
		children: Snippet<[boolean]>;
	} = $props();

	// What is typed stays, whatever happens to the files meanwhile.
	// svelte-ignore state_referenced_locally
	const was = item;
	let title = $state(was?.title ?? '');
	let body = $state(was?.body.trim() ?? '');
	let process = $state(was?.process ?? '');
	let touches = $state(was?.touches.join('\n') ?? '');
	let needs = $state<string[]>([...(was?.needs ?? [])]);
	let error = $state('');
	let sending = $state(false);
	const chosen = $derived(factory.processes.find((p) => p.id === process));
	const others = $derived(
		factory.packages.filter(
			(p) => p.id !== was?.id && (p.status !== 'done' || was?.needs.includes(p.id))
		)
	);

	async function write(event: SubmitEvent) {
		event.preventDefault();
		sending = true;
		const answer = (await send({
			title,
			body,
			needs,
			touches: touches.split('\n').flatMap((path) => path.trim() || []),
			process: process || null
		})) as Failure | null;
		sending = false;
		error = failed(answer) ? answer.error : '';
	}
</script>

<form class="sheet" onsubmit={(event) => void write(event)}>
	<h2>{was ? 'Change this package' : 'New package'}</h2>
	<label>Title <input type="text" bind:value={title} required /></label>
	<label>
		Plan
		<small>What must change, why, and how anyone can tell it is done.</small>
		<textarea rows="8" bind:value={body} required></textarea>
	</label>
	{#if !was || was.log.length === 0}
		<label>
			Process
			<select bind:value={process}>
				{#if !was}<option value="">Let the project's rules choose</option>{/if}
				{#each factory.processes as one (one.id)}<option value={one.id}>{one.id}</option>{/each}
			</select>
			{#if chosen}
				<small>{chosen.about} {chosen.steps.map((s) => s.title).join(', ')}.</small>
			{/if}
		</label>
	{/if}
	<label>
		Paths it may change
		<small>One by line, such as <code>server/login/**</code>. Empty means any.</small>
		<textarea rows="3" bind:value={touches}></textarea>
	</label>
	{#if others.length > 0}
		<fieldset>
			<legend>It needs first</legend>
			{#each others as one (one.id)}
				<label class="tick">
					<input type="checkbox" value={one.id} bind:group={needs} />
					{one.title}
				</label>
			{/each}
		</fieldset>
	{/if}
	{#if error}<p class="error" role="alert">It was not written: {error}.</p>{/if}
	{@render children(sending || !live.work?.may_act)}
</form>
