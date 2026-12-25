import type { APIRoute } from "astro";
import { llmsFullText } from "~/seo/llms";

export const GET: APIRoute = () => new Response(llmsFullText());
