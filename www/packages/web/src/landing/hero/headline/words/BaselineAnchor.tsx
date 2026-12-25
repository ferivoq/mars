import type { ComponentChildren, Ref } from "preact";

export function BaselineAnchor({
	children,
	ref,
}: {
	children?: ComponentChildren;
	ref?: Ref<HTMLSpanElement>;
}) {
	return (
		<span
			ref={ref}
			aria-hidden
			class="relative inline-block size-0 align-baseline"
		>
			{children}
		</span>
	);
}
