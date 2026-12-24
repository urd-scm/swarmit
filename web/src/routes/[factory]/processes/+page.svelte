<!-- The processes as one circuit: what is made, what leaves for the world, what comes back. -->
<script lang="ts">
	import { page } from '$app/state';
	import Bead from '#lib/components/Bead.svelte';
	import Canvas from '#lib/components/Canvas.svelte';
	import { goto } from '$app/navigation';
	import Panel from '#lib/components/Panel.svelte';
	import ProcessForm from '#lib/components/ProcessForm.svelte';
	import StepForm from '#lib/components/StepForm.svelte';
	import { moved, stepsSetting } from '#lib/settings.ts';
	import { circuit, SIZES, type PlacedStep } from '#lib/circuit.ts';
	import { beadOf } from '#lib/words.ts';
	import { failed, live } from '#lib/live.svelte.ts';
	import type { BeadState, Effect, Package } from '#lib/types.ts';

	const factory = $derived(live.factory);
	const drawn = $derived(factory ? circuit(factory) : null);
	const base = $derived(page.url.pathname.replace(/\/processes$/, ''));

	const [inProcess, name] = $derived([
		page.url.searchParams.get('process'),
		page.url.searchParams.get('step')
	]);
	const row = $derived(drawn?.rows.find((r) => r.process.id === inProcess));
	const chosen = $derived(row?.steps.find((s) => s.step.id === name));
	const step = $derived(chosen?.step);
	const focus = $derived(chosen ? { x: chosen.x, y: chosen.y } : null);
	const HOME = { x: 0, y: 0 };

	/** What the panel changes: the step or process chosen, or something new. */
	const mode = $derived(live.work?.may_act ? page.url.searchParams.get('do') : null);
	const may = $derived(live.work?.may_act === true && live.at === null);
	let error = $state('');
	const go = (search: string) => goto(search, { reset: false });
	const placed = $derived(row?.steps.findIndex((s) => s.step.id === name) ?? -1);

	async function put(steps: string[]) {
		if (!row) return;
		const answer = await live.send('settings', { set: [stepsSetting(row.process, steps)] });
		error = failed(answer) ? answer.error : '';
	}

	/** What is pointed at: a target lights all that reaches it and all it sends back. */
	let target = $state<string | null>(null);

	const DOES = {
		agent: 'An agent does it',
		command: 'A command does it',
		human: 'You do it'
	} as const;
	const EFFECTS: Record<Effect, string> = {
		none: 'Changes nothing outside the repository.',
		reversible: 'Can be undone.',
		permanent: "Can't be undone.",
		money: 'Spends money.'
	};
	const STATE_ORDER = ['waiting', 'running', 'ready'] as const;
	const stateOf = (packages: Package[]): BeadState => {
		const states = packages.map(beadOf);
		return STATE_ORDER.find((state) => states.includes(state)) ?? 'ahead';
	};
	const link = (process: string, at: PlacedStep) =>
		`?process=${encodeURIComponent(process)}&step=${encodeURIComponent(at.step.id)}`;
	const other = (id: string | null) => target !== null && target !== id;
	const words = (id: string) => id.replaceAll('-', ' ');
</script>

