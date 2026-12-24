<!-- A drawing larger than the window: drag or scroll to move, pinch or Ctrl and scroll to zoom. -->
<script lang="ts">
	import { onMount, untrack, type Snippet } from 'svelte';

	let {
		width,
		height,
		label,
		focus = null,
		home,
		children
	}: {
		width: number;
		height: number;
		label: string;
		/** A place to bring into view when it changes. */
		focus?: { x: number; y: number } | null;
		/** What to look at first when the whole would be too small to read. */
		home: { x: number; y: number };
		children: Snippet;
	} = $props();

	const PAD = 48;
	/** Room for what the page lays over the top of the drawing. */
	const TOP = 72;
	const READABLE = 0.72;

	let frame: HTMLElement;
	let view = $state({ x: 0, y: 0, k: 1 });
	let seen = $state({ width: 0, height: 0 });
	let moving = $state(false);
	let gliding = $state(false);

	const clamp = (k: number) => Math.min(2.5, Math.max(0.15, k));
	const whole = () =>
		Math.min((seen.width - 2 * PAD) / width, (seen.height - TOP - PAD) / height, 1.25);

	function centre(x: number, y: number, k: number) {
		view = { k, x: seen.width / 2 - x * k, y: (seen.height + TOP - PAD) / 2 - y * k };
	}
	function fit() {
		glide();
		centre(width / 2, height / 2, clamp(whole()));
	}
	function start() {
		if (whole() >= READABLE) return centre(width / 2, height / 2, whole());
		// As tall as the window if that can be read: then only one way is left to move.
		const k = Math.min(0.9, Math.max(READABLE, (seen.height - TOP - PAD) / height));
		centre(home.x, home.y, k);
		// No empty margin wider than the pad, on any side that has more to show.
		const hold = (at: number, size: number, room: number, before: number) =>
			size * k + before + PAD <= room
				? (room + before - PAD - size * k) / 2
				: Math.min(before, Math.max(room - size * k - PAD, at));
		view.x = hold(view.x, width, seen.width, PAD);
		view.y = hold(view.y, height, seen.height, TOP);
	}
	function glide() {
		gliding = true;
		setTimeout(() => (gliding = false), 350);
	}
	function zoom(factor: number, x = seen.width / 2, y = seen.height / 2) {
		const k = clamp(view.k * factor);
		view = { k, x: x - ((x - view.x) * k) / view.k, y: y - ((y - view.y) * k) / view.k };
	}

	onMount(() => {
		const measure = () => {
			const first = seen.width === 0;
			seen = { width: frame.clientWidth, height: frame.clientHeight };
			if (first && seen.width > 0) start();
		};
		measure();
		const watch = new ResizeObserver(measure);
		watch.observe(frame);
		// Not passive: the page must not scroll or zoom under the drawing.
		const wheel = (event: WheelEvent) => {
			event.preventDefault();
			if (event.ctrlKey || event.metaKey) {
				const box = frame.getBoundingClientRect();
				zoom(Math.exp(-event.deltaY / 200), event.clientX - box.x, event.clientY - box.y);
			} else {
				view.x -= event.shiftKey ? event.deltaY : event.deltaX;
				view.y -= event.shiftKey ? 0 : event.deltaY;
			}
		};
		frame.addEventListener('wheel', wheel, { passive: false });
		return () => {
			watch.disconnect();
			frame.removeEventListener('wheel', wheel);
		};
	});

	$effect(() => {
		if (!focus || !seen.width) return;
		const { x, y } = focus;
		untrack(() => {
			const [atX, atY] = [x * view.k + view.x, y * view.k + view.y];
			const away = atX < 140 || atY < TOP + 60 || atX > seen.width - 140 || atY > seen.height - 60;
			if (!away) return;
			glide();
			centre(x, y, view.k);
		});
	});

	// Read by handlers only, never drawn.
	// eslint-disable-next-line svelte/prefer-svelte-reactivity
	const fingers = new Map<number, { x: number; y: number }>();
	let travelled = 0;

	function down(event: PointerEvent) {
		if (event.button !== 0) return;
		if (fingers.size === 0) travelled = 0;
		fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
	}
	function move(event: PointerEvent) {
		const before = fingers.get(event.pointerId);
		if (!before) return;
		const now = { x: event.clientX, y: event.clientY };
		const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1];
		fingers.set(event.pointerId, now);
		travelled += Math.hypot(now.x - before.x, now.y - before.y);
		if (travelled < 5) return;
		if (!moving) {
			moving = true;
			frame.setPointerCapture(event.pointerId);
		}
		if (other) {
			const box = frame.getBoundingClientRect();
			const apart = (a: { x: number; y: number }) => Math.hypot(a.x - other.x, a.y - other.y);
			zoom(
				apart(now) / Math.max(1, apart(before)),
				(now.x + other.x) / 2 - box.x,
				(now.y + other.y) / 2 - box.y
			);
		} else {
			view.x += now.x - before.x;
			view.y += now.y - before.y;
		}
	}
	function up(event: PointerEvent) {
		fingers.delete(event.pointerId);
		if (fingers.size === 0) moving = false;
	}
	/** The end of a drag is not a click on what lies under it. */
	function click(event: MouseEvent) {
		if (travelled >= 5) {
			event.preventDefault();
			event.stopPropagation();
		}
		travelled = 0;
	}
	/** A node reached with the keyboard comes into view, by the drawing and not by scrolling. */
	function reached(event: FocusEvent) {
		frame.scrollTo(0, 0);
		if (!(event.target instanceof HTMLElement) || !event.target.matches(':focus-visible')) return;
		const [box, node] = [frame.getBoundingClientRect(), event.target.getBoundingClientRect()];
		const [dx, dy] = [node.x + node.width / 2 - box.x, node.y + node.height / 2 - box.y];
		if (dx < 80 || dy < 40 || dx > box.width - 80 || dy > box.height - 40) {
			view.x += box.width / 2 - dx;
			view.y += box.height / 2 - dy;
		}
	}
