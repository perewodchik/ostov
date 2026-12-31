shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform float water = -0.32;
uniform vec3 sand : source_color = vec3(0.61, 0.555, 0.465);
uniform vec3 soil : source_color = vec3(0.225, 0.185, 0.135);
uniform vec3 green : source_color = vec3(0.205, 0.240, 0.100);
uniform vec3 stone : source_color = vec3(0.36, 0.38, 0.41);
uniform vec3 forest : source_color = vec3(0.13, 0.22, 0.12);
varying vec3 world;
varying vec3 up;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	up = NORMAL;
}

// Мельче пикселя узор гаснет. Точка под острым углом вытянута, поэтому берём середину между «вдоль» и «поперёк».
float keep(float px, float freq) {
	return 1.0 - smoothstep(0.25, 0.9, px * freq);
}

float caustic(vec2 p) {
	vec2 a, b, to;
	float x = flat_cells(p * 1.7 + vec2(TIME * 0.10, 0.0), 0.9, TIME * 0.9 + 1.0, a, to).x;
	float y = flat_cells(p * 2.3 - vec2(0.0, TIME * 0.12), 0.9, TIME * 0.8 + 4.0, b, to).x;
	return pow(1.0 - smoothstep(0.0, 0.30, x), 3.0) + pow(1.0 - smoothstep(0.0, 0.26, y), 3.0) * 0.7;
}

// Сухие стебли и веточки: в каждой клетке одна, лежит как упала. x: есть ли, y: её тон.
vec2 stalk(vec2 p, float freq, float blur) {
	vec2 q = p * freq, i = floor(q), f = fract(q) - 0.5;
	vec2 h = hash22(i), g = hash22(i + 57.0);
	f -= (h - 0.5) * 0.30;
	float a = g.x * TAU;
	vec2 d = vec2(cos(a), sin(a));
	float along = dot(f, d), off = dot(f, vec2(-d.y, d.x));
	// чуть согнута
	off += (along * along - 0.04) * (h.x - 0.5) * 1.6;
	float wide = mix(0.006, 0.017, h.y);
	return vec2((1.0 - smoothstep(wide, wide + 0.012 + blur * freq, abs(off))) * smoothstep(0.02, 0.0, abs(along) - mix(0.14, 0.36, h.x)) * g.y, h.y);
}

