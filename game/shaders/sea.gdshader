shader_type spatial;
render_mode specular_schlick_ggx;
#include "noise.gdshaderinc"
// Море вдалеке. Настоящая вода с отражениями и каустикой: вторая итерация.
uniform vec3 deep : source_color = vec3(0.10, 0.17, 0.18);
varying vec3 world;

float wave(vec3 p) {
	return vnoise(vec3(p.x * 0.5 + TIME * 0.25, p.z * 0.22, TIME * 0.12)) * 0.12 + vnoise(vec3(p.x * 1.7 + TIME * 0.4, p.z * 0.9, TIME * 0.2)) * 0.03;
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float k = fade(world, 0.8);
	const float e = 0.1;
	float h = wave(world);
	vec3 n = normalize(vec3(-(wave(world + vec3(e, 0, 0)) - h) / e * k, 1.0, -(wave(world + vec3(0, 0, e)) - h) / e * k));
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	ALBEDO = deep;
	ROUGHNESS = mix(0.22, 0.10, k);
	SPECULAR = 0.6;
}
