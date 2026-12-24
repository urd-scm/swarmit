import { defineConfig } from 'vitest/config';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';

export default defineConfig({
	plugins: [
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// Plain files, which the Rust binary carries. Every address gives the same page.
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	server: {
		// `npm run dev` beside `cargo run -- map …`.
		proxy: { '/api': 'http://localhost:4600' }
	},
	test: { include: ['src/**/*.test.ts'], expect: { requireAssertions: true } }
});