void fragment() {
	vec3 p = world;
	// в UV.y камни рядом: у подошвы земля в тени и сырая
	float grass = UV.x, shade = UV.y;
	float far = smoothstep(30.0, 90.0, length(p.xz));
	float below = water - p.y, high = p.y - water;
	float px = 1.4 * sqrt(length(dFdx(p)) * length(dFdy(p)));
	vec3 c = vec3(0.0), slope = vec3(0.0);
	float wet = 0.0, damp = 0.0, turf_ = 0.0, hollow = 1.0;
	if (far < 1.0) {
		vec2 q = p.xz;
		vec3 big = flat_noise(q * 0.9), mid = flat_noise(q * 4.7), small = flat_noise(q * 23.0), grit = flat_noise(q * 120.0);
		float fs = keep(px, 23.0), fg = keep(px, 120.0);
		// песок: вмятины, крупинки, у каждой свой цвет
		vec2 tilt = big.xy * 0.05 + mid.xy * 0.13 + small.xy * 0.10 * fs + grit.xy * 0.12 * fg;
		c = sand * (0.80 + 0.12 * (big.z - 0.5) + 0.20 * (mid.z - 0.5) + 0.20 * (small.z - 0.5) * fs + 0.34 * (grit.z - 0.5) * fg);
		float ff = rich > 0.5 ? keep(px, 430.0) : 0.0;
		if (ff > 0.0) {
			vec3 grain = flat_noise(q * 430.0);
			c *= 1.0 + 0.55 * (grain.z - 0.5) * ff;
			c = mix(c, vec3(0.085, 0.070, 0.060), smoothstep(0.80, 0.90, grain.z) * 0.55 * ff);
			tilt += grain.xy * 0.10 * ff;
		}
		// галька разного размера, тёмная и рыжая, белая редко; под каждой своя тень
		float bed = smoothstep(0.50, 0.74, flat_fbm(q * 1.3 + 8.0) + 0.10 * shade) * keep(px, 24.0) * (1.0 - smoothstep(0.0, 0.5, grass));
		if (bed > 0.01) {
			vec2 away, to;
			vec3 peb = flat_cells(q * 24.0, 0.95, 0.0, away, to);
			float lies = bed * smoothstep(0.45, 0.52, peb.y);
			float wide = mix(0.10, 0.36, pow(fract(peb.y * 31.7), 2.0));
			float strew = lies * smoothstep(wide + 0.05, wide - 0.03, peb.z);
			vec3 chip = mix(vec3(0.15, 0.145, 0.15), vec3(0.36, 0.29, 0.22), fract(peb.y * 7.3));
			chip = mix(chip, vec3(0.50, 0.46, 0.40), step(0.86, fract(peb.y * 53.0)));
			c *= 1.0 - 0.55 * lies * smoothstep(wide + 0.16, wide, peb.z) * (1.0 - strew);
			c = mix(c, chip * (0.7 + 0.6 * grit.z), strew);
			tilt += away * strew * 0.55;
		}
		// истоптанный сыпучий песок: ямки, между ними мягкие гребешки
		float trod = rich > 0.5 ? (1.0 - smoothstep(0.02, 0.25, grass)) * smoothstep(0.10, 0.20, high) * keep(px, 11.0) * smoothstep(0.30, 0.62, flat_noise(q * 0.7 + 71.0).z) : 0.0;
		if (trod > 0.01) {
			vec2 away, to;
			vec3 pock = flat_cells(q * 5.5 + mid.xy * 0.10, 1.0, 0.0, away, to);
			tilt -= to * 0.42 * trod * smoothstep(0.0, 0.25, pock.x + 0.05);
			c *= 1.0 + (min(pock.z, 0.7) - 0.45) * 0.20 * trod;
		}
		// ветер укладывает сухой песок мелкой рябью
		float comb = dot(q, vec2(0.86, 0.51)) * 46.0 + (big.z * 9.0 + mid.z * 5.0);
		float ribs = smoothstep(0.42, 0.62, flat_noise(q * 0.55 + 31.0).z) * (1.0 - grass) * smoothstep(0.06, 0.16, high) * keep(px, 9.0);
		tilt += vec2(0.86, 0.51) * cos(comb) * 0.14 * ribs;
		c *= 1.0 + 0.08 * sin(comb) * ribs;
		// граница луга рваная, как её рвут корни: крупное решает, где, мелкое режет край
		float torn = (mid.z - 0.5) * 0.22 + (small.z - 0.5) * 0.26 * fs + (grit.z - 0.5) * 0.16 * fg;
		float edge = smoothstep(0.0, 0.10, grass);
		float dirt = smoothstep(0.05, 0.20, grass + torn * edge);
		turf_ = smoothstep(0.17, 0.36, grass + torn * edge);
		// сор: по опушке и полосой там, где его оставила большая вода
		float tide = smoothstep(0.030, 0.006, abs(high - 0.135 + (big.z - 0.5) * 0.07)) * smoothstep(0.38, 0.62, mid.z * 0.6 + small.z * 0.4);
		float straw = 0.0;
		float pale = 0.5;
		if (rich > 0.5 && dirt + tide > 0.01) {
			float seen_ = keep(px, 70.0);
			for (int i = 0; i < 4; i++) {
				vec2 one = stalk(q + vec2(float(i) * 3.17, float(i) * 1.31), 7.0 + float(i) * 2.6, px * 0.7);
				if (one.x > straw) { straw = one.x; pale = one.y; }
			}
			// сор лежит кучками, а не ровным слоем
			straw = smoothstep(0.40, 0.62, straw * (0.35 + 0.9 * mid.z * big.z + 0.35 * small.z)) * seen_;
		}
		vec3 loam = mix(sand * 0.60, soil, 0.35 + 0.55 * small.z) * (0.75 + 0.5 * mix(0.5, grit.z, fg));
		c = mix(c, loam, dirt * 0.85);
		c = mix(c, vec3(0.115, 0.080, 0.050) * (0.6 + 0.8 * grit.z), tide * max(straw, 0.45 * smoothstep(0.55, 0.75, small.z)));
		// луг: под стеблями тёмная земля, мох и прелая трава
		float moss = smoothstep(0.24, 0.56, flat_fbm(q * 2.1) + 0.22 * (small.z - 0.5));
		vec3 turf = mix(soil * 0.85, green, 0.25 + 0.70 * moss) * (0.76 + 0.58 * small.z + 0.40 * (grit.z - 0.5) * fg);
		c = mix(c, turf, turf_);
		c = mix(c, mix(vec3(0.13, 0.095, 0.06), vec3(0.34, 0.285, 0.19), pale * pale) * (0.6 + 0.6 * grit.z), straw * dirt * mix(0.75, 0.60, turf_));
		tilt += small.xy * 0.14 * fs * dirt;
		hollow = mix(1.0, 0.62 + 0.35 * small.z, turf_);
		slope = vec3(tilt.x, 0.0, tilt.y);
		// мокрый песок у кромки, а выше ещё полоса сырого
		float seep = (flat_fbm(q * 1.7) - 0.5) * 0.09;
		wet = smoothstep(0.085, 0.0, high + seep);
		damp = smoothstep(0.20, 0.07, high + seep * 1.6 + (small.z - 0.5) * 0.02 * fs);
	}
	// дальние склоны: кроны деревьев, осыпи, скальные выходы
	if (far > 0.0) {
		float bare_ = 0.0;
		vec3 crowns = green, cliff = stone, wild = vec3(0.0);
		vec3 q = p + vec3(0.0, p.y * 0.35, 0.0);
		vec4 h0 = dnoise(q * 0.045), h1 = dnoise(q * 0.13 + h0.xyz * 0.4), h2 = dnoise(q * 0.41 + h1.xyz * 0.3), h3 = dnoise(q * 1.3 + h2.xyz * 0.3);
		// промоины: острые складки вниз по склону, а не пятна
		vec3 f1 = h1.xyz * sign(h1.w - 0.5) * 2.0, f2 = h2.xyz * sign(h2.w - 0.5) * 2.0;
		float g1 = abs(h1.w - 0.5) * 2.0, g2 = abs(h2.w - 0.5) * 2.0, g3 = abs(h3.w - 0.5) * 2.0;
		float steep = 1.0 - normalize(up).y;
		bare_ = smoothstep(0.24, 0.34, steep + (h0.w - 0.5) * 0.30 + (h1.w - 0.5) * 0.30 + (h2.w - 0.5) * 0.16 + (h3.w - 0.5) * 0.10 + smoothstep(16.0, 44.0, p.y) * 0.26);
		// лес: кроны разной величины сливаются в полог, просветы между ними тёмные и редкие
		vec3 out_;
		vec3 tree = cells(p * vec3(1.25, 0.80, 1.25) + h2.xyz * 0.5 + h3.xyz * 0.35, 1.0, out_);
		float top = 1.0 - smoothstep(0.05, 0.75, tree.z);
		float wood = smoothstep(0.38, 0.56, h1.w * 0.6 + h0.w * 0.5 + (h3.w - 0.5) * 0.10);
		vec3 meadow = green * vec3(1.20, 1.10, 0.95) * (0.70 + 0.35 * h3.w + 0.35 * h2.w);
		vec3 leaves = forest * (0.62 + 0.42 * top) * (0.86 + 0.28 * tree.y) * (0.45 + 0.75 * h2.w + 0.45 * h3.w);
		crowns = mix(meadow, leaves, wood);
		float beds = smoothstep(0.3, 0.7, vnoise(vec3(p.x * 0.04, p.y * 0.42 + h1.w * 2.2, p.z * 0.04)));
		cliff = stone * (0.30 + 0.30 * beds + 0.34 * sqrt(g1) + 0.32 * sqrt(g2) + 0.20 * sqrt(g3)) * (0.8 + 0.4 * h3.w);
		cliff = mix(cliff, cliff * vec3(1.14, 1.0, 0.84), h0.w);
		wild = mix(h1.xyz * 0.25 + h2.xyz * 0.12 * wood - out_ * wood * (1.0 - top) * 0.12, f1 * 0.32 + f2 * 0.42 + h3.xyz * sign(h3.w - 0.5) * 0.40, bare_);
		c = mix(c, mix(crowns, cliff, bare_), far);
		slope = mix(slope, wild, far);
	}
	if (soaked > 0.01) {
		// дождь: сырое всё, а в низинках стоят лужицы с кругами от капель
		damp = max(damp, soaked);
		float pool = far < 1.0 ? smoothstep(0.52, 0.66, flat_noise(p.xz * 0.9).z * 0.7 + flat_noise(p.xz * 3.1 + 5.0).z * 0.3) * smoothstep(0.90, 0.99, normalize(up).y) * smoothstep(0.35, 1.0, soaked) * (1.0 - turf_ * 0.75) : 0.0;
		wet = max(wet, pool * 0.9);
		if (rain > 0.01 && px < 0.03) slope += vec3(1.0, 0.0, 1.0) * drops(p.xz, TIME).xzy.xyz * vec3(1.0, 0.0, 1.0) * rain * pool * 0.9;
	}
	c *= mix(1.0, 0.74, damp * (1.0 - wet)) * mix(1.0, 0.44, wet);
	float rough = mix(mix(0.94, 0.70, damp), 0.16, wet * (1.0 - grass));
	slope *= mix(1.0, 0.30, wet);
	// у подошвы камня и под травой неба почти не видно
	float shut = hollow * mix(1.0, 0.45, shade * shade);
	c *= mix(1.0, 0.72, shade * shade);
	if (below > 0.0) {
		// дно: водоросли пятнами, иначе вода ложится ровной бирюзовой полосой
		float weed = smoothstep(0.50, 0.66, flat_fbm(p.xz * 0.42 + 40.0)) * smoothstep(0.18, 0.75, below);
		c = mix(c, vec3(0.20, 0.27, 0.20), smoothstep(0.3, 1.6, below) * 0.5);
		c = mix(c, vec3(0.055, 0.070, 0.035), weed * 0.80);
		float glow = caustic(p.xz) * smoothstep(0.0, 0.12, below) * exp(-below * 0.8);
		EMISSION = c * dapple * glow;
		rough = 0.8;
	}
	ALBEDO = c;
	vec3 n = normalize(up - (slope - dot(slope, up) * up));
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	ROUGHNESS = rough;
	SPECULAR = mix(0.22, 0.5, wet);
	AO = shut;
	AO_LIGHT_AFFECT = 0.35;
}
