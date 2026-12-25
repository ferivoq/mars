import preact from "@astrojs/preact";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig, fontProviders } from "astro/config";
import { site } from "./src/data/about";
import { serveDemo } from "./tools/serveDemo";

const geist = (family: "geist" | "geist-mono") => ({
	variants: [
		{
			src: [
				`./node_modules/@fontsource-variable/${family}/files/${family}-latin-wght-normal.woff2`,
			] as [string],
			weight: "100 900",
			style: "normal" as const,
		},
	] as const,
});

export default defineConfig({
	site: site.origin,
	server: { port: 3040, host: true },
	build: { assets: "assets", inlineStylesheets: "always" },
	devToolbar: { enabled: false },
	integrations: [preact(), serveDemo()],
	fonts: [
		{
			provider: fontProviders.local(),
			name: "Geist",
			cssVariable: "--font-geist",
			fallbacks: ["ui-sans-serif", "system-ui", "sans-serif"],
			options: geist("geist") as never,
		},
		{
			provider: fontProviders.local(),
			name: "Geist Mono",
			cssVariable: "--font-geist-mono",
			fallbacks: ["ui-monospace", "monospace"],
			options: geist("geist-mono") as never,
		},
	],
	vite: { plugins: [tailwindcss()] },
});
