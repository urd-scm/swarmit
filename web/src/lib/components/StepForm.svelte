<!-- A step to change, or a new one for a process. -->
<script lang="ts">
	import { failed, live } from '#lib/live.svelte.ts';
	import {
		draftOf,
		otherSteps,
		sharedBy,
		slug,
		stepSettings,
		stepsSetting
	} from '#lib/settings.ts';
	import type { Factory, Process, Step, TextFile } from '#lib/types.ts';

	let {
		factory,
		process,
		step,
		done
	}: {
		factory: Factory;
		process: Process;
		/** The step to change; none for a new one, which goes last. */
		step?: Step;
		done: (id: string) => void;
	} = $props();

	// What is typed stays, whatever happens to the files meanwhile.
	// svelte-ignore state_referenced_locally
	const was = step;
	let now = $state(draftOf(was));
	let texts = $state.raw<TextFile[] | null>(null);
	let role = $state('');
	let error = $state('');
	let sending = $state(false);
	const others = $derived(was ? [] : otherSteps(factory, process));
	const shared = $derived(was ? sharedBy(factory, process.id, was.id) : []);
	const at = $derived(was ? process.steps.findIndex((s) => s.id === was.id) : process.steps.length);
	const before = $derived(process.steps.slice(0, at));
	const oldRole = $derived(texts?.find((t) => t.path === was?.role)?.text ?? '');

	$effect(() => {
		void live.get<TextFile[]>('texts').then((answer) => {
			if (failed(answer)) error = answer.error;
			else {
				texts = answer;
				role = answer.find((t) => t.path === was?.role)?.text ?? '';
			}
		});
	});

	const WHO = [
		['agent', 'An agent'],
		['command', 'A command'],
		['human', 'You']
	] as const;
	const EFFECTS = [
		['none', 'Nothing'],
		['reversible', 'Something that can be undone'],
		['permanent', "Something that can't be undone"],
		['money', 'It spends money']
	] as const;

	async function save(id: string, set: ReturnType<typeof stepSettings>, path?: string) {
		sending = true;
		const news = path !== undefined && role !== oldRole;
		const answer = await live.send('settings', {
			set,
			texts: news ? [{ path, was: oldRole, now: role }] : []
		});
		sending = false;
		error = failed(answer) ? answer.error : '';
		if (!error) done(id);
	}

	async function write(event: SubmitEvent) {
		event.preventDefault();
		const id = was?.id ?? slug(now.title);
		if (!was && factory.processes.some((p) => p.steps.some((s) => s.id === id))) {
			error = `There is a step named “${id}” already.`;
			return;
		}
		const path = now.does === 'agent' ? (was?.role ?? `roles/${id}.md`) : undefined;
		const set = stepSettings(id, now, was, path);
		const target = now.target.trim();
		if (now.does === 'command' && now.effect !== 'none') {
			if (!factory.targets.some((t) => t.id === target)) {
				set.push({ path: ['target', target, 'about'], value: '' });
			}
		}
		if (!was) set.push(stepsSetting(process, [...process.steps.map((s) => s.id), id]));
		await save(id, set, path);
	}

	const take = (id: string) =>
		save(id, [stepsSetting(process, [...process.steps.map((s) => s.id), id])]);
</script>

{#if others.length > 0}
	<div class="others">
		<p>Take a step the project has:</p>
		{#each others as one (one.id)}
			<button class="button" disabled={sending} onclick={() => void take(one.id)}>
				{one.title}
			</button>
		{/each}
	</div>
	<h3>Or write a new one</h3>
{/if}
<form class="fields" onsubmit={(event) => void write(event)}>
	{#if shared.length > 0}
		<p class="shared">Also in {shared.map((p) => p.id).join(', ')}: it changes there too.</p>
	{/if}
	<label>Name <input type="text" bind:value={now.title} required /></label>
	<fieldset>
		<legend>Who does it</legend>
		{#each WHO as [does, words] (does)}
			<label class="tick">
				<input type="radio" value={does} bind:group={now.does} />{words}
			</label>
		{/each}
	</fieldset>
	<label>What for <input type="text" bind:value={now.about} /></label>
	{#if now.does === 'agent'}
		<label>
			Its instructions
			<textarea rows="8" bind:value={role} disabled={!texts} required></textarea>
		</label>
		{#if factory.agents.length > 1}
			<label>
				Agent
				<select bind:value={now.agent}>
					<option value="">The default one</option>
					{#each factory.agents as one (one.id)}<option value={one.id}>{one.id}</option>{/each}
				</select>
			</label>
		{/if}
		<label class="tick">
			<input type="checkbox" bind:checked={now.changes} />
			<span>It may change files <small>Not for a review: it only reads.</small></span>
		</label>
	{:else if now.does === 'command'}
		<label>Command <input type="text" bind:value={now.run} required spellcheck="false" /></label>
		<label>
			What it changes outside the repository
			<select bind:value={now.effect}>
				{#each EFFECTS as [effect, words] (effect)}<option value={effect}>{words}</option>{/each}
			</select>
		</label>
		{#if now.effect !== 'none'}
			<label>
				Where
				<small>Such as <code>site</code> or <code>store</code>.</small>
				<input type="text" list="targets" bind:value={now.target} required pattern="[\w\-]+" />
			</label>
			<datalist id="targets">
				{#each factory.targets as one (one.id)}<option value={one.id}>{one.about}</option>{/each}
			</datalist>
		{/if}
		{#if now.effect === 'reversible'}
			<label>
				Command that undoes it
				<input type="text" bind:value={now.rollback} required spellcheck="false" />
			</label>
		{:else if now.effect === 'money'}
			<label>
				At most <small>Such as 80 EUR.</small>
				<input type="text" bind:value={now.budget} required />
			</label>
		{/if}
	{/if}
	<label>
		What proves it is done
		<small>Such as <code>tests:pass</code>.</small>
		<input type="text" bind:value={now.gives} required spellcheck="false" />
	</label>
	{#if before.length > 0}
		<label>
			If it fails
			<select bind:value={now.back}>
				{#if !was}<option value="">Do as usual for such a step</option>{/if}
				<option value={was?.id ?? slug(now.title)}>Try it again</option>
				{#each before as one (one.id)}<option value={one.id}>Back to “{one.title}”</option>{/each}
			</select>
		</label>
	{/if}
	{#if now.does !== 'human'}
		<label>
			Minutes it may take
			<input type="number" min="1" max="1440" bind:value={now.minutes} required />
		</label>
	{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<button class="button main" disabled={sending}>{was ? 'Save the step' : 'Add the step'}</button>
</form>

<style>
	.others {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.others p {
		width: 100%;
	}
	h3 {
		margin: 1.5rem 0 0.75rem;
		font-size: 1.125rem;
	}
	.shared {
		color: var(--busy-text);
	}
</style>
