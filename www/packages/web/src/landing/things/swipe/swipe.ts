import wallpaper from "~/assets/images/wallpaper.webp";
import depth from "~/assets/images/wallpaper-depth.webp";
import { whenNear } from "~/browser/inView";
import { accent, isSiteScheme, onSchemeChange } from "~/browser/scheme";
import { type DepthWall, startDepthWall } from "./depthWall";
import { createPages, type Pages } from "./pages";

const wheelEndMs = 90;
const grabSlop = 6;
const recolored = 0.82;
const dotStep = 14;
const pillWidth = 20;

function part<T extends Element>(stage: Element, name: string) {
	const element = stage.querySelector<T>(`[data-${name}]`);
	if (!element) throw new Error(`the stage has no ${name}`);
	return element;
}

function barClock() {
	const now = new Date();
	const show = (options: Intl.DateTimeFormatOptions) =>
		new Intl.DateTimeFormat("en-GB", options).format(now);
	return [
		show({ weekday: "short" }),
		show({ day: "numeric" }),
		show({ month: "short" }),
		show({ hour: "2-digit", minute: "2-digit", hour12: false }),
	].join(" ");
}

async function hangWallpaper(canvas: HTMLCanvasElement) {
	const wall = await startDepthWall(canvas, {
		imageUrl: wallpaper.src,
		depthUrl: depth.src,
		focus: [0.42, 0.5],
	});
	const tint = () => wall.setTint(accent(), isSiteScheme() ? 0 : recolored);
	tint();
	onSchemeChange(tint);
	canvas.style.opacity = "1";
	return wall;
}

function followDrag(stage: HTMLElement, pages: Pages, width: () => number) {
	let grab: { x: number; y: number } | null = null;

	stage.addEventListener("pointerdown", (event) => {
		const onButton = (event.target as Element).closest("button");
		if (event.button !== 0 || onButton) return;
		grab = { x: event.clientX, y: event.clientY };
	});
	stage.addEventListener("pointermove", (event) => {
		if (!grab) return;
		const dx = event.clientX - grab.x;
		const dy = event.clientY - grab.y;
		if (!pages.isHeld()) {
			if (Math.hypot(dx, dy) < grabSlop) return;
			if (Math.abs(dy) >= Math.abs(dx)) {
				grab = null;
				return;
			}
			stage.setPointerCapture(event.pointerId);
			pages.hold();
		}
		grab.x = event.clientX;
		pages.moveBy(-dx / width());
	});
	const letGo = () => {
		grab = null;
		pages.release();
	};
	stage.addEventListener("pointerup", letGo);
	stage.addEventListener("pointercancel", letGo);
}

function followWheel(stage: HTMLElement, pages: Pages, width: () => number) {
	let timer = 0;
	stage.addEventListener(
		"wheel",
		(event) => {
			if (Math.abs(event.deltaX) <= Math.abs(event.deltaY)) return;
			event.preventDefault();
			if (!pages.isHeld()) pages.hold();
			pages.moveBy(event.deltaX / width());
			window.clearTimeout(timer);
			timer = window.setTimeout(pages.release, wheelEndMs);
		},
		{ passive: false },
	);
}

export function startSwipe(stage: HTMLElement) {
	const track = part<HTMLElement>(stage, "track");
	const pill = part<HTMLElement>(stage, "pill");
	const dots = part<HTMLFieldSetElement>(stage, "dots");
	const buttons = Array.from(dots.querySelectorAll("button"));
	const count = buttons.length;
	let wall: DepthWall | null = null;
	let stageWidth = stage.clientWidth;
	const width = () => stageWidth || 1;

	const pages = createPages(count, {
		render({ page, lead, trail, depth }) {
			track.style.transform = `translate3d(${-page * width()}px, 0, 0)`;
			pill.style.transform = `translate3d(${Math.min(lead, trail) * dotStep}px, 0, 0)`;
			pill.style.width = `${pillWidth + Math.abs(lead - trail) * dotStep}px`;
			wall?.setOffset(depth);
		},
		onArrive(index) {
			stage.dataset.touched = "";
			dots.ariaLabel = `Workspace ${index + 1} of ${count}. Use the arrow keys to move.`;
			buttons.forEach((button, i) => {
				button.ariaCurrent = String(i === index);
			});
		},
	});

	part(stage, "clock").textContent = barClock();
	new ResizeObserver(() => {
		stageWidth = stage.clientWidth;
		pages.show();
	}).observe(stage);

	buttons.forEach((button, index) => {
		button.addEventListener("click", () => pages.goTo(index));
	});
	dots.addEventListener("keydown", (event) => {
		const direction = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
		if (!direction) return;
		event.preventDefault();
		pages.step(direction);
	});
	followDrag(stage, pages, width);
	followWheel(stage, pages, width);

	whenNear(stage, "600px")
		.then(() => hangWallpaper(part<HTMLCanvasElement>(stage, "wall")))
		.then((hung) => {
			wall = hung;
		})
		.catch(() => {});
}
