import { hexToRgb, type Rgb } from "./cssColor";
import { prefersReducedMotion } from "./motion";

const root = document.documentElement;
const changed = "schemechange";
const rampLength = 5;

function put(id: string) {
	root.dataset.scheme = id;
	const space = getComputedStyle(root).getPropertyValue("--color-space");
	document
		.querySelector('meta[name="theme-color"]')
		?.setAttribute("content", space.trim());
	document.dispatchEvent(new Event(changed));
}

export function applyScheme(id: string) {
	if (root.dataset.scheme === id) return;
	if (!document.startViewTransition || prefersReducedMotion()) put(id);
	else document.startViewTransition(() => put(id));
}

export function onSchemeChange(listener: () => void) {
	document.addEventListener(changed, listener);
	return () => document.removeEventListener(changed, listener);
}

export function isSiteScheme() {
	return root.dataset.scheme === "mars";
}

function token(name: string): Rgb {
	return hexToRgb(getComputedStyle(root).getPropertyValue(name).trim());
}

export const accent = () => token("--color-sky");

export const ditherRamp = () =>
	Array.from({ length: rampLength }, (_, i) => token(`--ramp-${i}`)).flat();
