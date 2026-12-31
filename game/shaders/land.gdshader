shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform float water = -0.32;
uniform vec3 sand : source_color = vec3(0.61, 0.555, 0.465);
uniform vec3 soil : source_color = vec3(0.225, 0.185, 0.135);
uniform vec3 green : source_color = vec3(0.205, 0.240, 0.100);
uniform vec3 stone : source_color = vec3(0.36, 0.38, 0.41);
uniform vec3 forest : source_color = vec3(0.13, 0.22, 0.12);
uniform vec3 clay : source_color = vec3(0.345, 0.165, 0.098);
uniform vec3 silt : source_color = vec3(0.150, 0.128, 0.100);
varying vec3 world;
varying vec3 up;
varying vec4 cover; // лес или ил, дюны, камень, корка источников

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	up = NORMAL;
	cover = COLOR;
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

// Порода на склоне: xyz насколько светло и подтёки, w номер пласта. Наклон добавляет в `slope`.
vec4 strata(vec3 p, float px, float thick, float soft, inout vec3 slope) {
	vec4 a = dnoise(p * 0.21), b = dnoise(p * vec3(0.95, 0.70, 0.95) + a.xyz * 0.3), c = dnoise(p * 4.3 + b.xyz * 0.3), d = dnoise(p * 17.0 + c.xyz * 0.2);
	float fc = 1.0 - smoothstep(0.25, 0.9, px * 4.3), fd = 1.0 - smoothstep(0.25, 0.9, px * 17.0);
	// пласты почти ровные и разной толщины, край каждого выветрен по-своему
	float y = p.y / thick + (a.w - 0.5) * 3.4 + (b.w - 0.5) * 0.45 + (c.w - 0.5) * mix(0.10, 0.42, soft) * fc + (d.w - 0.5) * 0.14 * soft * fd;
	float k = fract(y);
	float band = mix(hash13(vec3(floor(y), 3.0, 7.0)), hash13(vec3(floor(y) + 1.0, 3.0, 7.0)), smoothstep(mix(0.86, 0.60, soft), 1.0, k));
	// по глине стекает вода и режет её частыми бороздками
	float rill = vnoise(vec3(p.x * 1.7, p.y * 0.22, p.z * 1.7) + b.xyz * 0.25) * 0.6 + vnoise(vec3(p.x * 5.1, p.y * 0.5, p.z * 5.1)) * 0.4;
	// стена колется крупными отдельностями, на них сколы помельче
	vec3 away, away2;
	vec3 big = cells(p * vec3(0.30, 0.17, 0.30) + a.xyz * 0.30 + b.xyz * 0.10 + c.xyz * 0.02, 1.0, away);
	vec3 chip = cells(p * vec3(1.25, 0.85, 1.25) + b.xyz * 0.20 + c.xyz * 0.07, 1.0, away2);
	float split = (1.0 - smoothstep(0.0, 0.05 + 0.10 * c.w, big.x)) * smoothstep(0.42, 0.62, b.w) * (1.0 - soft);
	float hard = 1.0 - 0.65 * soft;
	slope += ((fract(big.y * vec3(13.7, 71.3, 37.9)) - 0.5) * 0.50 + (fract(chip.y * vec3(23.1, 57.7, 91.3)) - 0.5) * 0.46) * hard;
	slope += a.xyz * 0.16 + b.xyz * sign(b.w - 0.5) * 0.30 * hard + c.xyz * sign(c.w - 0.5) * 0.26 * fc * hard + d.xyz * 0.20 * fd + away * split * 0.5;
	// дождь оставляет на стене тёмные вертикальные подтёки
	float drip = smoothstep(0.46, 0.72, vnoise(vec3(p.x * 0.85, p.y * 0.05, p.z * 0.85) + b.xyz * 0.12) * 0.65 + vnoise(vec3(p.x * 2.9, p.y * 0.16, p.z * 2.9)) * 0.35);
	float tone = (0.66 + 0.30 * a.w + 0.30 * (b.w - 0.5) + 0.34 * (c.w - 0.5) * fc + 0.30 * (d.w - 0.5) * fd + 0.22 * (chip.y - 0.5) * hard + 0.20 * (big.y - 0.5) * hard) * (1.0 - 0.6 * split);
	tone *= mix(1.0, 0.50 + 1.0 * smoothstep(0.25, 0.70, rill), soft);
	// вблизи видно зерно
	float fe = 1.0 - smoothstep(0.25, 0.9, px * 75.0);
	if (fe > 0.0) {
		vec4 e = dnoise(p * 75.0 + d.xyz * 0.3);
		tone *= 1.0 + 0.55 * (e.w - 0.5) * fe;
		slope += e.xyz * 0.16 * fe;
	}
	return vec4(tone, drip, c.w * fc + 0.5 * (1.0 - fc), band);
}