<div class="map">
	{#if drawn}
		<Canvas width={drawn.width} height={drawn.height} label="The processes" {focus} home={HOME}>
			<svg width={drawn.width} height={drawn.height} aria-hidden="true">
				<defs>
					<marker
						id="tip"
						viewBox="0 0 8 8"
						refX="6"
						refY="4"
						markerWidth="4"
						markerHeight="4"
						orient="auto"
					>
						<path d="M0 0L8 4L0 8Z" class="tip" />
					</marker>
					<marker
						id="turn"
						viewBox="0 0 8 8"
						refX="5"
						refY="4"
						markerWidth="4.5"
						markerHeight="4.5"
						orient="auto"
					>
						<path d="M0 0L8 4L0 8Z" class="turn" />
					</marker>
				</defs>
				{#each drawn.signals as { signal, path, first } (signal.id)}
					<path
						class={['signal', { dim: other(signal.from) }]}
						d={path}
						marker-end={first ? 'url(#tip)' : undefined}
					/>
				{/each}
				{#each drawn.effects as { step, process, path } (process + ' ' + step.id)}
					<path
						class={['effect', step.effect, { dim: other(step.target) }]}
						d={path}
						marker-end="url(#tip)"
					/>
				{/each}
				{#each drawn.rows as { process, y, steps, end, flags } (process.id)}
					<path class="line" d="M{SIZES.left + 27} {y}H{end}" />
					{#each steps as at (at.step.id)}
						{#if at.packages.length > 0}
							<path class="pole" d="M{at.x} {at.y}V{flags - at.packages.length * SIZES.token}" />
						{/if}
						{#if at.back}<path class="back" d={at.back} marker-end="url(#turn)" />{/if}
						<Bead
							does={at.step.does}
							state={stateOf(at.packages)}
							x={at.x}
							y={at.y}
							r={SIZES.bead}
						/>
					{/each}
				{/each}
			</svg>
			{#each drawn.rows as { process, top, y, end, steps, flags } (process.id)}
				<div class="process" style:left="{SIZES.left + 27}px" style:top="{top}px">
					<h2>
						{#if may}
							<a
								href="?process={encodeURIComponent(process.id)}&do=process"
								title="Change this process"
								data-sveltekit-noscroll
							>
								{words(process.id)}
							</a>
						{:else}{words(process.id)}{/if}
					</h2>
					<p>{process.about}</p>
				</div>
				{#if may}
					<a
						class="add"
						href="?process={encodeURIComponent(process.id)}&do=add"
						aria-label="Add a step to {words(process.id)}"
						title="Add a step"
						data-sveltekit-noscroll
						style:left="{end + 12}px"
						style:top="{y}px"
					>
						+
					</a>
				{/if}
				{#each steps as at (at.step.id)}
					<a
						class={['step', { chosen: at === chosen }]}
						href={link(process.id, at)}
						data-sveltekit-noscroll
						data-sveltekit-keepfocus
						style:left="{at.x}px"
						style:top="{at.y}px"
					>
						<span class="name">{at.step.title}</span>
						<span class="gives">{at.step.gives.join(', ')}</span>
					</a>
					{#each at.packages as item, i (item.id)}
						<a
							class="token {item.status}"
							href="{base}?package={encodeURIComponent(item.id)}"
							style:left="{at.x - 1}px"
							style:top="{flags - (i + 1) * SIZES.token}px"
						>
							{item.title}
						</a>
					{/each}
				{/each}
			{/each}
			{#each drawn.signals as { signal, x, y } (signal.id)}
				<div class={['from', { dim: other(signal.from) }]} style:left="{x}px" style:top="{y}px">
					<strong>{words(signal.id)}</strong>
					<span>{signal.about}</span>
				</div>
			{/each}
			{#each drawn.targets as { target: to, x, y } (to.id)}
				<button
					type="button"
					class={['target', { dim: other(to.id) }]}
					style:left="{x}px"
					style:top="{y}px"
					style:width="{SIZES.target - 16}px"
					aria-pressed={target === to.id}
					onclick={() => (target = target === to.id ? null : to.id)}
				>
					<strong>{words(to.id)}</strong>
					<span>{to.about}</span>
				</button>
			{/each}
		</Canvas>
		{#if may}
			<a class="button new" href="?do=new" data-sveltekit-noscroll>New process</a>
		{/if}
	{/if}
</div>

{#if factory && mode === 'new'}
	<Panel title="New process" close={page.url.pathname}>
		<ProcessForm
			{factory}
			done={(id: string | null) => void go(`?process=${encodeURIComponent(id ?? '')}&do=add`)}
		/>
	</Panel>
{:else if factory && row && mode === 'process'}
	<Panel title={words(row.process.id)} close={page.url.pathname}>
		{#key row.process.id}
			<ProcessForm {factory} process={row.process} done={() => void go(page.url.pathname)} />
		{/key}
	</Panel>
{:else if factory && row && mode === 'add'}
	<Panel title="A step for {words(row.process.id)}" close={page.url.pathname}>
		{#key row.process.id}
			<StepForm
				{factory}
				process={row.process}
				done={(id: string) =>
					void go(`?process=${encodeURIComponent(row.process.id)}&step=${encodeURIComponent(id)}`)}
			/>
		{/key}
	</Panel>
{:else if factory && chosen && row && step && mode === 'step'}
	<Panel title="Change “{step.title}”" close={link(row.process.id, chosen)}>
		{#key step.id}
			<StepForm
				{factory}
				process={row.process}
				{step}
				done={() => void go(link(row.process.id, chosen))}
			/>
		{/key}
	</Panel>
{:else if chosen && row && step}
	<Panel title={step.title} close={page.url.pathname}>
		{#if may}
			<div class="change">
				<a class="button" href="{link(row.process.id, chosen)}&do=step" data-sveltekit-noscroll>
					Change it
				</a>
				<button
					class="button"
					disabled={placed === 0}
					onclick={() => void put(moved(row.process, step.id, -1))}
				>
					Earlier
				</button>
				<button
					class="button"
					disabled={placed === row.steps.length - 1}
					onclick={() => void put(moved(row.process, step.id, 1))}
				>
					Later
				</button>
				<button
					class="button"
					disabled={row.steps.length === 1}
					onclick={() => void put(row.process.steps.flatMap((s) => (s.id === step.id ? [] : s.id)))}
				>
					Take it out
				</button>
			</div>
			{#if error}<p class="error" role="alert">Nothing was changed. {error}</p>{/if}
		{/if}
		{#if step.about}<p class="about">{step.about}</p>{/if}
		<dl>
			<dt>{DOES[step.does]}</dt>
			<dd>{step.run ?? step.role ?? 'Nothing passes here without your word.'}</dd>
			<dt>Ends with</dt>
			<dd>{step.gives.join(', ')}</dd>
			{#if step.needs.length > 0}
				<dt>Can't start without</dt>
				<dd>{step.needs.join(', ')}</dd>
			{/if}
			<dt>If it fails</dt>
			<dd>
				{step.back === step.id
					? 'It is tried again.'
					: `Back to “${row.steps.find((s) => s.step.id === step.back)?.step.title ?? step.back}”.`}
			</dd>
			<dt>Effect{step.target ? ` on ${words(step.target)}` : ''}</dt>
			<dd>
				{EFFECTS[step.effect]}
				{step.rollback ? `To undo it: ${step.rollback}` : ''}
				{step.budget ? `At most ${step.budget}.` : ''}
				{step.unattended ? `No approval needed: ${step.unattended}` : ''}
			</dd>
			{#if chosen.packages.length > 0}
				<dt>Here now</dt>
				{#each chosen.packages as item (item.id)}
					<dd><a href="{base}?package={encodeURIComponent(item.id)}">{item.title}</a></dd>
				{/each}
			{/if}
		</dl>
	</Panel>
{/if}

<style>
	.map {
		position: relative;
		flex: 1;
		min-width: 0;
	}
	svg {
		position: absolute;
		overflow: visible;
	}
	svg path {
		fill: none;
	}
	.line {
		stroke: var(--slack);
		stroke-width: 7;
		stroke-linecap: round;
	}
	.pole {
		stroke: var(--text);
		stroke-width: 2;
	}
	.back {
		stroke: var(--muted);
		stroke-width: 1.75;
		stroke-dasharray: 2 4;
	}
	svg .turn {
		fill: var(--muted);
	}
	.signal,
	.effect {
		stroke: var(--world);
		stroke-width: 2.5;
		transition: opacity 0.2s;
	}
	/* What can't be undone is drawn heavier than what can. */
	.permanent,
	.money {
		stroke-width: 5;
	}
	.signal {
		stroke-dasharray: 7 5;
	}
	svg .tip {
		fill: var(--world);
	}
	.dim {
		opacity: 0.15;
	}
	.process {
		position: absolute;
		width: 40rem;
	}
	h2 {
		font-size: 1.375rem;
		line-height: 1.2;
		letter-spacing: -0.01em;
	}
	h2::first-letter,
	strong::first-letter {
		text-transform: uppercase;
	}
	.process p {
		color: var(--muted);
	}
	.step {
		position: absolute;
		width: 132px;
		margin-left: -66px;
		padding-top: 18px;
		text-align: center;
		text-decoration: none;
		line-height: 1.2;
	}
	/* The bead itself is part of the link. */
	.step::before {
		content: '';
		position: absolute;
		left: 50%;
		top: 0;
		width: 44px;
		height: 44px;
		transform: translate(-50%, -50%);
	}
	.name,
	.gives {
		display: block;
		position: relative;
		width: fit-content;
		max-width: 100%;
		margin: 0 auto;
		padding: 0 4px;
		background: var(--ground);
	}
	.name {
		font-weight: 700;
	}
	.gives {
		font-size: 0.8125rem;
		color: var(--muted);
	}
	.step:hover .name,
	.chosen .name {
		text-decoration: underline;
		text-decoration-thickness: 2px;
		text-underline-offset: 3px;
	}
	.token {
		position: absolute;
		max-width: 142px;
		height: 21px;
		padding: 0 8px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: 0.8125rem;
		line-height: 21px;
		text-decoration: none;
		background: var(--surface);
		border-left: 5px solid var(--slack);
	}
	.token.running {
		border-color: var(--busy);
	}
	.token.waiting {
		border-color: var(--you);
	}
	.token.ready {
		border-color: var(--text);
	}
	.token:hover {
		max-width: none;
		z-index: 1;
	}
	.from,
	.target {
		position: absolute;
		transition: opacity 0.2s;
		line-height: 1.2;
	}
	.from {
		width: max-content;
		max-width: 220px;
		transform: translateY(-50%);
		padding: 2px 8px;
		background: var(--ground);
	}
	.from strong,
	.target strong {
		display: block;
		color: var(--world-text);
	}
	.from span,
	.target span {
		font-size: 0.8125rem;
		color: var(--muted);
	}
	.target {
		transform: translateY(-50%);
		padding: 0.5rem 0.75rem;
		border: 2px solid var(--world);
		border-radius: 10px;
		background: var(--surface);
		text-align: left;
		cursor: pointer;
	}
	.target:hover,
	.target[aria-pressed='true'] {
		border-width: 4px;
		padding: calc(0.5rem - 2px) calc(0.75rem - 2px);
	}
	h2 a {
		text-decoration-thickness: 1px;
		text-underline-offset: 4px;
	}
	h2 a:not(:hover) {
		text-decoration-color: var(--slack);
	}
	/* Above the words of the last step, which reach under it. */
	.add {
		position: absolute;
		z-index: 1;
		width: 30px;
		height: 30px;
		transform: translateY(-50%);
		border: 2px dashed var(--muted);
		border-radius: 50%;
		background: var(--ground);
		text-align: center;
		text-decoration: none;
		font-size: 1.25rem;
		line-height: 24px;
	}
	.add:hover {
		border: 2px solid var(--text);
	}
	.new {
		position: absolute;
		top: 1rem;
		left: 1rem;
		background: var(--surface);
	}
	.change {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		margin-bottom: 1rem;
	}
	.about {
		margin-bottom: 1rem;
	}
	dt {
		margin-top: 0.9rem;
		font-weight: 700;
	}
	dd {
		overflow-wrap: anywhere;
	}
</style>
