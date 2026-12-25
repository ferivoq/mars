import poster from "~/assets/images/film-poster.webp";

export const film = {
	name: "Mars in a minute and a half",
	description:
		"A tour of the Mars desktop: the launcher, tiling, floating and scrolling layouts, the file explorer, Wi-Fi and hotspot, and the phone and tablet working with the laptop.",
	duration: "PT1M46S",
	uploaded: "2026-12-14",
	width: 1920,
	height: 1200,
	poster,
	captions: "/mars-film.vtt",
	music: {
		title: "Miss You",
		artist: "Punch Deck",
		track: "https://punchdeck.bandcamp.com/track/miss-you",
		license: "CC BY 4.0",
		licenseUrl: "https://creativecommons.org/licenses/by/4.0/",
	},
	mp4: "/mars-film.mp4",
	sources: [
		{
			src: "/mars-film.webm",
			type: 'video/webm; codecs="av01.0.08M.10, opus"',
		},
		{ src: "/mars-film.mp4", type: "video/mp4" },
	],
};
