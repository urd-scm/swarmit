<!-- A folder of this machine, completed as its path is typed. -->
<script lang="ts">
	import { ask, failed } from '#lib/live.svelte.ts';
	import type { Folder } from '#lib/types.ts';

	let { value = $bindable(''), required = false }: { value?: string; required?: boolean } =
		$props();
	const id = $props.id();
	let found = $state.raw<Folder[]>([]);
	let asked = 0;

	async function look() {
		const mine = ++asked;
		const answer = await ask<Folder[]>(`/api/folders?path=${encodeURIComponent(value)}`);
		if (mine === asked && !failed(answer)) found = answer;
	}
</script>

<input
	type="text"
	list={id}
	bind:value
	{required}
	placeholder="~/projects/…"
	spellcheck="false"
	autocapitalize="off"
	autocomplete="off"
	onfocus={() => void look()}
	oninput={() => void look()}
/>
<datalist {id}>
	{#each found as one (one.path)}
		<option value={one.path}>{one.factory ? 'a swarmit project' : ''}</option>
	{/each}
</datalist>
