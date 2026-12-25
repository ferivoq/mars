import type { AstroIntegration } from "astro";

const demo = /^\/try\/?(?=$|\?)/;

export function serveDemo(): AstroIntegration {
	return {
		name: "serve-demo",
		hooks: {
			"astro:server:setup": ({ server }) => {
				server.middlewares.use((request, _response, next) => {
					request.url = request.url?.replace(demo, "/try/index.html");
					next();
				});
			},
		},
	};
}
