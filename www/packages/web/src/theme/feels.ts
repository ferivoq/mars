type Feel = { response: number; damping: number };

const feels = {
	ENTER: { response: 0.32, damping: 0.6 },
	LEAVE: { response: 0.2, damping: 1 },
	FADE: { response: 0.16, damping: 1 },
	SNAP: { response: 0.25, damping: 0.55 },
	POP: { response: 0.24, damping: 0.3 },
	TRACK: { response: 0.168, damping: 1 },
	NUDGE: { response: 0.7, damping: 1 },
	PAGE: { response: 0.28, damping: 1 },
	LEAD: { response: 0.22, damping: 1 },
	TRAIL: { response: 0.38, damping: 1 },
	SLIDE: { response: 0.32, damping: 0.83 },
	ARRIVE: { response: 0.32, damping: 0.65 },
} as const satisfies Record<string, Feel>;

export type FeelName = keyof typeof feels;

export function springConstants(name: FeelName) {
	const { response, damping } = feels[name];
	const omega = (2 * Math.PI) / response;
	return { stiffness: omega * omega, damping: 2 * damping * omega };
}
