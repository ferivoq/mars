import { useEffect, useRef, useState } from "preact/hooks";
import { cssVar } from "~/browser/cssColor";
import { between, pick } from "~/browser/random";
import { runTimeline } from "~/browser/runTimeline";
import { BaselineAnchor } from "./BaselineAnchor";
import { createRain } from "./matrixRain";
import type { WordProps } from "./types";

const weight = 800;
const scramble = "#$%&*+=?@01<>{}[]/\\";
const rainAbove = 1.15;
const rainBelow = 0.45;
const caretGap = 0.06;

export function EngineersWord({ text, reduced, onEntered }: WordProps) {
	const [ready, setReady] = useState(false);
	const letters = text.split("");
	const wordRef = useRef<HTMLSpanElement>(null);
	const canvasRef = useRef<HTMLCanvasElement>(null);
	const cursorRef = useRef<HTMLSpanElement>(null);
	const letterRefs = useRef<(HTMLSpanElement | null)[]>([]);
	const [settled, setSettled] = useState(reduced);

	useEffect(() => {
		const family = cssVar(document.documentElement, "--font-mono");
		document.fonts
			.load(`${weight} 1em ${family}`)
			.catch(() => {})
			.then(() => setReady(true));
	}, []);

	useEffect(() => {
		const word = wordRef.current;
		const canvas = canvasRef.current;
		const cursor = cursorRef.current;
		if (!ready || !word || !canvas || !cursor) return;
		const fontSize = Number.parseFloat(getComputedStyle(word).fontSize);
		const cellWidth = word.offsetWidth / letters.length;
		if (reduced) {
			cursor.style.transform = `translateX(${word.offsetWidth + fontSize * caretGap}px)`;
			onEntered();
			return;
		}
		const height = fontSize * (rainAbove + rainBelow);
		canvas.style.width = `${cellWidth * letters.length}px`;
		canvas.style.height = `${height}px`;
		canvas.style.transform = `translateY(${-fontSize * rainAbove}px)`;
		const rain = createRain(canvas, letters.length, cellWidth, height, {
			font: getComputedStyle(word).fontFamily,
			head: "#fff3ea",
			body: cssVar(word, "--color-sky"),
			tail: cssVar(word, "--color-ground"),
		});

		const typedAt = letters.map((_, i) => 0.15 + i * 0.075 + between(0, 0.035));
		const opensAt = typedAt.map((at) => at - 0.42);
		const settlesAt = typedAt.map((at) => at + 0.26);
		const end = (settlesAt.at(-1) ?? 0) + 0.8;
		const scrambleAt = letters.map(() => -1);

		return runTimeline(
			end,
			(elapsed) => {
				let typed = 0;
				letters.forEach((letter, i) => {
					const element = letterRefs.current[i];
					if (!element) return;
					const at = typedAt[i] ?? 0;
					if (elapsed < at) {
						element.style.opacity = "0";
						return;
					}
					typed = i + 1;
					element.style.opacity = "1";
					if (elapsed >= (settlesAt[i] ?? 0)) {
						element.textContent = letter;
						element.dataset.state = "settled";
						return;
					}
					const bucket = Math.floor(elapsed * 22);
					if (scrambleAt[i] !== bucket) {
						scrambleAt[i] = bucket;
						element.textContent = pick(scramble.split(""));
					}
					element.dataset.state = "scrambling";
				});
				cursor.style.transform = `translateX(${typed * cellWidth + fontSize * caretGap}px)`;
				rain.draw(elapsed, opensAt, settlesAt);
			},
			() => {
				setSettled(true);
				onEntered();
			},
		);
	}, [ready]);

	return (
		<span class="relative inline-block font-mono text-[0.9em] font-extrabold tracking-[-0.055em] text-dust">
			<span ref={wordRef} class="relative inline-block">
				<BaselineAnchor>
					<canvas ref={canvasRef} class="absolute left-0" />
					<span
						ref={cursorRef}
						data-blinking={settled || undefined}
						class="absolute top-[-0.8em] left-0 h-[0.98em] w-[0.085em] rounded-full bg-sky data-blinking:animate-blink"
					/>
				</BaselineAnchor>
				{letters.map((letter, i) => (
					<span
						key={`${letter}-${i}`}
						ref={(element) => {
							letterRefs.current[i] = element;
						}}
						style={{ opacity: reduced ? 1 : 0 }}
						class="relative inline-block data-[state=scrambling]:text-sky"
					>
						{letter}
					</span>
				))}
			</span>
		</span>
	);
}
