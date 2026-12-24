import type { Act, Factory, Listed, Work } from './types';

export interface Failure {
	error: string;
}

export const failed = (answer: unknown): answer is Failure =>
	typeof answer === 'object' && answer !== null && 'error' in answer;

export async function ask<T>(path: string, init?: RequestInit): Promise<T | Failure> {
	return (await (await fetch(path, init)).json()) as T | Failure;
}

/** Asks the server to do something. */
export function post<T = null>(path: string, body: object): Promise<T | Failure> {
	return ask<T>(path, {
		method: 'POST',
		headers: { 'content-type': 'application/json' },
		body: JSON.stringify(body)
	}).catch(() => ({ error: 'swarmit is not answering' }));
}

/** The factory on screen, kept level with its files, now or at a past moment. */
export class Live {
	list = $state.raw<Listed[]>([]);
	/** Whether the list has come once. */
	listed = $state(false);
	factory = $state.raw<Factory | null>(null);
	error = $state<string | null>(null);
	/** The work under way, or null when swarmit only shows. */
	work = $state.raw<Work | null>(null);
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
			this.work = null;
		}
		await this.read();
	}

	async show(at: string | null) {
		this.at = at;
		await this.read();
	}

	get #path() {
		return `/api/factories/${encodeURIComponent(this.#id)}`;
	}

	/** Asks something of the project. */
	get<T>(what: string): Promise<T | Failure> {
		return ask<T>(`${this.#path}/${what}`);
	}

	/** Asks something of a package, such as its change or its runs. */
	of<T>(item: string, what: string): Promise<T | Failure> {
		return ask<T>(`${this.#path}/packages/${encodeURIComponent(item)}/${what}`);
	}

	/** Does something, and shows what came of it. */
	async send<T = null>(what: string, body: object): Promise<T | Failure> {
		const answer = await post<T>(`${this.#path}/${what}`, body);
		await this.read();
		return answer;
	}

	act(item: string, act: Act) {
		return this.send(`packages/${encodeURIComponent(item)}`, act);
	}

	async read() {
		// Answers can come back in another order than they were asked.
		const asked = ++this.#asked;
		const at = this.at === null ? '' : `?at=${encodeURIComponent(this.at)}`;
		try {
			const [body, work] = await Promise.all([
				ask<Factory>(`${this.#path}${at}`),
				ask<Work | null>(`${this.#path}/work`)
			]);
			if (asked !== this.#asked) return;
			this.work = failed(work) ? null : work;
			this.lost = false;
			if (failed(body)) {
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
				this.listed = true;
				this.lost = false;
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
