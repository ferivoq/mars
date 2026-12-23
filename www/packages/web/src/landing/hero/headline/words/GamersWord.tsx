import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { cssVar } from "~/browser/cssColor";
import { runTimeline } from "~/browser/runTimeline";
import { BaselineAnchor } from "./BaselineAnchor";
import { PixelText } from "./PixelText";
import { createAssembly } from "./pixelAssembly";
import { pixelWord } from "./pixelLetters";
import type { WordProps } from "./types";

export function GamersWord({ text, reduced, onEntered }: WordProps) {
	const word = useMemo(() => pixelWord(text), [text]);
	const drawingRef = useRef<SVGSVGElement>(null);
	const canvasRef = useRef<HTMLCanvasElement>(null);
	const [landed, setLanded] = useState(reduced);

	useEffect(() => {
		const drawing = drawingRef.current;
		const canvas = canvasRef.current;
		if (!drawing || !canvas) return;
		if (reduced) {
			onEntered();
			return;
		}
		const block = drawing.clientWidth / word.columns;
		const assembly = createAssembly(canvas, word, block, [
			cssVar(drawing, "--color-sky"),
			cssVar(drawing, "--color-sky"),
			cssVar(drawing, "--color-dust"),
			cssVar(drawing, "--color-ground"),
		]);
		return runTimeline(assembly.seconds, assembly.draw, () => {
			assembly.clear();
			setLanded(true);
			onEntered();
		});
	}, []);

	return (
		<span
			data-landed={landed || undefined}
			class="group relative inline-block text-dust"
		>
			<BaselineAnchor>
				<canvas ref={canvasRef} class="absolute left-0 max-w-none" />
			</BaselineAnchor>
			<PixelText
				ref={drawingRef}
				word={word}
				shadow="var(--color-ground)"
				class="opacity-0 group-data-landed:animate-[land_0.42s_steps(6)_both]"
			/>
		</span>
	);
}
