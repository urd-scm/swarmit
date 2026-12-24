<script lang="ts">
	import { goto } from '$app/navigation';
	import { live } from '#lib/live.svelte.ts';

	$effect(() => {
		const first = live.list[0];
		if (first) void goto(`/${encodeURIComponent(first.id)}`, { replaceState: true });
	});
</script>

<svelte:head><title>swarmit</title></svelte:head>

{#if live.lost}<p>swarmit is not answering. Is <code>swarmit map</code> still running?</p>{/if}

<style>
	p {
		padding: 2rem;
	}
</style>
