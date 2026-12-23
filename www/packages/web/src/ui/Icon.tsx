import {
	IconAlarm,
	IconArrowRight,
	IconBell,
	IconBrandGithub,
	IconBrowser,
	IconCheck,
	IconDownload,
	IconHandGrab,
	IconHourglass,
	IconPlayerPlayFilled,
	IconSearch,
	IconStarFilled,
} from "@tabler/icons-preact";

const icons = {
	alarm: IconAlarm,
	arrowRight: IconArrowRight,
	bell: IconBell,
	browser: IconBrowser,
	check: IconCheck,
	download: IconDownload,
	github: IconBrandGithub,
	grab: IconHandGrab,
	hourglass: IconHourglass,
	play: IconPlayerPlayFilled,
	search: IconSearch,
	star: IconStarFilled,
};

export type IconName = keyof typeof icons;

export function Icon({
	name,
	size = 18,
	class: className,
}: {
	name: IconName;
	size?: number;
	class?: string;
}) {
	const Glyph = icons[name];
	return <Glyph size={size} stroke={1.75} class={className} aria-hidden />;
}
