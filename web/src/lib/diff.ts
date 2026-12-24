export interface DiffLine {
	kind: 'same' | 'added' | 'removed' | 'gap';
	/** Its number before and after, where it has one. */
	before: number | null;
	after: number | null;
	text: string;
}

/** The lines of each file of a patch written by git, in the order of the files. */
export function lines(patch: string): DiffLine[][] {
	const files: DiffLine[][] = [];
	let file: DiffLine[] = [];
	// What is left of the hunk: a line that begins with "---" inside one is text.
	let [oldLeft, newLeft, before, after] = [0, 0, 0, 0];
	for (const line of patch.split('\n')) {
		const inside = oldLeft > 0 || newLeft > 0;
		if (inside && line.startsWith('+')) {
			file.push({ kind: 'added', before: null, after: after++, text: line.slice(1) });
			newLeft--;
		} else if (inside && line.startsWith('-')) {
			file.push({ kind: 'removed', before: before++, after: null, text: line.slice(1) });
			oldLeft--;
		} else if (inside && !line.startsWith('\\')) {
			file.push({ kind: 'same', before: before++, after: after++, text: line.slice(1) });
			oldLeft--;
			newLeft--;
		} else if (line.startsWith('diff --git ')) {
			file = [];
			files.push(file);
		} else {
			const hunk = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@(.*)$/.exec(line);
			if (!hunk) continue;
			before = Number(hunk[1]);
			oldLeft = Number(hunk[2] ?? 1);
			after = Number(hunk[3]);
			newLeft = Number(hunk[4] ?? 1);
			if (file.length > 0 || before > 1) {
				file.push({ kind: 'gap', before: null, after: null, text: (hunk[5] ?? '').trim() });
			}
		}
	}
	return files;
}
