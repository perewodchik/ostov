shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"

uniform vec3 stone : source_color = vec3(0.235, 0.225, 0.21);
uniform vec3 pale : source_color = vec3(0.43, 0.40, 0.355);
uniform vec3 lichen : source_color = vec3(0.45, 0.47, 0.32);
uniform vec3 sand : source_color = vec3(0.56, 0.46, 0.34);
uniform float grain = 1.0;
uniform float sand_line = 0.12;
varying vec3 rest;
varying vec3 rest_n;
varying vec3 world;

float relief(vec3 p, float fine) {
	float beds = vnoise(vec3(p.x * 0.6, p.y * 9.0 + vnoise(p * 1.7) * 2.4, p.z * 0.6));
	float crack = 1.0 - smoothstep(0.0, 0.07, abs(vnoise(p * 2.3 + 9.0) - 0.5));
	return fbm(p * 5.0) * 0.030 + beds * 0.012 - crack * 0.012 + fbm(p * 31.0) * 0.0045 * fine;
}

void vertex() {
	rest = VERTEX * grain;
	rest_n = NORMAL;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float fine = fade(rest, 45.0);
	vec3 n = normalize(rest_n);
	const float e = 0.012;
	float h = relief(rest, fine);
	vec3 g = vec3(relief(rest + vec3(e, 0, 0), fine), relief(rest + vec3(0, e, 0), fine), relief(rest + vec3(0, 0, e), fine)) - h;
	g /= e;
	vec3 bent = normalize(n - (g - dot(g, n) * n) * 0.9);
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(bent, 0.0)).xyz);
	vec3 up = normalize((MODEL_MATRIX * vec4(bent, 0.0)).xyz);

	float broad = fbm(rest * 1.3);
	vec3 c = mix(stone, pale, smoothstep(0.35, 0.75, broad) * 0.7 + 0.25 * smoothstep(0.2, 0.9, up.y));
	c *= 0.72 + 0.62 * fbm(rest * 17.0);
	float moss = smoothstep(0.56, 0.68, fbm(rest * 3.1 + 20.0)) * smoothstep(0.1, 0.7, up.y);
	c = mix(c, lichen * (0.7 + 0.6 * vnoise(rest * 60.0)), moss * 0.45);
	float dust = smoothstep(sand_line, -0.02, world.y + (fbm(world * 4.0) - 0.5) * 0.18);
	dust *= smoothstep(-30.0, -20.0, world.x);
	c = mix(c, sand, dust * 0.85);
	ALBEDO = c;
	ROUGHNESS = mix(mix(0.72, 0.93, broad), 0.95, dust);
	SPECULAR = 0.38;
}
