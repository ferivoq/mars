import type { APIRoute } from "astro";
import { sitemap } from "~/seo/sitemap";

export const GET: APIRoute = () =>
	new Response(sitemap(new Date().toISOString().slice(0, 10)));
