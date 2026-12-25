export type Rgb = [number, number, number];

export function cssVar(element: Element, name: string) {
	return getComputedStyle(element).getPropertyValue(name).trim();
}

export function hexToRgb(hex: string): Rgb {
	const digits = hex.replace("#", "");
	const full =
		digits.length === 3
			? digits.replace(/./g, (digit) => digit + digit)
			: digits;
	const value = Number.parseInt(full.slice(0, 6), 16);
	return [(value >> 16) / 255, ((value >> 8) & 255) / 255, (value & 255) / 255];
}
