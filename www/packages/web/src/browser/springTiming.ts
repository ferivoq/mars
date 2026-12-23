import type { FeelName } from "~/theme/feels";
import { type SpringCurve, springCurve } from "~/theme/springCurve";

const curves = new Map<FeelName, SpringCurve>();

export function springTiming(name: FeelName): SpringCurve {
	const curve = curves.get(name) ?? springCurve(name);
	curves.set(name, curve);
	return curve;
}