void fragment() {
	vec3 p = world;
	// в UV.y камни рядом: у подошвы земля в тени и сырая
	float grass = min(UV.x, 1.0), shade = UV.y, tall = clamp(UV.x - 1.0, 0.0, 1.0);
	float trail = UV2.x, far = max(UV2.y, 0.0), ochre = max(-UV2.y, 0.0);
	float wood_ = max(cover.r * 2.0 - 1.0, 0.0), mud = max(1.0 - cover.r * 2.0, 0.0), dune = cover.g, bare = cover.b, crust = cover.a;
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
		// вдали от моря под ногами не песок, а сухая земля
		float inner = smoothstep(1.0, 2.6, high + (mid.z - 0.5) * 0.8) * (1.0 - dune);
		c = mix(c, vec3(0.205, 0.157, 0.102) * (0.62 + 0.30 * mid.z + 0.26 * small.z + 0.34 * (grit.z - 0.5) * fg), inner * 0.92);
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
		float trod = rich > 0.5 ? (1.0 - inner) * (1.0 - smoothstep(0.02, 0.25, grass)) * smoothstep(0.10, 0.20, high) * keep(px, 11.0) * smoothstep(0.30, 0.62, flat_noise(q * 0.7 + 71.0).z) : 0.0;
		if (trod > 0.01) {
			vec2 away, to;
			vec3 pock = flat_cells(q * 5.5 + mid.xy * 0.10, 1.0, 0.0, away, to);
			tilt -= to * 0.42 * trod * smoothstep(0.0, 0.25, pock.x + 0.05);
			c *= 1.0 + (min(pock.z, 0.7) - 0.45) * 0.20 * trod;
		}
		// ветер укладывает сухой песок мелкой рябью
		float comb = dot(q, vec2(0.86, 0.51)) * 46.0 + (big.z * 9.0 + mid.z * 5.0);
		float ribs = max(smoothstep(0.42, 0.62, flat_noise(q * 0.55 + 31.0).z), dune) * (1.0 - inner) * (1.0 - grass) * smoothstep(0.06, 0.16, high) * keep(px, 9.0);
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
		// вдали самих стеблей не видно, а цвет луга остаётся: где зелёный, где соломенный
		float away_ = smoothstep(18.0, 60.0, length(VERTEX));
		vec3 field = mix(vec3(0.105, 0.150, 0.045), vec3(0.185, 0.190, 0.070), smoothstep(0.35, 0.65, flat_fbm(q * 0.045 + 3.0) + 0.25 * (big.z - 0.5)));
		field = mix(field, vec3(0.300, 0.245, 0.115), smoothstep(0.1, 0.6, tall));
		c = mix(c, field * (0.52 + 0.28 * mid.z + 0.20 * big.z), turf_ * away_ * 0.85);
		if (wood_ > 0.01) {
			// лес: прелая листва в несколько слоёв, корни и мох
			float lies = smoothstep(0.10, 0.55, wood_ + (mid.z - 0.5) * 0.7);
			vec3 litter = mix(vec3(0.060, 0.042, 0.028), vec3(0.150, 0.100, 0.058), small.z * 0.6 + mid.z * 0.4) * (0.75 + 0.5 * grit.z);
			float near_ = keep(px, 13.0);
			if (near_ > 0.0) {
				vec2 away, to;
				for (int i = 0; i < 2; i++) {
					vec3 leaf = flat_cells(q * (13.0 + 7.0 * float(i)) + float(i) * 5.3 + small.xy * 0.12, 1.0, 0.0, away, to);
					float one = smoothstep(0.42, 0.34, leaf.z) * step(0.45, fract(leaf.y * 17.3)) * near_;
					vec3 tone = mix(vec3(0.21, 0.125, 0.055), vec3(0.33, 0.215, 0.085), fract(leaf.y * 5.1));
					tone = mix(tone, vec3(0.115, 0.135, 0.05), step(0.80, fract(leaf.y * 41.0)));
					litter = mix(litter, tone * (0.7 + 0.5 * grit.z), one * 0.85);
					tilt = mix(tilt, (fract(leaf.y * vec2(71.3, 37.9)) - 0.5) * 0.7, one * 0.7 * lies);
				}
			}
			float moss_ = smoothstep(0.50, 0.66, flat_fbm(q * 0.8 + 90.0) + 0.16 * (small.z - 0.5));
			litter = mix(litter, vec3(0.085, 0.135, 0.035) * (0.55 + 0.9 * small.z), moss_ * 0.85);
			c = mix(c, litter, lies);
			hollow = mix(hollow, 0.55 + 0.45 * mid.z, lies);
		}
		if (trail > 0.01) {
			// тропа: утоптанная земля, по краям растащена
			float path_ = smoothstep(0.25, 0.65, trail + (mid.z - 0.5) * 0.35 + (small.z - 0.5) * 0.2 * fs);
			vec3 beaten = mix(mix(sand * 0.80, vec3(0.165, 0.122, 0.078), inner), vec3(0.16, 0.115, 0.075), wood_ * 0.8);
			beaten = mix(beaten, clay * 0.85, ochre);
			c = mix(c, beaten * (0.80 + 0.22 * mid.z + 0.16 * small.z + 0.20 * (grit.z - 0.5) * fg), path_ * 0.80);
			tilt = mix(tilt, mid.xy * 0.06 + grit.xy * 0.08 * fg, path_ * 0.7);
			hollow = mix(hollow, 1.0, path_);
		}
		hollow = mix(1.0, 0.62 + 0.35 * small.z, turf_);
		slope = vec3(tilt.x, 0.0, tilt.y);
		// мокрый песок у кромки, а выше ещё полоса сырого
		float seep = (flat_fbm(q * 1.7) - 0.5) * 0.09;
		wet = smoothstep(0.085, 0.0, high + seep);
		damp = smoothstep(0.20, 0.07, high + seep * 1.6 + (small.z - 0.5) * 0.02 * fs);
		if (mud > 0.01) {
			// ил: гладкий, лоснится, весь в норках и бороздках от ушедшей воды
			float lies = smoothstep(0.15, 0.55, mud + (mid.z - 0.5) * 0.4);
			float rill = abs(flat_noise(q * vec2(0.9, 1.3) + big.xy * 0.4).z - 0.5) * 2.0;
			vec3 ooze = silt * (0.75 + 0.45 * mid.z + 0.25 * small.z) * mix(0.72, 1.0, smoothstep(0.02, 0.18, rill));
			vec2 away, to;
			vec3 hole = flat_cells(q * 6.0, 1.0, 0.0, away, to);
			float pit = smoothstep(0.10, 0.05, hole.z) * step(0.55, hole.y) * keep(px, 14.0);
			float heap = smoothstep(0.26, 0.10, hole.z) * step(0.55, hole.y) * keep(px, 14.0);
			ooze = mix(ooze, vec3(0.20, 0.17, 0.13), heap * 0.6) * (1.0 - 0.85 * pit);
			c = mix(c, ooze, lies);
			slope = mix(slope, vec3(mid.x, 0.0, mid.y) * 0.06 + vec3(small.x, 0.0, small.y) * 0.04 * fs - vec3(to.x, 0.0, to.y) * heap * 1.2, lies);
			damp = max(damp, lies * 0.55);
			wet = max(wet, lies * smoothstep(0.50, 0.25, mid.z * 0.6 + big.z * 0.4 + high * 0.5) * 0.8);
		}
		if (crust > 0.01) {
			// корка источников: белая накипь, по мокрому жёлтые, рыжие и бурые разводы
			float lies = smoothstep(0.12, 0.50, crust + (mid.z - 0.5) * 0.3);
			float flow = flat_fbm(q * 0.16 + big.xy * 0.10) + (mid.z - 0.5) * 0.10 + (small.z - 0.5) * 0.05;
			vec3 k = mix(vec3(0.400, 0.372, 0.315), vec3(0.42, 0.275, 0.075), smoothstep(0.42, 0.50, flow));
			k = mix(k, vec3(0.36, 0.135, 0.035), smoothstep(0.50, 0.57, flow));
			k = mix(k, vec3(0.20, 0.085, 0.045), smoothstep(0.58, 0.66, flow));
			// мелкие запруды: гребешки поперёк стока
			float lace = flat_noise(q * 2.6 + big.xy * 0.5).z * 6.0;
			float rimmed = pow(abs(fract(lace) - 0.5) * 2.0, 6.0);
			k = mix(k * (0.82 + 0.25 * small.z), vec3(0.50, 0.47, 0.40), rimmed * 0.35 * keep(px, 6.0));
			c = mix(c, k, lies);
			slope = mix(slope, vec3(mid.x, 0.0, mid.y) * 0.10 + vec3(small.x, 0.0, small.y) * 0.08 * fs, lies);
			wet = max(wet, lies * smoothstep(0.44, 0.56, flow) * 0.55);
		}
		float lean_ = 1.0 - normalize(up).y;
		float ledge = smoothstep(0.16, 0.30, lean_ + (mid.z - 0.5) * 0.10 + (small.z - 0.5) * 0.05 * fs + bare * 0.10 * mid.z) * (1.0 - dune);
		// на плоскогорье камень проступает и на ровном
		float slab = bare * smoothstep(0.40, 0.56, flat_fbm(q * 0.33 + 17.0) + 0.12 * (mid.z - 0.5) + bare * 0.22 - 0.35 * grass);
		float stony = max(ledge, slab * (1.0 - crust));
		stony = max(stony * (1.0 - trail * 0.9), ochre * smoothstep(0.05, 0.14, lean_));
		if (max(stony, ochre) > 0.01) {
			vec3 bent = vec3(0.0);
			vec4 bed = strata(p, px, mix(2.6, 0.62, ochre), ochre, bent);
			vec3 grey = mix(stone * 0.62, stone * vec3(1.16, 1.04, 0.88), bed.w * 0.45 + 0.55 * big.z);
			grey = mix(grey, vec3(0.34, 0.235, 0.150), smoothstep(0.52, 0.80, flat_fbm(vec2(q.x + q.y, p.y * 0.5) * 0.23)) * 0.45);
			grey *= mix(1.0, 0.52, bed.y * smoothstep(0.25, 0.5, lean_));
			// у моря плита базальтовая, тёмная
			grey = mix(grey, vec3(0.095, 0.093, 0.092) * (0.8 + 0.5 * bed.w), smoothstep(12.0, 7.0, high) * bare);
			// рыжий лишайник и серый налёт на том, что смотрит вверх
			float crusty = smoothstep(0.60, 0.70, flat_fbm(q * 4.7 + p.y * 1.7 + 33.0) + 0.10 * (small.z - 0.5)) * smoothstep(0.35, 0.8, normalize(up).y);
			grey = mix(grey, mix(vec3(0.27, 0.205, 0.085), vec3(0.27, 0.285, 0.245), step(0.5, big.z)), crusty * 0.40);
			vec3 red = mix(clay * 0.62, clay * vec3(1.22, 1.42, 1.40), smoothstep(0.1, 0.9, bed.w));
			red = mix(red, vec3(0.385, 0.315, 0.235), smoothstep(0.80, 0.92, bed.w) * 0.75);
			red = mix(red, vec3(0.20, 0.10, 0.085), smoothstep(0.14, 0.08, bed.w) * 0.8);
			red *= 1.0 - 0.16 * bed.y;
			vec3 face = mix(grey, red, ochre) * bed.x * 1.25;
			// осыпь и пыль на ровном между останцами
			vec3 dust = clay * vec3(0.98, 1.12, 1.18) * (0.72 + 0.26 * mid.z + 0.20 * small.z + 0.24 * (grit.z - 0.5) * fg);
			c = mix(c, dust, ochre * (1.0 - stony) * 0.92 * (1.0 - trail * 0.6));
			c = mix(c, face, stony);
			slope = mix(slope, bent, stony);
			hollow = mix(hollow, clamp(0.35 + 0.75 * bed.x, 0.0, 1.0), stony);
			damp *= 1.0 - stony * 0.6;
			turf_ *= 1.0 - stony;
		}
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
