<!-- A process to change, or a new one. -->
<script lang="ts">
	import { failed, live } from '#lib/live.svelte.ts';
	import { slug } from '#lib/settings.ts';
	import type { Factory, Process, Setting } from '#lib/types.ts';

	let {
		factory,
		process,
		done
	}: { factory: Factory; process?: Process; done: (id: string | null) => void } = $props();
	// svelte-ignore state_referenced_locally
	const was = process;
	let name = $state('');
	let about = $state(was?.about ?? '');
	let first = $state('');
	let error = $state('');
	let sending = $state(false);
	const steps = $derived([
		...new Map(factory.processes.flatMap((p) => p.steps).map((s) => [s.id, s])).values()
	]);

	async function save(id: string | null, set: Setting[]) {
		sending = true;
		const answer = await live.send('settings', { set });
		sending = false;
		error = failed(answer) ? answer.error : '';
		if (!error) done(id);
	}

	async function write(event: SubmitEvent) {
		event.preventDefault();
		const id = was?.id ?? slug(name);
		if (!was && factory.processes.some((p) => p.id === id)) {
			error = `There is a process named “${id}” already.`;
			return;
		}
		const set: Setting[] = [{ path: ['process', id, 'about'], value: about.trim() }];
		if (!was) set.push({ path: ['process', id, 'steps'], value: [first] });
		await save(id, set);
	}
</script>

<form class="fields" onsubmit={(event) => void write(event)}>
	{#if !was}<label>Name <input type="text" bind:value={name} required /></label>{/if}
	<label>When to use it <textarea rows="3" bind:value={about}></textarea></label>
	{#if !was}
		<label>
			First step
			<select bind:value={first} required>
				{#each steps as one (one.id)}<option value={one.id}>{one.title}</option>{/each}
			</select>
			<small>Add the others once it is drawn.</small>
		</label>
	{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<button class="button main" disabled={sending}>
		{was ? 'Save the process' : 'Add the process'}
	</button>
	{#if was}
		<button
			type="button"
			class="button"
			disabled={sending}
			onclick={() => void save(null, [{ path: ['process', was.id], value: null }])}
		>
			Remove this process
		</button>
		<small>Packages that began it go on with it to their end.</small>
	{/if}
</form>
