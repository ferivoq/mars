type TextureKind = "color" | "gray";

const vertexShader = `#version 300 es
in vec2 aPosition;
void main() {
	gl_Position = vec4(aPosition, 0.0, 1.0);
}`;

function shaderOf(gl: WebGL2RenderingContext, type: number, source: string) {
	const shader = gl.createShader(type);
	if (!shader) throw new Error("WebGL made no shader");
	gl.shaderSource(shader, source);
	gl.compileShader(shader);
	return shader;
}

export async function loadBitmap(url: string) {
	const answer = await fetch(url);
	if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
	return createImageBitmap(await answer.blob());
}

export function openPicture(canvas: HTMLCanvasElement, fragmentShader: string) {
	const gl = canvas.getContext("webgl2", {
		alpha: false,
		antialias: false,
		powerPreference: "low-power",
	});
	if (!gl) return null;

	const program = gl.createProgram();
	gl.attachShader(program, shaderOf(gl, gl.VERTEX_SHADER, vertexShader));
	gl.attachShader(program, shaderOf(gl, gl.FRAGMENT_SHADER, fragmentShader));
	gl.linkProgram(program);

	return {
		gl,
		use() {
			if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
				throw new Error(gl.getProgramInfoLog(program) ?? "WebGL program");
			}
			gl.useProgram(program);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(
				gl.ARRAY_BUFFER,
				new Float32Array([-1, -1, 3, -1, -1, 3]),
				gl.STATIC_DRAW,
			);
			const position = gl.getAttribLocation(program, "aPosition");
			gl.enableVertexAttribArray(position);
			gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);
		},
		uniform: (name: string) => gl.getUniformLocation(program, name),
		texture(
			unit: number,
			bitmap: ImageBitmap,
			kind: TextureKind,
			wrap: number,
		) {
			gl.activeTexture(gl.TEXTURE0 + unit);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
			const [stored, given] =
				kind === "color" ? [gl.RGB8, gl.RGB] : [gl.R8, gl.RED];
			gl.texImage2D(gl.TEXTURE_2D, 0, stored, given, gl.UNSIGNED_BYTE, bitmap);
			bitmap.close();
		},
		draw() {
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		},
		close() {
			gl.getExtension("WEBGL_lose_context")?.loseContext();
		},
	};
}

export type Picture = NonNullable<ReturnType<typeof openPicture>>;
