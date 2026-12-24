import type { Factory } from './types';

export interface Listed {
	id: string;
	name: string;
	about: string;
}

/** The factory on screen, kept level with its files, now or at a past moment. */
export class Live {
	list = $state<Listed[]>([]);
	factory = $state.raw<Factory | null>(null);
	error = $state<string | null>(null);
	/** The moment shown, or null for now. */
	at = $state<string | null>(null);
	/** Whether the server can no longer be reached: what is shown may be old. */
	lost = $state(false);

	#id = '';
	#asked = 0;

	async open(id: string) {
		if (id !== this.#id) {
			this.#id = id;
			this.at = null;
			this.factory = null;
		}
		await this.read();
	}

	async show(at: string | null) {
		this.at = at;
		await this.read();
	}

	async read() {
		// Answers can come back in another order than they were asked.
		const asked = ++this.#asked;
		const at = this.at === null ? '' : `?at=${encodeURIComponent(this.at)}`;
		try {
			const answer = await fetch(`/api/factories/${encodeURIComponent(this.#id)}${at}`);
			const body = (await answer.json()) as Factory | { error: string };
			if (asked !== this.#asked) return;
			this.lost = false;
			if ('error' in body) {
				this.error = body.error;
			} else {
				this.error = null;
				this.factory = body;
			}
		} catch {
			if (asked === this.#asked) this.lost = true;
		}
	}

	/** Lists the factories, and follows their changes until the function returned is called. */
	follow(): () => void {
		const list = async () => {
			try {
				this.list = (await (await fetch('/api/factories')).json()) as Listed[];
			} catch {
				this.lost = true;
			}
		};
		void list();
		const changes = new EventSource('/api/changes');
		// Also after the server comes back: anything may have changed meanwhile.
		changes.onopen = () => {
			void list();
			if (this.#id) void this.read();
		};
		changes.onmessage = (event: MessageEvent<string>) => {
			void list();
			if (event.data === this.#id) void this.read();
		};
		changes.onerror = () => (this.lost = true);
		return () => changes.close();
	}
}

export const live = new Live();
