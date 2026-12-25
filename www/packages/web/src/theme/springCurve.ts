import { type FeelName, springConstants } from "./feels";

const stepSeconds = 1 / 1000;
const pointEverySteps = 16;
const settled = 0.001;
const longestSeconds = 3;

export type SpringCurve = { duration: number; easing: string };

export function springCurve(name: FeelName): SpringCurve {
	const { stiffness, damping } = springConstants(name);
	const points = [0];
	let value = 0;
	let speed = 0;
	let step = 0;
	while (step * stepSeconds < longestSeconds) {
		speed += (stiffness * (1 - value) - damping * speed) * stepSeconds;
		value += speed * stepSeconds;
		step += 1;
		if (step % pointEverySteps > 0) continue;
		points.push(Number(value.toFixed(3)));
		const still =
			Math.abs(1 - value) < settled &&
			Math.abs(speed) * stepSeconds * pointEverySteps < settled;
		if (still) break;
	}
	points[points.length - 1] = 1;
	return {
		duration: Math.round(step * stepSeconds * 1000),
		easing: `linear(${points.join(",")})`,
	};
}
