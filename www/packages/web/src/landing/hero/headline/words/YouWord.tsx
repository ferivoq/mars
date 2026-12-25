import { useEffect, useRef } from "preact/hooks";
import type { WordProps } from "./types";

const letterStagger = 0.05;
const skyPause = 0.12;

function Letters({ text }: { text: string }) {
	return text.split("").map((letter, index) => (
		<span
			key={index}
			class="inline-block animate-letter-rise motion-reduce:animate-none"
			style={{ animationDelay: `${index * letterStagger}s` }}
		>
			{letter}
		</span>
	));
}

export function YouWord({ text, onEntered }: WordProps) {
	const word = useRef<HTMLSpanElement>(null);

	useEffect(() => {
		const animations = word.current?.getAnimations({ subtree: true }) ?? [];
		Promise.allSettled(animations.map(({ finished }) => finished)).then(
			onEntered,
		);
	}, []);

	return (
		<span ref={word} class="relative inline-block pr-[0.04em]">
			<span class="word-ground block text-ground">
				<Letters text={text} />
			</span>
			<span
				aria-hidden
				class="word-sky absolute inset-0 block text-sky animate-horizon motion-reduce:animate-none"
				style={{
					animationDelay: `${text.length * letterStagger + skyPause}s`,
				}}
			>
				<Letters text={text} />
			</span>
		</span>
	);
}
