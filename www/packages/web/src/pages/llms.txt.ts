import type { APIRoute } from "astro";
import { llmsText } from "~/seo/llms";

export const GET: APIRoute = () => new Response(llmsText());
