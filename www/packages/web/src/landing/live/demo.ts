export function followDemo(frame: HTMLElement) {
	const cover = frame.querySelector<HTMLElement>("[data-cover]");
	const demo = frame.querySelector<HTMLTemplateElement>("[data-demo]");
	const start = frame.querySelector<HTMLButtonElement>("[data-start]");
	const stop = document.querySelector<HTMLButtonElement>("[data-stop]");
	if (!cover || !demo || !start || !stop) return;

	const matchWindow = () => {
		frame.style.aspectRatio = `${window.innerWidth / window.innerHeight}`;
	};
	matchWindow();
	window.addEventListener("resize", matchWindow, { passive: true });

	start.addEventListener("click", () => {
		demo.after(demo.content.cloneNode(true));
		const running = frame.querySelector("iframe");
		running?.addEventListener("load", () => running.focus());
		cover.hidden = true;
		stop.disabled = false;
	});
	stop.addEventListener("click", () => {
		frame.querySelector("iframe")?.remove();
		cover.hidden = false;
		stop.disabled = true;
		start.focus();
	});
}
