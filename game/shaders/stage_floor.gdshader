shader_type spatial;
render_mode specular_disabled, cull_back;
// Пятно света под зверем: на нём видна тень, и он стоит, а не висит. К краям растворяется в заднике.
uniform float wide = 1.0;
varying vec3 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	float r = length(at.xz) / wide;
	ALBEDO = vec3(0.115, 0.118, 0.098);
	ROUGHNESS = 1.0;
	ALPHA = 0.90 * exp(-r * r * 1.6) * smoothstep(3.0, 1.6, r);
}
