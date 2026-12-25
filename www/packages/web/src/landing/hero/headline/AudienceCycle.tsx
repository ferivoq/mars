import type { ComponentType } from "preact";
import { useRef, useState } from "preact/hooks";
import { whenNear } from "~/browser/inView";
import { prefersReducedMotion } from "~/browser/motion";
import { springTiming } from "~/browser/springTiming";
import type { WordProps } from "./words/types";
import { YouWord } from "./words/YouWord";

type Word = ComponentType<WordProps>;

type Shown = { round: number; label: string; Word: Word };

const holdMs = 2400;

const audiences: { label: string; load: () => Promise<Word> }[] = [
	{ label: "You", load: async () => YouWord },
	{
		label: "Engineers",
		load: () => import("./words/EngineersWord").then((m) => m.EngineersWord),
	},
	{
		label: "Artists",
		load: () => import("./words/ArtistsWord").then((m) => m.ArtistsWord),
	},
	{
		label: "Gamers",
		load: () => import("./words/GamersWord").then((m) => m.GamersWord),
	},
	{
		label: "Professionals",
		load: () =>
			import("./words/ProfessionalsWord").then((m) => m.ProfessionalsWord),
	},
	{
		label: "Everyone",
		load: () => import("./words/EveryoneWord").then((m) => m.EveryoneWord),
	},
];

const pause = (ms: number) =>
	new Promise((resolve) => {
		setTimeout(resolve, ms);
	});

function leave(element: HTMLElement) {
	return element.animate(
		{
			opacity: 0,
			transform: "translateY(-0.14em)",
			filter: "blur(0.06em)",
		},
		{ ...springTiming("LEAVE"), fill: "forwards" },
	).finished;
}

export function AudienceCycle() {
	const host = useRef<HTMLSpanElement>(null);
	const [shown, setShown] = useState<Shown>({
		round: 0,
		label: "You",
		Word: YouWord,
	});
	const { round, label, Word } = shown;

	const onEntered = async () => {
		const next = audiences[(round + 1) % audiences.length];
		const current = host.current;
		if (!next || !current) return;
		const [NextWord] = await Promise.all([next.load(), pause(holdMs)]);
		await whenNear(current);
		await leave(current);
		setShown({ round: round + 1, label: next.label, Word: NextWord });
	};

	return (
		<span
			aria-hidden
			class="mt-[0.04em] block h-[1lh] text-[clamp(3.25rem,min(12.5vw,19dvh),10.5rem)] tracking-[-0.045em] whitespace-nowrap"
		>
			<span key={round} ref={host} class="inline-block">
				<Word
					text={label}
					reduced={round > 0 && prefersReducedMotion()}
					onEntered={onEntered}
				/>
			</span>
		</span>
	);
}
