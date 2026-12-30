shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform float water = -0.32;
uniform vec3 sand : source_color = vec3(0.60, 0.53, 0.43);
uniform vec3 soil : source_color = vec3(0.27, 0.23, 0.17);
uniform vec3 green : source_color = vec3(0.17, 0.25, 0.09);
uniform vec3 stone : source_color = vec3(0.36, 0.38, 0.41);
uniform vec3 forest : source_color = vec3(0.13, 0.24, 0.13);
varying vec3 world;
varying vec3 up;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	up = NORMAL;
}

float caustic(vec2 p) {
	vec3 a, b;
	float t = TIME * 0.35;
	float x = cells(vec3(p * 1.7 + vec2(t, t * 0.4), t * 0.8), 0.9, a).x;
	float y = cells(vec3(p * 2.3 - vec2(t * 0.6, t), t * 0.7 + 4.0), 0.9, b).x;
	return pow(1.0 - smoothstep(0.0, 0.30, x), 3.0) + pow(1.0 - smoothstep(0.0, 0.26, y), 3.0) * 0.7;
}

void fragment() {
	vec3 p = world;
	float grass = UV.x, shore = UV.y;
	float far = smoothstep(30.0, 90.0, length(p.xz));
	float below = water - p.y;
	vec4 big = dnoise(p * 0.9), mid = dnoise(p * 4.7), small = dnoise(p * 23.0), grit = dnoise(p * 120.0);
	float fs = fade(p, 23.0), fg = fade(p, 120.0);
	// песок: рябь у воды, дальше крупинки и мелкая галька
	vec3 slope = big.xyz * 0.05 + mid.xyz * 0.10 + small.xyz * 0.10 * fs + grit.xyz * 0.10 * fg;
	vec3 c = sand * (0.74 + 0.22 * mid.w + 0.14 * small.w * fs + 0.16 * grit.w * fg);
	vec3 away;
	vec3 peb = cells(p * vec3(24.0, 24.0, 24.0), 0.95, away);
	float strew = smoothstep(0.52, 0.72, fbm(p * 1.3 + 8.0)) * smoothstep(0.55, 0.62, peb.y) * smoothstep(0.42, 0.34, peb.z) * fade(p, 24.0);
	c = mix(c, mix(vec3(0.30, 0.31, 0.33), vec3(0.72, 0.68, 0.62), fract(peb.y * 7.3)), strew * (1.0 - grass) * 0.9);
	slope += away * strew * 0.5 * (1.0 - grass);
	// луг: земля, мох и сухие стебли под травой
	vec3 turf = mix(soil, green, smoothstep(0.30, 0.62, fbm(p * 2.1) + 0.15 * small.w));
	turf = mix(turf, vec3(0.50, 0.45, 0.24), smoothstep(0.55, 0.8, fbm(p * 5.3 + 3.0)) * 0.35) * (0.7 + 0.5 * small.w);
	c = mix(c, turf, smoothstep(0.08, 0.55, grass + (small.w - 0.5) * 0.25));
	// дальние склоны: кроны деревьев, осыпи, скальные выходы
	vec3 q = p + vec3(0.0, p.y * 0.6, 0.0);
	vec4 h0 = dnoise(q * 0.045), h1 = dnoise(q * 0.16), h2 = dnoise(q * 0.55), h3 = dnoise(q * 1.7);
	float steep = 1.0 - normalize(up).y;
	float bare_ = smoothstep(0.20, 0.42, steep + (h0.w - 0.5) * 0.35 + (h1.w - 0.5) * 0.25 + smoothstep(16.0, 44.0, p.y) * 0.30);
	vec3 crowns = forest * (0.35 + 1.1 * h2.w * h2.w + 0.9 * h3.w * h1.w);
	crowns = mix(crowns, green * 1.2, smoothstep(0.55, 0.75, h1.w) * 0.6);
	float beds = vnoise(vec3(p.x * 0.05, p.y * 0.55 + h1.w * 3.0, p.z * 0.05));
	vec3 cliff = stone * (0.45 + 0.55 * beds + 0.40 * h3.w);
	cliff = mix(cliff, cliff * vec3(1.15, 1.0, 0.82), h0.w);
	c = mix(c, mix(crowns, cliff, bare_), far);
	slope = mix(slope, h0.xyz * 0.25 + h1.xyz * 0.34 + h2.xyz * mix(0.55, 0.28, bare_) + h3.xyz * mix(0.45, 0.22, bare_), far);
	// мокрый песок у кромки
	float wet = smoothstep(0.10, -0.02, p.y - water + (fbm(p * 1.7) - 0.5) * 0.09);
	c *= mix(1.0, 0.50, wet);
	float rough = mix(0.94, 0.26, wet * (1.0 - grass));
	slope *= mix(1.0, 0.35, wet);
	if (below > 0.0) {
		c = mix(c, vec3(0.20, 0.30, 0.22), smoothstep(0.3, 1.6, below) * 0.5);
		float glow = caustic(p.xz) * smoothstep(0.0, 0.12, below) * exp(-below * 0.8);
		EMISSION = c * vec3(1.0, 0.98, 0.85) * glow * 1.1;
		rough = 0.8;
	}
	ALBEDO = c;
	vec3 n = normalize(up - (slope - dot(slope, up) * up));
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	ROUGHNESS = rough;
	SPECULAR = mix(0.25, 0.5, wet);
}
