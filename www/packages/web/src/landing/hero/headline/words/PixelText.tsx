import { clsx } from "clsx";
import type { Ref } from "preact";
import { capRows, type PixelWord } from "./pixelLetters";

export function PixelText({
	word,
	shadow,
	class: className,
	ref,
}: {
	word: PixelWord;
	shadow?: string;
	class?: string;
	ref?: Ref<SVGSVGElement>;
}) {
	const rows = capRows + word.rowsBelow;
	return (
		<svg
			ref={ref}
			aria-hidden="true"
			viewBox={`0 0 ${word.columns} ${rows}`}
			shape-rendering="crispEdges"
			class={clsx(
				"inline-block max-w-none overflow-visible [--cell:0.1em] supports-[width:round(1em,1px)]:[--cell:round(0.1em,1px)]",
				className,
			)}
			style={{
				width: `calc(var(--cell) * ${word.columns})`,
				height: `calc(var(--cell) * ${rows})`,
				verticalAlign: `calc(var(--cell) * ${-word.rowsBelow})`,
			}}
		>
			{shadow ? (
				<path d={word.path} fill={shadow} transform="translate(0.5 0.5)" />
			) : null}
			<path d={word.path} fill="currentColor" />
		</svg>
	);
}
