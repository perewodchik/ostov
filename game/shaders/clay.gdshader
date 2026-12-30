shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"

uniform vec3 clay : source_color = vec3(0.43, 0.315, 0.235);
uniform vec3 damp : source_color = vec3(0.24, 0.17, 0.125);
uniform vec3 dry : source_color = vec3(0.60, 0.49, 0.39);
varying vec3 rest;
varying vec3 rest_n;

// Следы рук: вмятины от пальцев, полосы от стеки, крупинки шамота.
float relief(vec3 p, float fine) {
	float thumb = vnoise(p * 15.0) * 0.0042 + vnoise(p * 34.0 + 5.0) * 0.0016;
	float patchy = smoothstep(0.46, 0.66, vnoise(p * 4.2 + 11.0));
	float rake = sin((p.y * 0.86 + p.z * 0.5 + vnoise(p * 6.0) * 0.045) * 430.0) * 0.00020 * patchy;
	float grit = smoothstep(0.80, 0.93, vnoise(p * 210.0)) * 0.00075;
	return thumb + (rake + grit) * fine;
}

void vertex() {
	rest = VERTEX;
	rest_n = NORMAL;
}

void fragment() {
	float fine = fade(rest, 230.0);
	vec3 n = normalize(rest_n);
	const float e = 0.0022;
	float h = relief(rest, fine);
	vec3 g = vec3(relief(rest + vec3(e, 0, 0), fine), relief(rest + vec3(0, e, 0), fine), relief(rest + vec3(0, 0, e), fine)) - h;
	g /= e;
	vec3 bent = normalize(n - (g - dot(g, n) * n));
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(bent, 0.0)).xyz);

	float open = COLOR.r;
	float crease = 1.0 - smoothstep(0.55, 0.97, open);
	float wet = smoothstep(0.42, 0.68, fbm(rest * 2.6 + 4.0) + 0.16 * crease - 0.10 * n.y);
	vec3 c = mix(clay, damp, wet * 0.75);
	c = mix(c, damp * 0.70, crease * 0.75);
	// подсохшие места светлее: выступы и всё, что смотрит вверх, пятнами
	float high = smoothstep(0.0034, 0.0056, h) * (1.0 - crease);
	float dried = smoothstep(0.40, 0.66, fbm(rest * 3.7 + 9.0) + 0.14 * n.y) * (1.0 - wet) * (1.0 - crease);
	c = mix(c, dry, 0.50 * dried + 0.16 * high);
	c *= 0.84 + 0.32 * fbm(rest * 21.0);
	c = mix(c, dry * 1.1, smoothstep(0.83, 0.92, vnoise(rest * 170.0)) * 0.35 * fine);
	ALBEDO = c;
	ROUGHNESS = mix(0.86, 0.50, wet) + 0.06 * high;
	SPECULAR = 0.42;
	AO = mix(1.0, open, 0.85);
	AO_LIGHT_AFFECT = 0.25;
}
