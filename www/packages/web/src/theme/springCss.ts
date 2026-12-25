import type { FeelName } from "./feels";
import { springCurve } from "./springCurve";

const used: FeelName[] = ["ENTER", "FADE", "ARRIVE"];

const declarations = used.map((name) => {
	const { duration, easing } = springCurve(name);
	return `--spring-${name.toLowerCase()}:${duration}ms ${easing}`;
});

export const springCss = `:root{${declarations.join(";")}}`;
