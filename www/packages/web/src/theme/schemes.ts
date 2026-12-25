import { parse } from "smol-toml";

export type Scheme = {
	id: string;
	name: string;
	bg: string;
	bgAlt: string;
	surface: string;
	fg: string;
	accent: string;
};

type SchemeFile = { name: string; colors: Record<string, string> };

const files = import.meta.glob<string>("/../../../theme/schemes/*.toml", {
	query: "?raw",
	import: "default",
	eager: true,
});

const order = [
	"gruvbox-dark",
	"gruvbox-material",
	"everforest",
	"nord",
	"nordic",
	"iceberg",
	"tokyo-night",
	"tokyo-night-moon",
	"oxocarbon",
	"catppuccin-mocha",
	"catppuccin-macchiato",
	"catppuccin-frappe",
	"dracula",
	"rose-pine",
	"rose-pine-moon",
];

export const siteScheme: Scheme = {
	id: "mars",
	name: "Mars",
	bg: "#0b0909",
	bgAlt: "#141010",
	surface: "#1e1716",
	fg: "#f3e7df",
	accent: "#f47a4d",
};

function schemeFrom(id: string): Scheme {
	const path = Object.keys(files).find((file) => file.endsWith(`/${id}.toml`));
	const source = path && files[path];
	if (!source) throw new Error(`theme/schemes has no ${id}.toml`);
	const { name, colors } = parse(source) as unknown as SchemeFile;
	const color = (key: string) => {
		const value = colors[key];
		if (!value) throw new Error(`${id}.toml has no ${key}`);
		return value;
	};
	return {
		id,
		name,
		bg: color("bg"),
		bgAlt: color("bg_alt"),
		surface: color("surface"),
		fg: color("fg"),
		accent: color("accent"),
	};
}

export const schemes = [siteScheme, ...order.map(schemeFrom)];
