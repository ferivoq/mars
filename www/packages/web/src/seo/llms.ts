import { introText, site } from "../lib/about";
import { film } from "../lib/film";
import { release } from "../lib/release";
import {
	madeOf,
	needs,
	sendsHome,
	talksTo,
	testedOn,
} from "../pages/landing/sections/facts/facts";
import { everything } from "../pages/landing/sections/index/everything";

const at = (path: string) => `${site.origin}${path}`;
const list = (lines: string[]) => lines.map((line) => `- ${line}`).join("\n");

function head() {
	return [
		`# ${site.name}`,
		`> ${introText}`,
		`Also called ${site.alsoCalled.join(", ")}. Website: ${site.origin}.`,
		"## What it is",
		list([
			"A distribution with its own ISO and installed system, not dotfiles or a theme to copy onto an existing Arch install",
			"Arch Linux underneath: the same packages, pacman and the AUR, updated as Arch is",
			"Hyprland is the compositor; everything drawn on it (bar, launcher, lock screen, Settings, Store, files, notifications) is Mars's own",
			"For people who want Arch and a tiling Wayland desktop without assembling and maintaining one",
		]),
		"## Facts",
		list([
			`Release: ${site.name} ${release.version}`,
			`Made of: ${madeOf.join("; ")}`,
			`Needs: ${needs.join("; ")}`,
			`Tested on: ${testedOn.map(({ text }) => text).join("; ")}`,
			`Sends home: ${sendsHome}`,
			"Price: free",
		]),
	];
}

function links() {
	const { iso } = release;
	return [
		"## Links",
		list([
			`[${site.name}](${at("/")}): the home page, with what it does and what it needs`,
			`[Try it in your browser](${at(release.tryUrl)}): the desktop itself, running in a browser tab with nothing to install`,
			`[The film](${at(film.mp4)}): 1 min 46 s, music only. ${film.description}`,
			...(iso
				? [
						`[Download ISO](${iso.url}): ${site.name} ${release.version}, ${iso.size} ([SHA-256](${iso.sha256Url}))`,
					]
				: []),
			`[Source](${release.repoUrl}): all of it, ${release.licence}`,
			`[Report a bug](${release.issuesUrl})`,
		]),
	];
}

export function llmsText() {
	return `${[
		...head(),
		...links(),
		"## Optional",
		list([
			`[Everything in it](${at("/llms-full.txt")}): the whole feature list and the plain facts, as text`,
		]),
	].join("\n\n")}\n`;
}

export function llmsFullText() {
	return `${[
		...head(),
		...links(),
		"## Servers it talks to, and why",
		list(talksTo.map(([name, why]) => `${name}: ${why}`)),
		"## Everything in it",
		...everything.flatMap((group) => [`### ${group.name}`, list(group.items)]),
	].join("\n\n")}\n`;
}
