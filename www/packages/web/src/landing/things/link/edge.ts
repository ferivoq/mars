import { laptop, phone } from "./places";

const furthest = 0.985;
const edge = laptop.left + laptop.width;

const percent = (share: number) =>
	`${Math.min(furthest, Math.max(0, share)) * 100}%`;

export function followAcross(stage: HTMLElement) {
	const move = (event: PointerEvent) => {
		const box = stage.getBoundingClientRect();
		const x = (event.clientX - box.left) / box.width;
		const y = (event.clientY - box.top) / box.height;
		const onPhone = x > edge;
		const screen = onPhone ? phone : laptop;
		const across = onPhone
			? (x - edge) / (1 - edge)
			: (x - laptop.left) / laptop.width;
		stage.style.setProperty("--x", percent(across));
		stage.style.setProperty("--y", percent((y - screen.top) / screen.height));
		stage.dataset.on = onPhone ? "phone" : "laptop";
		if (onPhone) stage.dataset.touched = "";
	};
	stage.addEventListener("pointermove", move, { passive: true });
	stage.addEventListener("pointerdown", move, { passive: true });
}
