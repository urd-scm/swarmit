<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Draft from '#lib/components/Draft.svelte';
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Draft as Drafted } from '#lib/types.ts';

	async function send(draft: Drafted) {
		const answer = await live.send<{ id: string }>('packages', draft);
		if (!failed(answer)) {
			const base = `/${encodeURIComponent(page.params['factory'] ?? '')}`;
			await goto(`${base}?package=${encodeURIComponent(answer.id)}`);
		}
		return answer;
	}
</script>

{#if live.factory}
	<Draft factory={live.factory} {send}>
		{#snippet children(off)}
			<button class="button main" disabled={off}>Write the package</button>
			{#if live.work?.standing.working}
				<small>The factory is at work: it starts as soon as it can.</small>
			{/if}
		{/snippet}
	</Draft>
{/if}
