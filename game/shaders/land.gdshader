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

// Как fade, но под острым углом не гасит узор раньше времени: берёт середину между «вдоль» и «поперёк».
float keep(vec3 p, float freq) {
	return 1.0 - smoothstep(0.25, 0.9, 1.4 * sqrt(length(dFdx(p)) * length(dFdy(p))) * freq);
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
	float fs = keep(p, 23.0), fg = keep(p, 120.0);
	// песок: рябь у воды, дальше крупинки и мелкая галька
	vec3 slope = big.xyz * 0.05 + mid.xyz * 0.10 + small.xyz * 0.10 * fs + grit.xyz * 0.10 * fg;
	vec3 c = sand * (0.74 + 0.22 * mid.w + 0.14 * small.w * fs + 0.16 * grit.w * fg);
	vec3 away;
	vec3 peb = cells(p * vec3(24.0, 24.0, 24.0), 0.95, away);
	// галька разного размера, тёмная и рыжая, белая редко; под каждой своя тень
	float lies = smoothstep(0.50, 0.74, fbm(p * 1.3 + 8.0)) * smoothstep(0.55, 0.62, peb.y) * keep(p, 24.0) * (1.0 - grass);
	float wide = mix(0.13, 0.38, pow(fract(peb.y * 31.7), 2.0));
	float strew = lies * smoothstep(wide + 0.05, wide - 0.03, peb.z);
	vec3 chip = mix(vec3(0.15, 0.145, 0.15), vec3(0.36, 0.29, 0.22), fract(peb.y * 7.3));
	chip = mix(chip, vec3(0.50, 0.46, 0.40), step(0.86, fract(peb.y * 53.0)));
	c *= 1.0 - 0.45 * lies * smoothstep(wide + 0.16, wide, peb.z) * (1.0 - strew);
	c = mix(c, chip * (0.8 + 0.4 * grit.w), strew);
	slope += away * strew * 0.55;
	// ветер укладывает сухой песок мелкой рябью
	float comb = dot(p.xz, vec2(0.86, 0.51)) * 46.0 + (big.w * 9.0 + mid.w * 5.0);
	float ribs = smoothstep(0.42, 0.62, vnoise(p * 0.55 + 31.0)) * (1.0 - grass) * (1.0 - strew) * smoothstep(0.06, 0.16, p.y - water) * keep(p, 9.0) * (1.0 - far);
	slope.xz += vec2(0.86, 0.51) * cos(comb) * 0.13 * ribs;
	c *= 1.0 + 0.07 * sin(comb) * ribs;
	// луг: земля, мох и сухие стебли под травой
	vec3 turf = mix(soil, green, smoothstep(0.30, 0.62, fbm(p * 2.1) + 0.15 * small.w));
	turf = mix(turf, vec3(0.50, 0.45, 0.24), smoothstep(0.55, 0.8, fbm(p * 5.3 + 3.0)) * 0.35) * (0.7 + 0.5 * small.w);
	c = mix(c, turf, smoothstep(0.08, 0.55, grass + (small.w - 0.5) * 0.25));
	// дальние склоны: кроны деревьев, осыпи, скальные выходы
	float bare_ = 0.0;
	vec3 crowns = green, cliff = stone, wild = vec3(0.0);
	if (far > 0.0) {
		vec3 q = p + vec3(0.0, p.y * 0.35, 0.0);
		vec4 h0 = dnoise(q * 0.045), h1 = dnoise(q * 0.13 + h0.xyz * 0.4), h2 = dnoise(q * 0.41 + h1.xyz * 0.3), h3 = dnoise(q * 1.3);
		// промоины: острые складки вниз по склону, а не пятна
		vec3 f1 = h1.xyz * sign(h1.w - 0.5) * 2.0, f2 = h2.xyz * sign(h2.w - 0.5) * 2.0;
		float g1 = abs(h1.w - 0.5) * 2.0, g2 = abs(h2.w - 0.5) * 2.0;
		float steep = 1.0 - normalize(up).y;
		bare_ = smoothstep(0.24, 0.36, steep + (h0.w - 0.5) * 0.30 + (h1.w - 0.5) * 0.30 + (h2.w - 0.5) * 0.12 + smoothstep(16.0, 44.0, p.y) * 0.26);
		// лес: отдельные кроны, у каждой свет сверху и тень у подножия
		vec3 out_;
		vec3 tree = cells(p * vec3(1.05, 0.62, 1.05) + h2.xyz * 0.2, 1.0, out_);
		float top = 1.0 - smoothstep(0.0, 0.62, tree.z);
		float wood = smoothstep(0.40, 0.55, h1.w * 0.6 + h0.w * 0.5);
		vec3 meadow = green * vec3(1.25, 1.05, 0.8) * (0.75 + 0.5 * h3.w);
		vec3 leaves = forest * (0.42 + 0.85 * top) * (0.70 + 0.7 * tree.y) * (0.65 + 0.7 * h2.w);
		crowns = mix(meadow, leaves, wood);
		float beds = smoothstep(0.3, 0.7, vnoise(vec3(p.x * 0.04, p.y * 0.42 + h1.w * 2.2, p.z * 0.04)));
		cliff = stone * (0.34 + 0.34 * beds + 0.36 * sqrt(g1) + 0.30 * sqrt(g2)) * (0.8 + 0.4 * h3.w);
		cliff = mix(cliff, cliff * vec3(1.18, 1.0, 0.80), h0.w);
		wild = mix(h1.xyz * 0.25 - out_ * wood * (1.0 - top) * 0.30, f1 * 0.32 + f2 * 0.42 + h3.xyz * 0.22, bare_);
	}
	c = mix(c, mix(crowns, cliff, bare_), far);
	slope = mix(slope, wild, far);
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
