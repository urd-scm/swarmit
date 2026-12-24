<!-- The work of the whole factory: how much of it runs, what is left of the subscriptions,
     and the switch. -->
<script lang="ts">
	import { live } from '#lib/live.svelte.ts';
	import type { Work } from '#lib/types.ts';
	import { beadOf, when } from '#lib/words.ts';

	let { work, base }: { work: Work; base: string } = $props();
	const now = $derived(work.standing);
	const busy = $derived(now.going.length);
	const asks = $derived(live.factory?.packages.filter((p) => beadOf(p) === 'waiting').length ?? 0);
	const words = $derived(
		busy > 0
			? `${busy} of ${now.workers} at work${now.working ? '' : ', then it stops'}`
			: asks > 0
				? `Waits for you${now.working ? '' : ', and starts nothing'}`
				: now.working
					? 'Nothing left to start'
					: 'Not working'
	);
</script>

<div class="control">
	<span class="slots" aria-hidden="true">
		{#each { length: Math.max(now.workers, busy) }, i (i)}
			<i class={{ busy: i < busy }}></i>
		{/each}
	</span>
	<span role="status">{words}</span>
	{#if work.may_act}
		<button
			class={['button', { main: !now.working }]}
			onclick={() => void live.send('work', { working: !now.working })}
		>
			{now.working ? 'Pause work' : 'Start work'}
		</button>
		<a class="button" href="{base}/new">New package</a>
	{/if}
	{#each now.quota as one (one.name)}
		<span class="quota" title="{one.name}, starts again {when(one.resets)}">
			<span class="name">{one.name} {Math.round(one.used * 100)}%</span>
			<span class="bar">
				<i class={{ much: one.used > 0.8 }} style:width="{one.used * 100}%"></i>
			</span>
		</span>
	{/each}
</div>

<style>
	.control {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
	}
	.slots {
		display: flex;
		gap: 4px;
	}
	.slots i {
		width: 12px;
		height: 12px;
		border: 2px solid var(--slack);
		border-radius: 50%;
	}
	.slots .busy {
		border-color: var(--busy);
		background: var(--busy);
	}
	.button {
		padding: 0.3rem 0.8rem;
	}
	.quota {
		font-size: 0.8125rem;
		color: var(--muted);
	}
	.name {
		display: block;
		line-height: 1.2;
	}
	.bar {
		display: block;
		height: 4px;
		margin-top: 2px;
		border-radius: 2px;
		background: var(--rule);
		overflow: hidden;
	}
	.bar i {
		display: block;
		height: 100%;
		background: var(--muted);
	}
	.bar .much {
		background: var(--you);
	}
	@media (max-width: 70rem) {
		.quota {
			display: none;
		}
	}
</style>