</script>

<!-- Moving is also done with the buttons, and by reaching a node with the keyboard. -->
<section
	class={['frame', { moving }]}
	aria-label={label}
	bind:this={frame}
	onpointerdown={down}
	onpointermove={move}
	onpointerup={up}
	onpointercancel={up}
	onclickcapture={click}
	onfocusin={reached}
	ondragstart={(event) => event.preventDefault()}
>
	<div
		class={['drawing', { gliding }]}
		style:width="{width}px"
		style:height="{height}px"
		style:transform="translate({view.x}px, {view.y}px) scale({view.k})"
	>
		{@render children()}
	</div>
</section>
<div class="tools">
	<button type="button" onclick={() => zoom(1.3)} aria-label="Zoom in">+</button>
	<button type="button" onclick={() => zoom(1 / 1.3)} aria-label="Zoom out">−</button>
	<button type="button" onclick={fit}>Fit all</button>
</div>

<style>
	.frame {
		position: absolute;
		inset: 0;
		overflow: hidden;
		cursor: grab;
		touch-action: none;
		user-select: none;
	}
	.moving {
		cursor: grabbing;
	}
	.drawing {
		position: absolute;
		transform-origin: 0 0;
	}
	.gliding {
		transition: transform 0.3s ease-out;
	}
	.tools {
		position: absolute;
		left: 1rem;
		bottom: 1rem;
		display: flex;
		background: var(--surface);
		border-radius: 8px;
	}
	.tools button {
		min-width: 2.5rem;
		height: 2.5rem;
		padding: 0 0.75rem;
		border: 0;
		background: none;
		cursor: pointer;
		border-radius: 8px;
	}
	.tools button:hover {
		background: var(--rule);
	}
</style>
