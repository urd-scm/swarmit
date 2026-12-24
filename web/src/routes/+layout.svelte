<script lang="ts">
	import '../app.css';
	import { onMount, type Snippet } from 'svelte';
	import { live } from '#lib/live.svelte.ts';

	let { children }: { children: Snippet } = $props();

	onMount(() => live.follow());
</script>

{@render children()}
