shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"

uniform vec3 dry : source_color = vec3(0.55, 0.485, 0.395);
uniform vec3 wet : source_color = vec3(0.27, 0.235, 0.195);
uniform float shore = -26.0;
varying vec3 world;

float relief(vec3 p, float fine, float far) {
	p.y = 0.0;
	float bend = vnoise(p * 0.55) * 5.0 + vnoise(p * 1.9) * 1.1;
	float w = sin(p.z * 15.0 + p.x * 4.0 + bend * 2.2);
	float ripples = (w * 0.5 + 0.5);
	ripples = ripples * ripples * (0.35 + 0.65 * vnoise(p * 0.8 + 3.0));
	return ripples * 0.013 * far + vnoise(p * 5.0) * 0.012 + vnoise(p * 160.0) * 0.0009 * fine;
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float fine = fade(world, 170.0), far = fade(world, 5.0);
	const float e = 0.006;
	float h = relief(world, fine, far);
	vec3 g = vec3(relief(world + vec3(e, 0, 0), fine, far) - h, 0.0, relief(world + vec3(0, 0, e), fine, far) - h) / e;
	vec3 n = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	n = normalize(n - g);
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	float damp = smoothstep(shore + 9.0, shore, world.x + (fbm(world * 0.35) - 0.5) * 7.0);
	vec3 c = dry * (0.78 + 0.36 * fbm(world * 0.9)) * (0.90 + 0.2 * vnoise(world * 130.0) * fine + 0.1 * (1.0 - fine));
	c = mix(c, c * 0.80, smoothstep(0.62, 0.72, vnoise(world * 38.0)) * fade(world, 40.0));
	ALBEDO = mix(c, wet, damp * 0.85);
	ROUGHNESS = mix(0.95, 0.28, damp);
	SPECULAR = 0.35;
}
