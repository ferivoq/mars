import { type FeelName, springConstants } from "~/theme/feels";

const maxStep = 1 / 240;
const restDistance = 1e-4;
const restSpeed = 1e-3;

export type SpringValue = {
	value: number;
	target: number;
	speed: number;
	step: (seconds: number) => void;
	resting: () => boolean;
	finish: () => void;
	feel: (name: FeelName) => void;
};

export function springValue(feel: FeelName, initial = 0): SpringValue {
	let { stiffness, damping } = springConstants(feel);
	const state: SpringValue = {
		value: initial,
		target: initial,
		speed: 0,
		step(seconds) {
			const steps = Math.max(1, Math.ceil(seconds / maxStep));
			const h = seconds / steps;
			for (let i = 0; i < steps; i++) {
				const pull =
					-stiffness * (state.value - state.target) - damping * state.speed;
				state.speed += pull * h;
				state.value += state.speed * h;
			}
		},
		feel(name) {
			({ stiffness, damping } = springConstants(name));
		},
		finish() {
			state.value = state.target;
			state.speed = 0;
		},
		resting() {
			return (
				Math.abs(state.value - state.target) < restDistance &&
				Math.abs(state.speed) < restSpeed
			);
		},
	};
	return state;
}
