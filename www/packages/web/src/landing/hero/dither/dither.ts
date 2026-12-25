import {
	coverCrop,
	parallax,
	type Size,
	settledFrom,
} from "~/browser/depthParallax";
import { prefersReducedMotion } from "~/browser/motion";
import { ditherRamp, onSchemeChange } from "~/browser/scheme";
import { springValue } from "~/browser/springValue";
import { loadBitmap, openPicture, type Picture } from "~/browser/webgl";
import { ditherShader } from "./shader";

const cellCssPixels = 3;
const revealSeconds = 1.8;
const overscan = 1.09;
const pointerReach = { x: 0.02, y: 0.012 };
const scrollReach = 0.025;
const scrollLag = 0.3;
const longestFrameSeconds = 0.05;

type DitherOptions = {
	imageUrl: string;
	depthUrl: string;
	focus: Size;
	still: boolean;
};

const deviceRatio = () => Math.min(window.devicePixelRatio || 1, 2);

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

function fitToCells(canvas: HTMLCanvasElement, area: DOMRectReadOnly): Size {
	const ratio = deviceRatio();
	const cell = Math.max(1, Math.round(cellCssPixels * ratio));
	const width = Math.max(1, Math.ceil((area.width * ratio) / cell));
	const height = Math.max(1, Math.ceil((area.height * ratio) / cell));
	if (canvas.width !== width || canvas.height !== height) {
		canvas.width = width;
		canvas.height = height;
		canvas.style.width = `${(width * cell) / ratio}px`;
		canvas.style.height = `${(height * cell) / ratio}px`;
	}
	return [width, height];
}

function painter(
	canvas: HTMLCanvasElement,
	picture: Picture,
	image: Size,
	focus: Size,
) {
	const { gl, uniform } = picture;
	const resolution = uniform("uResolution");
	const cropOrigin = uniform("uCropOrigin");
	const cropSize = uniform("uCropSize");
	const reveal = uniform("uReveal");
	const shift = uniform("uParallaxShift");
	const push = uniform("uParallaxPush");
	const ramp = uniform("uRamp");

	return {
		fit(area: DOMRectReadOnly) {
			const view = fitToCells(canvas, area);
			const crop = coverCrop(view, image, focus, overscan);
			gl.viewport(0, 0, ...view);
			gl.uniform2f(resolution, ...view);
			gl.uniform2f(cropOrigin, ...crop.origin);
			gl.uniform2f(cropSize, ...crop.size);
		},
		recolor() {
			gl.uniform3fv(ramp, ditherRamp());
		},
		paint(revealed: number, pushed: number, x: number, y: number) {
			gl.uniform1f(reveal, revealed);
			gl.uniform1f(push, pushed);
			gl.uniform2f(shift, x, y);
			picture.draw();
		},
	};
}

export async function startDither(
	canvas: HTMLCanvasElement,
	{ imageUrl, depthUrl, focus, still }: DitherOptions,
) {
	const picture = openPicture(canvas, ditherShader);
	if (!picture) throw new Error("no WebGL 2");
	const { gl, uniform } = picture;
	const [image, depth] = await Promise.all([
		loadBitmap(imageUrl),
		loadBitmap(depthUrl),
	]);
	picture.use();
	gl.uniform1i(uniform("uImage"), 0);
	gl.uniform1i(uniform("uDepth"), 1);
	gl.uniform1f(uniform("uEdgeRoom"), 0);
	gl.uniform2f(uniform("uDepthSize"), depth.width, depth.height);

	const { fit, recolor, paint } = painter(
		canvas,
		picture,
		[image.width, image.height],
		focus,
	);
	picture.texture(0, image, "gray", gl.MIRRORED_REPEAT);
	picture.texture(1, depth, "gray", gl.MIRRORED_REPEAT);

	const area = canvas.parentElement ?? canvas;
	const x = springValue("NUDGE");
	const y = springValue("NUDGE");
	const startedAt = performance.now();
	let scrolled = 0;
	let visible = true;
	let frame = 0;
	let lastAt = 0;

	const draw = (now: number) => {
		if (still) {
			paint(1, 0, 0, 0);
			return false;
		}
		const elapsed = (now - startedAt) / 1000;
		const revealed = clamp01(elapsed / revealSeconds);
		const settled = clamp01(elapsed / parallax.settleSeconds);
		paint(
			1 - (1 - revealed) ** 3,
			settledFrom(settled) * parallax.stepBackGrowth,
			x.value,
			y.value - scrolled * scrollReach,
		);
		return revealed < 1 || settled < 1;
	};

	const tick = (now: number) => {
		frame = 0;
		if (!visible) return;
		const seconds = Math.min(longestFrameSeconds, (now - lastAt) / 1000);
		lastAt = now;
		x.step(seconds);
		y.step(seconds);
		const revealing = draw(now);
		if (revealing || !x.resting() || !y.resting()) {
			frame = requestAnimationFrame(tick);
		}
	};

	const wake = () => {
		if (frame || !visible) return;
		lastAt = performance.now();
		frame = requestAnimationFrame(tick);
	};

	const redraw = () => {
		if (!frame) draw(performance.now());
	};

	recolor();
	new ResizeObserver(() => {
		fit(area.getBoundingClientRect());
		redraw();
	}).observe(area);
	onSchemeChange(() => {
		recolor();
		redraw();
	});
	if (still) return;

	const aim = (toX: number, toY: number) => {
		x.target = toX * pointerReach.x;
		y.target = toY * pointerReach.y;
		wake();
	};
	window.addEventListener(
		"pointermove",
		(event) => {
			if (!visible || event.pointerType === "touch") return;
			aim(
				(event.clientX / window.innerWidth) * 2 - 1,
				(event.clientY / window.innerHeight) * 2 - 1,
			);
		},
		{ passive: true },
	);
	document.documentElement.addEventListener("pointerleave", () => aim(0, 0));

	const follow = () => {
		if (!visible) return;
		scrolled = clamp01(window.scrollY / window.innerHeight);
		const ratio = window.devicePixelRatio || 1;
		const lag = Math.round(window.scrollY * scrollLag * ratio) / ratio;
		canvas.style.transform = `translate3d(0, ${lag}px, 0)`;
		wake();
	};
	window.addEventListener("scroll", follow, { passive: true });
	new IntersectionObserver((entries) => {
		visible = entries.at(-1)?.isIntersecting ?? true;
		follow();
	}).observe(area);
}

export function ditherOptions(canvas: HTMLCanvasElement): DitherOptions {
	const { image, depth, still } = canvas.dataset;
	if (!image || !depth) throw new Error("the canvas names no picture");
	return {
		imageUrl: image,
		depthUrl: depth,
		focus: [0.42, 0.44],
		still: still !== undefined || prefersReducedMotion(),
	};
}
