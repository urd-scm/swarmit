<!-- All the packages of a project as one thread: what is woven, then what is in someone's
     hands, then what is left. -->
<script lang="ts">
	import type { Status } from '#lib/types.ts';

	let { packages }: { packages: Status[] } = $props();
	const ORDER: Status[] = [
		'done',
		'running',
		'waiting',
		'stuck',
		'ready',
		'held',
		'blocked',
		'paused'
	];
	const sorted = $derived(packages.toSorted((a, b) => ORDER.indexOf(a) - ORDER.indexOf(b)));
</script>

<span class="weave" aria-hidden="true">
	{#each sorted as status, i (i)}<i class={status}></i>{/each}
</span>

<style>
	.weave {
		display: flex;
		align-items: center;
		height: 14px;
	}
	i {
		flex: 0 1 2.5rem;
		min-width: 3px;
		height: 2px;
		background: var(--slack);
	}
	.done {
		height: 7px;
		background: var(--done);
	}
	.running,
	.waiting,
	.stuck {
		height: 14px;
		border-radius: 7px;
		margin-inline: 1px;
		background: var(--you);
	}
	.running {
		background: var(--busy);
	}
	.ready {
		height: 4px;
		background: var(--text);
	}
</style>
