import { expect, test } from 'vitest';
import { lines } from './diff.ts';

test('a patch is read file by file, and its numbers follow', () => {
	const patch = [
		'diff --git a/a.md b/a.md',
		'index 1..2 100644',
		'--- a/a.md',
		'+++ b/a.md',
		'@@ -4,3 +4,3 @@ Title',
		' one',
		'--- a list item',
		'+++ another',
		' three',
		'\\ No newline at end of file',
		'diff --git a/new.txt b/new.txt',
		'new file mode 100644',
		'--- /dev/null',
		'+++ b/new.txt',
		'@@ -0,0 +1 @@',
		'+hello',
		'diff --git a/logo.png b/logo.png',
		'Binary files a/logo.png and b/logo.png differ'
	].join('\n');
	const [first, second, third] = lines(patch);
	expect(first?.map((l) => [l.kind, l.before, l.after, l.text])).toEqual([
		['gap', null, null, 'Title'],
		['same', 4, 4, 'one'],
		['removed', 5, null, '-- a list item'],
		['added', null, 5, '++ another'],
		['same', 6, 6, 'three']
	]);
	expect(second?.map((l) => [l.kind, l.after, l.text])).toEqual([['added', 1, 'hello']]);
	expect(third).toEqual([]);
	expect(lines('')).toEqual([]);
});
