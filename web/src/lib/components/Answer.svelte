<!-- What a person can say of a package where it is now. -->
<script lang="ts">
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Act, Package, Process } from '#lib/types.ts';

	let { item, process }: { item: Package; process: Process } = $props();

	const step = $derived(process.steps[item.step]);
	const back = $derived(process.steps.find((s) => s.id === step?.back));
	const final = $derived(step?.effect === 'permanent' || step?.effect === 'money');
	const asks = $derived(item.status === 'waiting' || item.status === 'stuck');
	const runs = $derived(live.work?.standing.going.includes(item.id) ?? false);

	let note = $state('');
	let error = $state('');
	let sending = $state(false);
	const said = $derived(note.trim() || null);

	async function say(act: Act) {
		sending = true;
		const answer = await live.act(item.id, act);
		sending = false;
		error = failed(answer) ? answer.error : '';
		if (!error) note = '';
	}
</script>

{#if live.work && live.at === null && step && item.status !== 'done'}
	<section class={{ asks }} aria-label="Your answer">
		{#if !live.work.may_act}
			<p>To act, open the address swarmit printed when it started.</p>
		{:else if asks}
			<h3>{item.status === 'waiting' ? step.title : `"${step.title}" is stuck`}</h3>
			{#if item.status === 'waiting' && step.about}<p>{step.about}</p>{/if}
			<label>
				What to change or remember
				<textarea rows="3" bind:value={note}></textarea>
			</label>
			<div class="buttons">
				{#if item.status === 'waiting'}
					<button
						class="button main"
						disabled={sending}
						onclick={() => void say({ do: 'approve', note: said })}
					>
						Approve
					</button>
				{:else}
					<button
						class={['button', { main: !final }]}
						disabled={sending}
						onclick={() => void say({ do: 'retry', note: said })}
					>
						{final ? 'Do it again' : 'Try again'}
					</button>
					{#if final}
						<button class="button" disabled={sending} onclick={() => void say({ do: 'happened' })}>
							It did happen: go on
						</button>
					{/if}
				{/if}
				{#if back && back.id !== step.id}
					<button
						class="button"
						disabled={sending || !said}
						title={said ? undefined : 'Say first what must change'}
						onclick={() => void say({ do: 'back', note })}
					>
						Send back to "{back.title}"
					</button>
				{/if}
			</div>
		{:else}
			<div class="buttons">
				{#if runs}
					<button class="button" disabled={sending} onclick={() => void say({ do: 'stop' })}>
						Stop this step
					</button>
				{:else if item.status === 'paused'}
					<button class="button main" disabled={sending} onclick={() => void say({ do: 'resume' })}>
						Go on with it
					</button>
				{:else if item.status !== 'running'}
					<button
						class="button"
						disabled={sending}
						onclick={() => void say({ do: 'pause', note: null })}
					>
						Pause it
					</button>
				{/if}
			</div>
		{/if}
		{#if error}<p class="error" role="alert">This was not done: {error}.</p>{/if}
	</section>
{/if}

<style>
	section {
		margin-bottom: 1.25rem;
	}
	.asks {
		padding: 1rem;
		border: 2px solid var(--you);
		border-radius: 10px;
	}
	h3 {
		font-size: 1.125rem;
	}
	label {
		display: block;
		margin: 0.6rem 0;
		font-size: 0.9375rem;
		color: var(--muted);
	}
	textarea {
		margin-top: 0.25rem;
		color: var(--text);
	}
	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.error {
		margin-top: 0.6rem;
		color: var(--you-text);
	}
</style>
