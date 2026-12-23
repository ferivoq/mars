import { useEffect, useRef } from "preact/hooks";
import { hash } from "~/browser/random";
import { runTimeline } from "~/browser/runTimeline";
import { springValue } from "~/browser/springValue";
import { BaselineAnchor } from "./BaselineAnchor";
import type { WordProps } from "./types";

const selectAt = 0.12;
const alignAt = 0.5;
const tidyAt = 0.88;
const deselectAt = 1.42;
const doneAt = deselectAt + 0.2;
const fadeSeconds = 0.06;
const leaveSeconds = 0.16;
const looseEm = 0.065;
const liftEm = 0.075;
const tiltDeg = 4.5;
const marginEm = 0.07;
const capEm = 0.7;
const slackEm = 0.08;
const guideReachEm = 0.35;
const letterStagger = 0.018;
const handles = [
	"top-0 left-0",
	"top-0 left-full",
	"top-full left-0",
	"top-full left-full",
];

function spread(index: number, salt: number) {
	return hash(index, salt) * 2 - 1;
}

function showBetween(
	element: Element | null,
	property: "opacity" | "scale",
	from: number,
	to: number,
	end: number,
) {
	return element?.animate(
		{
			[property]: [0, 0, 1, 1, 0],
			offset: [0, from / end, (from + fadeSeconds) / end, to / end, 1],
		},
		{ duration: end * 1000, fill: "both" },
	);
}

export function ProfessionalsWord({ text, reduced, onEntered }: WordProps) {
	const letters = text.split("");
	const wordRef = useRef<HTMLSpanElement>(null);
	const boxRef = useRef<HTMLSpanElement>(null);
	const guideRef = useRef<HTMLSpanElement>(null);
	const labelRef = useRef<HTMLSpanElement>(null);
	const letterRefs = useRef<(HTMLSpanElement | null)[]>([]);

	useEffect(() => {
		const word = wordRef.current;
		const box = boxRef.current;
		const guide = guideRef.current;
		const label = labelRef.current;
		if (reduced || !word || !box || !guide || !label) {
			onEntered();
			return;
		}
		const width = word.offsetWidth;
		const font = Number.parseFloat(getComputedStyle(word).fontSize);
		const middle = (letters.length - 1) / 2;
		const level = springValue("SNAP", 1);
		const track = springValue("SNAP", 1);
		let lastAt = 0;

		showBetween(
			box,
			"opacity",
			selectAt,
			deselectAt,
			deselectAt + leaveSeconds,
		);
		showBetween(
			guide,
			"opacity",
			alignAt - 0.08,
			alignAt + 0.3,
			alignAt + 0.42,
		);
		Array.from(box.querySelectorAll("[data-handle]")).forEach((handle, i) => {
			showBetween(
				handle,
				"scale",
				selectAt + 0.04 + i * 0.03,
				deselectAt,
				deselectAt + leaveSeconds,
			);
		});

		return runTimeline(
			doneAt,
			(elapsed) => {
				if (elapsed >= alignAt) level.target = 0;
				if (elapsed >= tidyAt) track.target = 0;
				level.step(elapsed - lastAt);
				track.step(elapsed - lastAt);
				lastAt = elapsed;

				letterRefs.current.forEach((letter, i) => {
					if (!letter) return;
					const x = (i - middle) * looseEm * track.value;
					const y = spread(i, 1) * liftEm * level.value;
					const tilt = spread(i, 2) * tiltDeg * level.value;
					letter.style.transform = `translate(${x}em, ${y}em) rotate(${tilt}deg)`;
				});

				const slack = slackEm * Math.max(0, level.value);
				const loose = looseEm * middle * track.value;
				const left = -font * (marginEm + loose);
				const top = -font * (capEm + marginEm + slack);
				const wide = width - left * 2;
				const tall = font * (capEm + (marginEm + slack) * 2);
				box.style.transform = `translate(${left}px, ${top}px)`;
				box.style.width = `${wide}px`;
				box.style.height = `${tall}px`;
				guide.style.transform = `translateX(${left - font * guideReachEm}px)`;
				guide.style.width = `${wide + font * guideReachEm * 2}px`;
				label.textContent = `${Math.round(wide).toLocaleString("en")} × ${Math.round(tall)}`;
			},
			onEntered,
		);
	}, []);

	return (
		<span ref={wordRef} class="relative inline-block text-dust">
			{reduced ? null : (
				<BaselineAnchor>
					<span
						ref={boxRef}
						class="absolute top-0 left-0 border border-sky opacity-0"
					>
						{handles.map((corner) => (
							<span
								key={corner}
								data-handle
								class={`absolute -mt-1 -ml-1 size-[7px] rounded-[1px] bg-space ring-1 ring-sky ${corner}`}
							/>
						))}
						<span
							ref={labelRef}
							class="absolute top-full left-1/2 mt-1.5 -translate-x-1/2 rounded-[3px] bg-sky px-1.5 py-[3px] font-mono text-[0.6875rem] leading-none font-medium tracking-normal whitespace-nowrap text-space"
						/>
					</span>
					<span
						ref={guideRef}
						class="absolute top-0 left-0 h-px bg-sky opacity-0"
					/>
				</BaselineAnchor>
			)}
			{letters.map((letter, index) => (
				<span
					key={index}
					ref={(element) => {
						letterRefs.current[index] = element;
					}}
					class="inline-block animate-letter-fade motion-reduce:animate-none"
					style={{ animationDelay: `${index * letterStagger}s` }}
				>
					{letter}
				</span>
			))}
		</span>
	);
}
