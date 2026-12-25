import { nudgedBy, parallax } from "~/browser/depthParallax";
import { prefersReducedMotion } from "~/browser/motion";
import { springValue } from "~/browser/springValue";

const rubber = 0.3;
const speedWindowMs = 80;
const flickSpeed = 0.4;
const longestFrameSeconds = 0.05;

type Sample = { at: number; position: number };
type DepthMotion = "rest" | "swipe" | "nudge";

export type PagesView = {
	page: number;
	lead: number;
	trail: number;
	depth: number;
};

const clamp = (value: number, low: number, high: number) =>
	Math.min(high, Math.max(low, value));

export function createPages(
	count: number,
	{
		render,
		onArrive,
	}: { render: (view: PagesView) => void; onArrive: (index: number) => void },
) {
	const page = springValue("PAGE");
	const lead = springValue("LEAD");
	const trail = springValue("TRAIL");
	const across = springValue("TRACK");
	const reduced = prefersReducedMotion();
	let depthMotion: DepthMotion = "rest";
	let nudgeSide = 0;
	let nudgeAt = 0;
	let anchor = 0;
	let raw = 0;
	let holding = false;
	let samples: Sample[] = [];
	let frame = 0;
	let lastAt = 0;

	const show = () =>
		render({
			page: page.value,
			lead: lead.value,
			trail: trail.value,
			depth: reduced ? 0 : across.value * parallax.reach,
		});

	const advanceNudge = (seconds: number) => {
		nudgeAt = Math.min(1, nudgeAt + seconds / parallax.nudgeSeconds);
		if (nudgeAt === 1) {
			across.target = 0;
			depthMotion = "rest";
			return;
		}
		across.target = nudgeSide * parallax.nudgeSize * nudgedBy(nudgeAt);
	};

	const tick = (now: number) => {
		frame = 0;
		const seconds = Math.min(longestFrameSeconds, (now - lastAt) / 1000);
		lastAt = now;
		if (depthMotion === "nudge") advanceNudge(seconds);
		const springs = holding
			? [lead, trail, across]
			: [lead, trail, across, page];
		for (const spring of springs) spring.step(seconds);
		const moving =
			depthMotion === "nudge" || springs.some((spring) => !spring.resting());
		if (moving) {
			frame = requestAnimationFrame(tick);
		} else {
			for (const spring of springs) spring.finish();
			if (!holding) depthMotion = "rest";
		}
		show();
	};

	const wake = () => {
		if (reduced) {
			for (const spring of [page, lead, trail, across]) spring.finish();
			show();
			return;
		}
		if (frame) return;
		lastAt = performance.now();
		frame = requestAnimationFrame(tick);
	};

	const nudge = (direction: number) => {
		if (reduced || direction === 0 || depthMotion === "swipe") return;
		across.feel("TRACK");
		nudgeSide = -direction;
		nudgeAt = 0;
		depthMotion = "nudge";
	};

	const goTo = (index: number, speed = 0) => {
		const target = clamp(index, 0, count - 1);
		nudge(Math.sign(target - anchor));
		page.target = target;
		page.speed = speed;
		lead.target = target;
		trail.target = target;
		anchor = target;
		onArrive(target);
		wake();
	};

	const releaseSpeed = () => {
		const now = performance.now();
		const first = samples.find(({ at }) => now - at <= speedWindowMs);
		if (!first || now <= first.at) return 0;
		return ((page.value - first.position) / (now - first.at)) * 1000;
	};

	return {
		show,
		goTo,
		step: (direction: number) => goTo(anchor + direction),
		isHeld: () => holding,
		hold() {
			holding = true;
			depthMotion = "swipe";
			across.feel("TRACK");
			anchor = Math.round(page.target);
			raw = page.value;
			samples = [];
		},
		moveBy(pages: number) {
			raw += pages;
			const edge = clamp(raw, 0, count - 1);
			page.value = edge + (raw - edge) * rubber;
			page.speed = 0;
			across.target = anchor - page.value;
			const nearest = Math.round(clamp(page.value, 0, count - 1));
			lead.target = nearest;
			trail.target = nearest;
			const now = performance.now();
			samples = samples.filter(({ at }) => now - at <= speedWindowMs);
			samples.push({ at: now, position: page.value });
			wake();
		},
		release() {
			if (!holding) return;
			holding = false;
			across.feel("SLIDE");
			across.target = 0;
			const speed = releaseSpeed();
			const flicked = Math.abs(speed) > flickSpeed;
			const direction = flicked
				? Math.sign(speed)
				: clamp(Math.round(page.value - anchor), -1, 1);
			goTo(anchor + direction, speed);
		},
	};
}

export type Pages = ReturnType<typeof createPages>;
