import {
	coverCrop,
	depthParallaxGlsl,
	parallax,
	type Size,
} from "~/browser/depthParallax";
import { loadBitmap, openPicture } from "~/browser/webgl";

const fragmentShader = `#version 300 es
precision highp float;

out vec4 outColor;

uniform sampler2D uImage;
uniform vec2 uResolution;
uniform vec3 uTint;
uniform float uTintAmount;
${depthParallaxGlsl}
void main() {
	vec2 screen = vec2(gl_FragCoord.x, uResolution.y - gl_FragCoord.y) / uResolution;
	vec2 uv = pictureAt(drawnFrom(screen, uResolution.x / uResolution.y));
	vec3 color = texture(uImage, uv).rgb;
	float lum = dot(color, vec3(0.299, 0.587, 0.114));
	vec3 tinted = mix(color, uTint * (0.25 + lum * 1.35), uTintAmount);
	float vignette = smoothstep(1.25, 0.35, length((screen - 0.5) * vec2(1.4, 1.0)));
	outColor = vec4(tinted * mix(0.5, 0.86, vignette), 1.0);
}`;

export async function startDepthWall(
	canvas: HTMLCanvasElement,
	{
		imageUrl,
		depthUrl,
		focus,
	}: { imageUrl: string; depthUrl: string; focus: Size },
) {
	const picture = openPicture(canvas, fragmentShader);
	if (!picture) throw new Error("no WebGL 2");
	const { gl, uniform } = picture;
	const [image, depth] = await Promise.all([
		loadBitmap(imageUrl),
		loadBitmap(depthUrl),
	]);
	const size: Size = [image.width, image.height];
	picture.use();
	gl.uniform1i(uniform("uImage"), 0);
	gl.uniform1i(uniform("uDepth"), 1);
	gl.uniform1f(uniform("uParallaxPush"), 0);
	gl.uniform1f(uniform("uEdgeRoom"), parallax.edgeRoom);
	gl.uniform2f(uniform("uDepthSize"), depth.width, depth.height);
	picture.texture(0, image, "color", gl.CLAMP_TO_EDGE);
	picture.texture(1, depth, "gray", gl.CLAMP_TO_EDGE);

	const resolution = uniform("uResolution");
	const cropOrigin = uniform("uCropOrigin");
	const cropSize = uniform("uCropSize");
	const shift = uniform("uParallaxShift");
	const tint = uniform("uTint");
	const tintAmount = uniform("uTintAmount");
	let shownOffset = 0;

	new ResizeObserver(() => {
		const ratio = Math.min(window.devicePixelRatio || 1, 2);
		const view: Size = [
			Math.max(1, Math.round(canvas.clientWidth * ratio)),
			Math.max(1, Math.round(canvas.clientHeight * ratio)),
		];
		[canvas.width, canvas.height] = view;
		const crop = coverCrop(view, size, focus);
		gl.viewport(0, 0, ...view);
		gl.uniform2f(resolution, ...view);
		gl.uniform2f(cropOrigin, ...crop.origin);
		gl.uniform2f(cropSize, ...crop.size);
		picture.draw();
	}).observe(canvas);

	return {
		setOffset(offset: number) {
			if (offset === shownOffset) return;
			shownOffset = offset;
			gl.uniform2f(shift, offset, 0);
			picture.draw();
		},
		setTint(color: [number, number, number], amount: number) {
			gl.uniform3f(tint, ...color);
			gl.uniform1f(tintAmount, amount);
			picture.draw();
		},
	};
}

export type DepthWall = Awaited<ReturnType<typeof startDepthWall>>;
