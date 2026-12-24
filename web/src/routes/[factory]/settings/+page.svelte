<!-- What the project is and how much it may do at once; then its files, for all the rest. -->
<script lang="ts">
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Setting, TextFile } from '#lib/types.ts';

	let texts = $state.raw<TextFile[]>([]);
	let path = $state('factory.toml');
	let text = $state('');
	let error = $state('');
	let said = $state('');
	const shown = $derived(texts.find((t) => t.path === path));

	async function load() {
		const answer = await live.get<TextFile[]>('texts');
		if (failed(answer)) error = answer.error;
		else {
			texts = answer;
			text = answer.find((t) => t.path === path)?.text ?? '';
		}
	}
	$effect(() => {
		if (live.work?.may_act) void load();
	});

	const FIELDS = [
		{ key: ['project', 'name'], label: 'Name', of: () => live.factory?.name },
		{ key: ['project', 'about'], label: 'What it is', of: () => live.factory?.about },
		{
			key: ['project', 'base'],
			label: 'Branch the work lands on',
			small: 'Empty means the one checked out.',
			of: () => live.factory?.base
		},
		{
			key: ['project', 'setup'],
			label: 'Command that prepares each copy',
			small: 'Such as npm ci.',
			of: () => live.factory?.setup
		},
		{
			key: ['limits', 'workers'],
			label: 'Steps at once',
			number: true,
			of: () => live.factory?.workers
		},
		{
			key: ['limits', 'waiting'],
			label: 'Packages that may wait for you',
			small: 'Nothing new starts beyond that. Empty means no limit.',
			number: true,
			of: () => live.factory?.waiting_limit
		},
		{
			key: ['limits', 'attempts'],
			label: 'Failures in a row before you are asked',
			number: true,
			of: () => live.factory?.attempts
		}
	];

	async function send(settings: object) {
		const answer = await live.send('settings', settings);
		error = failed(answer) ? answer.error : '';
		said = error ? '' : 'Saved.';
		if (!error) await load();
	}

	function fields(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
		event.preventDefault();
		const form = new FormData(event.currentTarget);
		const set = FIELDS.flatMap(({ key, number, of }): Setting | Setting[] => {
			const given = form.get(key.join('.'));
			const typed = typeof given === 'string' ? given.trim() : '';
			if (typed === String(of() ?? '')) return [];
			return { path: key, value: typed === '' ? null : number ? Number(typed) : typed };
		});
		void send({ set });
	}
</script>

{#if live.work?.may_act}
	<div class="settings">
		<form class="fields" onsubmit={fields}>
			<h2>Settings</h2>
			{#each FIELDS as { key, label, small, number, of } (label)}
				<label>
					{label}
					{#if small}<small>{small}</small>{/if}
					<input
						type={number ? 'number' : 'text'}
						min="1"
						name={key.join('.')}
						value={of() ?? ''}
						required={key[1] === 'name'}
					/>
				</label>
			{/each}
			<button class="button main">Save the settings</button>
		</form>
		<form
			class="fields files"
			onsubmit={(event) => {
				event.preventDefault();
				void send({ texts: [{ path, was: shown?.text ?? '', now: text }] });
			}}
		>
			<h2>Files</h2>
			<label>
				File
				<small>Agents, targets, signals and rules are in <code>factory.toml</code>.</small>
				<select
					bind:value={
						() => path,
						(to) => {
							path = to;
							text = shown?.text ?? '';
						}
					}
				>
					{#each texts as one (one.path)}<option value={one.path}>{one.path}</option>{/each}
				</select>
			</label>
			<textarea aria-label="Its text" spellcheck="false" bind:value={text}></textarea>
			<button class="button main" disabled={text === shown?.text}>Save the file</button>
			{#if error}<p class="error" role="alert">Nothing was changed. {error}</p>{/if}
			<p role="status">{said}</p>
		</form>
	</div>
{:else}
	<p class="sheet">To change the settings, open the address swarmit printed: it holds the key.</p>
{/if}

<style>
	.settings {
		flex: 1;
		display: grid;
		grid-template-columns: minmax(16rem, 24rem) minmax(0, 1fr);
		gap: 3rem;
		padding: 2rem 1.5rem;
		overflow-y: auto;
	}
	.files {
		grid-template-rows: auto auto 1fr;
	}
	.files textarea {
		min-height: 24rem;
		height: 100%;
		font-family: ui-monospace, monospace;
		font-size: 0.875rem;
		tab-size: 2;
	}
	@media (max-width: 52rem) {
		.settings {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
