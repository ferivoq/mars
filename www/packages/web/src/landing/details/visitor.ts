type WithBattery = Navigator & {
	getBattery?: () => Promise<{ level: number }>;
};

export function nameTimeZone() {
	const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	const place = document.querySelector("[data-time-zone]");
	if (!zone) return;
	if (place) place.textContent = zone;
	const suffix = document.querySelector("[data-zone-suffix]");
	if (suffix) suffix.textContent = `: ${zone}`;
}

async function fillCup() {
	const battery = await (navigator as WithBattery).getBattery?.();
	const charge = document.querySelector<SVGRectElement>("[data-charge]");
	const note = document.querySelector<HTMLElement>("[data-charge-note]");
	if (!battery || !charge || !note) return;
	charge.style.transform = `scaleY(${battery.level})`;
	note.textContent = `This one is filled to yours: ${Math.round(battery.level * 100)}%.`;
	note.hidden = false;
}

export function fillInBattery() {
	fillCup().catch(() => {});
}
