import desktop from "~/assets/images/screens/desktop.webp";
import lock from "~/assets/images/screens/lock.webp";
import overview from "~/assets/images/screens/overview.webp";
import settings from "~/assets/images/screens/settings.webp";
import store from "~/assets/images/screens/store.webp";
import { introText, site } from "~/data/about";
import { everything } from "~/data/everything";
import { film } from "~/data/film";
import { release } from "~/data/release";

const at = (path: string) => `${site.origin}${path}`;

export function structuredData() {
	const project = { "@id": at("/#project") };
	const { iso } = release;
	return {
		"@context": "https://schema.org",
		"@graph": [
			{
				"@type": "WebSite",
				"@id": at("/#website"),
				url: at("/"),
				name: site.name,
				alternateName: site.alsoCalled,
				description: site.tagline,
				inLanguage: "en",
				publisher: project,
			},
			{
				"@type": "Organization",
				...project,
				name: site.name,
				url: at("/"),
				logo: at("/apple-touch-icon.png"),
				sameAs: [release.repoUrl],
			},
			{
				"@type": "SoftwareApplication",
				"@id": at("/#software"),
				name: site.name,
				alternateName: site.alsoCalled,
				description: introText,
				applicationCategory: "OperatingSystem",
				applicationSubCategory: site.kind,
				operatingSystem: "Linux",
				softwareVersion: release.version,
				softwareRequirements: release.requirements,
				license: `https://spdx.org/licenses/${release.licence}.html`,
				isAccessibleForFree: true,
				offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
				url: at("/"),
				...(iso ? { downloadUrl: at(iso.url), fileSize: iso.size } : {}),
				image: at("/og.png"),
				screenshot: [desktop, overview, store, settings, lock].map((image) =>
					at(image.src),
				),
				featureList: everything.flatMap((group) => group.items),
				sameAs: [release.repoUrl],
				publisher: project,
			},
			{
				"@type": "VideoObject",
				"@id": at("/#film"),
				name: film.name,
				description: film.description,
				thumbnailUrl: at(film.poster.src),
				uploadDate: film.uploaded,
				duration: film.duration,
				contentUrl: at(film.mp4),
				width: film.width,
				height: film.height,
				publisher: project,
			},
		],
	};
}
