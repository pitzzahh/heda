// Runs the end-to-end suite against the real desktop app: `bun run e2e`.
// Builds a debug binary when it is missing or older than its sources, starts
// tauri-driver (WebKitWebDriver underneath) on its own D-Bus session and in a
// throwaway HOME, so the app's single-instance lock, device key and projects never
// touch the user's, then runs every `e2e/*.e2e.ts` file in name order.
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { mkdirSync, mkdtempSync, openSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tests } from './app.js';
import { DRIVER_URL, waitFor } from './webdriver.js';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const BINARY = join(ROOT, 'src-tauri/target/debug/heda');
const SOURCES = [
	'src',
	'static',
	'src-tauri/src',
	'crates/heda-core/src',
	'package.json',
	'vite.config.ts'
];
const PORT = Number(new URL(DRIVER_URL).port);

if (!isFresh()) {
	console.log('Building the debug app (bunx tauri build --debug --no-bundle)…');
	const build = spawnSync('bunx', ['tauri', 'build', '--debug', '--no-bundle'], {
		cwd: ROOT,
		stdio: 'inherit'
	});
	if (build.status !== 0) process.exit(build.status ?? 1);
}

const home = mkdtempSync(join(tmpdir(), 'heda-e2e-'));
const env = {
	...process.env,
	HOME: home,
	XDG_DATA_HOME: join(home, 'data'),
	XDG_CONFIG_HOME: join(home, 'config'),
	XDG_CACHE_HOME: join(home, 'cache'),
	// Its own X display (xvfb-run below): the user's desktop can't take the window's focus.
	GDK_BACKEND: 'x11',
	WAYLAND_DISPLAY: '',
	WEBKIT_DISABLE_DMABUF_RENDERER: '1',
	// Xvfb renders in software: a desktop's GDK_SCALE=2 quadruples every frame, and a
	// spinner under the pointer then starves WebKit's tauri:// loads, so navigations hang.
	GDK_SCALE: '1'
};
for (const dir of ['data', 'config', 'cache', 'files']) mkdirSync(join(home, dir));
process.env.E2E_APP = BINARY;
process.env.E2E_HOME = home;

// The driver's and the app's own output, kept out of the report.
const log = openSync(join(home, 'driver.log'), 'w');
// Its own session bus: the app's single-instance lock lives there, so a heda the
// user has open neither swallows our launches nor gets their files.
if (await fetch(`${DRIVER_URL}/status`).catch(() => undefined)) {
	console.error(`Port ${PORT} is taken (a WebDriver left running?); set E2E_DRIVER_PORT.`);
	process.exit(1);
}
const driver = spawn(
	'xvfb-run',
	[
		'-a',
		'-s',
		'-screen 0 1920x1080x24',
		'dbus-run-session',
		'--',
		'tauri-driver',
		'--port',
		String(PORT),
		'--native-port',
		String(PORT + 1)
	],
	{ env, stdio: ['ignore', log, log], detached: true }
);

let failed = 0;
try {
	await waitFor('tauri-driver', () => fetch(`${DRIVER_URL}/status`).then((r) => r.ok), 20_000);
	const files = readdirSync(join(ROOT, 'e2e'))
		.filter((name) => name.endsWith('.e2e.ts'))
		.sort();
	for (const file of files) {
		const before = tests.length;
		await import(join(ROOT, 'e2e', file));
		console.log(`\n${file}`);
		for (const { name, run } of tests.slice(before)) {
			const started = Date.now();
			try {
				await run();
				console.log(`  ✓ ${name} (${Date.now() - started} ms)`);
			} catch (error) {
				failed++;
				console.log(`  ✗ ${name} (${Date.now() - started} ms)`);
				console.log(indent(error));
			}
		}
	}
	console.log(`\n${tests.length - failed} passed, ${failed} failed (${tests.length} tests)`);
} finally {
	await stop(driver);
	if (failed) {
		console.log(`Kept ${home} (driver.log, failure screenshots).`);
	} else {
		rmSync(home, { recursive: true, force: true });
	}
}
process.exit(failed ? 1 : 0);

/** The binary is newer than every source file it is built from. */
function isFresh() {
	let built: number;
	try {
		built = statSync(BINARY).mtimeMs;
	} catch {
		return false;
	}
	return SOURCES.every((source) => newest(join(ROOT, source)) < built);
}

function newest(path: string): number {
	const stat = statSync(path);
	if (!stat.isDirectory()) return stat.mtimeMs;
	return Math.max(
		0,
		...readdirSync(path)
			.filter((name) => name !== 'pkg')
			.map((name) => newest(join(path, name)))
	);
}

function indent(error: unknown) {
	const text = error instanceof Error ? `${error.stack}` : String(error);
	return text.replace(/^/gm, '      ');
}

function stop(child: ChildProcess) {
	return new Promise<void>((resolve) => {
		if (child.exitCode !== null) return resolve();
		child.once('exit', () => resolve());
		// The whole group: dbus-run-session, tauri-driver, WebKitWebDriver and the app.
		process.kill(-(child.pid ?? 0), 'SIGTERM');
	});
}
