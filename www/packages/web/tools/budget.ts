import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { brotliCompressSync } from "node:zlib";

const kb = 1024;
const budgets = {
	page: 32 * kb,
	startScripts: 20 * kb,
	allScripts: 45 * kb,
	fonts: 60 * kb,
};

const dist = process.argv[2];
if (!dist) throw new Error("usage: budget.ts DIST");

const page = await readFile(join(dist, "index.html"), "utf8");
const assets = await readdir(join(dist, "assets"), { recursive: true });
const weigh = async (path: string) =>
	brotliCompressSync(await readFile(join(dist, path))).length;
const total = async (paths: Iterable<string>) => {
	const sizes = await Promise.all(Array.from(paths, weigh));
	return sizes.reduce((sum, size) => sum + size, 0);
};
const urlsIn = (text: string, pattern: RegExp) =>
	Array.from(text.matchAll(pattern), (match) => match[1] ?? "");

const start = new Set<string>();
const follow = async (path: string) => {
	if (start.has(path)) return;
	start.add(path);
	const code = await readFile(join(dist, path), "utf8");
	const imports = urlsIn(
		code,
		/(?:from|import)\s*["']\.\/([^"']+\.js)["']/g,
	).map((name) => `assets/${name}`);
	await Promise.all(imports.map(follow));
};
const waitsForScroll = /<astro-island[^>]+client="visible"[^>]*>/g;
await Promise.all(
	urlsIn(page.replace(waitsForScroll, ""), /\/(assets\/[^"'\s]+\.js)/g).map(
		follow,
	),
);
const sizes = {
	page: brotliCompressSync(page).length,
	startScripts: await total(start),
	allScripts: await total(
		assets
			.filter((name) => name.endsWith(".js"))
			.map((name) => `assets/${name}`),
	),
	fonts: await total(
		new Set(urlsIn(page, /<link[^>]+href="\/(assets\/[^"]+\.woff2)"/g)),
	),
};

let over = false;
for (const [name, limit] of Object.entries(budgets)) {
	const size = sizes[name as keyof typeof sizes];
	const verdict = size > limit ? "OVER" : "ok";
	over ||= size > limit;
	console.log(
		`${name}: ${(size / kb).toFixed(1)} of ${limit / kb} KB compressed, ${verdict}`,
	);
}
if (over) process.exit(1);
