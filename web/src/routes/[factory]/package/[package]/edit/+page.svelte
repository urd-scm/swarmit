<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Draft from '#lib/components/Draft.svelte';
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Draft as Drafted } from '#lib/types.ts';

	const id = $derived(page.params['package'] ?? '');
	const item = $derived(live.factory?.packages.find((p) => p.id === id));
	const back = $derived(
		`/${encodeURIComponent(page.params['factory'] ?? '')}/package/${encodeURIComponent(id)}`
	);
	/** What the form began with, to tell if the file changed since. */
	let was = $state.raw<Drafted | null>(null);
	$effect(() => {
		if (item && !was) {
			const { title, body, needs, touches } = item;
			was = { title, body, needs, touches, process: null };
		}
	});

	async function send(now: Drafted) {
		const answer = await live.send(`packages/${encodeURIComponent(id)}/edit`, { was, now });
		if (!failed(answer)) await goto(back);
		return answer;
	}
</script>

{#if live.factory && item}
	<Draft factory={live.factory} {item} {send}>
		{#snippet children(off)}
			<span class="row">
				<button class="button main" disabled={off}>Save the package</button>
				<a class="button" href={back}>Leave it as it is</a>
			</span>
			{#if item.log.length > 0}
				<small>It has begun: the next agent reads the new plan, and what is made stays.</small>
			{/if}
		{/snippet}
	</Draft>
{:else if live.factory}
	<p class="sheet">No package is named "{id}".</p>
{/if}

<style>
	.row {
		display: flex;
		gap: 0.5rem;
	}
</style>
