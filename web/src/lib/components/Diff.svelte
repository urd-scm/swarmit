<!-- A package's change, file by file. -->
<script lang="ts">
	import { lines } from '#lib/diff.ts';
	import type { Change } from '#lib/types.ts';

	let { change }: { change: Change } = $props();
	const SIGNS = { same: ' ', added: '+', removed: '−', gap: '' };
	const files = $derived.by(() => {
		const all = lines(change.patch);
		return change.files.map((file, i) => ({ ...file, lines: all[i] ?? [] }));
	});
</script>

{#each files as file (file.path)}
	<!-- A file too long to be read at a glance is opened by choice. -->
	<details open={file.lines.length < 500}>
		<summary>
			<b>{file.path}</b>
			{#if file.added === null}
				<span>not text</span>
			{:else}
				<span class="plus">+{file.added}</span> <span class="minus">−{file.removed}</span>
			{/if}
		</summary>
		<table>
			<tbody>
				{#each file.lines as line, i (i)}
					<tr class={line.kind}>
						<td class="number">{line.before ?? ''}</td>
						<td class="number">{line.after ?? ''}</td>
						<td class="sign">{SIGNS[line.kind]}</td>
						<td class="text">{line.text}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</details>
{/each}

<style>
	details {
		margin-bottom: 1rem;
		border-radius: 10px;
		background: var(--surface);
		overflow: clip;
	}
	summary {
		position: sticky;
		top: 0;
		padding: 0.6rem 1rem;
		background: var(--surface);
		cursor: pointer;
		overflow-wrap: anywhere;
	}
	.plus {
		color: var(--done-text);
	}
	.minus {
		color: var(--you-text);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font:
			0.8125rem/1.55 ui-monospace,
			monospace;
		tab-size: 4;
	}
	td {
		padding: 0 0.4rem;
		vertical-align: top;
	}
	.text {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.number {
		width: 1%;
		text-align: right;
		color: var(--muted);
		user-select: none;
	}
	.sign {
		width: 1%;
		user-select: none;
	}
	.added {
		background: color-mix(in srgb, var(--done) 18%, transparent);
	}
	.removed {
		background: color-mix(in srgb, var(--you) 16%, transparent);
	}
	.gap td {
		padding-block: 0.3rem;
		color: var(--muted);
		background: var(--ground);
	}
</style>
