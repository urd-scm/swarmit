import { defineConfig, devices } from '@playwright/test';

// The tests use the real binary, with the interface it carries, on a copy of the examples:
// `npm run build`, then `cargo build`, then `npm run test:e2e`.
const PORT = 4699;
const CI = Boolean(process.env.CI);

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: true,
	forbidOnly: CI,
	workers: CI ? 2 : 4,
	reporter: 'list',
	use: { baseURL: `http://localhost:${PORT}`, trace: 'retain-on-failure' },
	projects: [
		{ name: 'chromium', use: { ...devices['Desktop Chrome'] } },
		// The tests that write to the shared files run once.
		{ name: 'firefox', use: { ...devices['Desktop Firefox'] }, grepInvert: /@writes/ }
	],
	webServer: [
		{
			command: `rm -rf test-results/factories && mkdir -p test-results/factories && cp -r ../examples/* test-results/factories && cp -r ../examples/sprout test-results/factories/live && cp -r ../examples/sprout test-results/factories/broken && ../target/debug/swarmit map --port ${PORT} test-results/factories/tidelog test-results/factories/cairn test-results/factories/live test-results/factories/broken`,
			url: `http://localhost:${PORT}`,
			reuseExistingServer: false
		},
		{
			command:
				'rm -rf test-results/made test-results/state && sh e2e/project.sh test-results/work && sh e2e/project.sh test-results/shaped && ../target/debug/swarmit work --port 4698 test-results/work test-results/shaped',
			// Its own memory of what is open, and a name for the commits it makes.
			env: {
				XDG_STATE_HOME: 'test-results/state',
				GIT_AUTHOR_NAME: 'Ada',
				GIT_AUTHOR_EMAIL: 'ada@example.com',
				GIT_COMMITTER_NAME: 'Ada',
				GIT_COMMITTER_EMAIL: 'ada@example.com',
				GIT_CONFIG_COUNT: '1',
				GIT_CONFIG_KEY_0: 'commit.gpgsign',
				GIT_CONFIG_VALUE_0: 'false'
			},
			url: 'http://localhost:4698',
			stdout: 'pipe',
			wait: { stdout: /key\/(?<SWARMIT_KEY>\w+)/ },
			reuseExistingServer: false
		}
	]
});
