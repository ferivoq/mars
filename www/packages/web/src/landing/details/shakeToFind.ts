import { prefersReducedMotion } from "~/browser/motion";
import { springTiming } from "~/browser/springTiming";
import { pointerPath } from "~/ui/pointerPath";

const windowMs = 420;
const reversalsNeeded = 4;
const travelNeeded = 360;
const holdMs = 700;
const grown = 3.2;

type Sample = { at: number; x: number };

function shaken(samples: Sample[]) {
	let reversals = 0;
	let travel = 0;
	let direction = 0;
	let before = samples[0]?.x ?? 0;
	for (const { x } of samples) {
		const step = x - before;
		before = x;
		if (step === 0) continue;
		travel += Math.abs(step);
		const sign = Math.sign(step);
		if (direction !== 0 && sign !== direction) reversals += 1;
		direction = sign;
	}
	return reversals >= reversalsNeeded && travel >= travelNeeded;
}

function drawPointer() {
	const holder = document.createElement("div");
	holder.ariaHidden = "true";
	holder.className = "pointer-events-none fixed top-0 left-0 z-[200]";
	holder.innerHTML = `<svg viewBox="0 0 24 24" width="24" height="24" class="-mt-[3px] -ml-[5px] origin-[5px_3px]"><path d="${pointerPath}" fill="#0b0909" stroke="#ffffff" stroke-width="1.3" stroke-linejoin="round"/></svg>`;
	return holder;
}

function growPointer() {
	const root = document.documentElement;
	const pointer = drawPointer();
	const arrow = pointer.firstElementChild;
	root.classList.add("pointer-found");
	document.body.append(pointer);
	arrow?.animate(
		{ scale: [1, grown] },
		{
			...springTiming("POP"),
			...(prefersReducedMotion() && { duration: 0 }),
			fill: "forwards",
		},
	);
	return {
		moveTo(x: number, y: number) {
			pointer.style.transform = `translate(${x}px, ${y}px)`;
		},
		async shrink() {
			arrow?.animate(
				{ scale: 1 },
				{ ...springTiming("LEAVE"), fill: "forwards" },
			);
			await pointer.animate({ opacity: 0 }, springTiming("FADE")).finished;
			pointer.remove();
			root.classList.remove("pointer-found");
		},
	};
}

export function watchForShakes() {
	let samples: Sample[] = [];
	let found: ReturnType<typeof growPointer> | null = null;
	let timer = 0;

	const lose = async () => {
		const leaving = found;
		await leaving?.shrink();
		samples = [];
		found = null;
	};

	window.addEventListener(
		"pointermove",
		({ pointerType, clientX, clientY }) => {
			if (pointerType !== "mouse") return;
			if (!found) {
				const now = performance.now();
				samples.push({ at: now, x: clientX });
				while (samples[0] && now - samples[0].at > windowMs) samples.shift();
				if (!shaken(samples)) return;
				found = growPointer();
			}
			found.moveTo(clientX, clientY);
			window.clearTimeout(timer);
			timer = window.setTimeout(lose, holdMs);
		},
		{ passive: true },
	);
}
