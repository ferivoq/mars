import { type Scheme, siteScheme } from "./schemes";

const siteRamp = ["#0b0909", "#24100c", "#4e170d", "#8a2b16", "#d65f39"];
const rampStops = [0, 0.07, 0.16, 0.32, 0.62];

function channels(hex: string) {
	const value = Number.parseInt(hex.slice(1), 16);
	return [value >> 16, (value >> 8) & 255, value & 255] as const;
}

function mix(from: string, to: string, amount: number) {
	const target = channels(to);
	const mixed = channels(from).map((channel, i) =>
		Math.round(channel + ((target[i] ?? 0) - channel) * amount)
			.toString(16)
			.padStart(2, "0"),
	);
	return `#${mixed.join("")}`;
}

function withAlpha(hex: string, alpha: number) {
	return `rgb(${channels(hex).join(" ")} / ${alpha})`;
}

function rampOf({ id, bg, accent }: Scheme) {
	return id === siteScheme.id
		? siteRamp
		: rampStops.map((stop) => mix(bg, accent, stop));
}

function rampTokens(scheme: Scheme) {
	return Object.fromEntries(
		rampOf(scheme).map((color, i) => [`--ramp-${i}`, color]),
	);
}

function tokensOf(scheme: Scheme): Record<string, string> {
	const { bg, bgAlt, surface, fg, accent } = scheme;
	return {
		"--color-space": bg,
		"--color-space-2": bgAlt,
		"--color-space-3": surface,
		"--color-dust": fg,
		"--color-dust-2": mix(fg, bg, 0.18),
		"--color-dust-3": mix(fg, bg, 0.42),
		"--color-hairline": withAlpha(fg, 0.12),
		"--color-sky": accent,
		"--color-sky-light": mix(accent, fg, 0.4),
		"--color-ground": mix(accent, bg, 0.4),
		"--color-ground-deep": mix(accent, bg, 0.7),
		"--color-glass": withAlpha(bgAlt, 0.85),
		...rampTokens(scheme),
	};
}

function rule(selector: string, tokens: Record<string, string>) {
	const lines = Object.entries(tokens).map(
		([name, value]) => `${name}:${value}`,
	);
	return `${selector}{${lines.join(";")}}`;
}

export function schemeCss(schemes: Scheme[]) {
	return schemes
		.map((scheme) =>
			scheme.id === siteScheme.id
				? rule(":root", rampTokens(scheme))
				: rule(`:root[data-scheme="${scheme.id}"]`, tokensOf(scheme)),
		)
		.join("");
}
