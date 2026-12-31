shader_type spatial;
render_mode cull_back;
// Яйцо в гнезде. Скорлупа матовая, в порах и крапинах, снизу в земле и соломенной трухе. Против солнца она просвечивает,
// и внутри видно, как лежит зверь. Сетку даёт Rust (crates/life/src/props/egg.rs), краски и осколки двигает egg.gd.
#include "noise.gdshaderinc"
uniform vec3 base = vec3(0.70, 0.62, 0.48);
uniform vec3 base2 = vec3(0.62, 0.52, 0.38); // тон другого бока
uniform vec3 ink = vec3(0.10, 0.06, 0.04);
uniform vec3 ink2 = vec3(0.25, 0.12, 0.06);
uniform float blots = 0.5; // пятна, мелкий крап и каракули: сколько чего
uniform float specks = 0.5;
uniform float scrawl = 0.0;
uniform float grain = 1.0; // крупность рисунка
uniform float inked = 1.0;
uniform float own = 0.0;
uniform float size = 1.4; // метров в единице
uniform vec3 up = vec3(0.0, 1.0, 0.0); // где верх у целого яйца и насколько его середина над землёй
uniform float high = 0.45;
uniform float crack = 0.0;
uniform float apart = 0.0; // скорлупа открылась, внутрь попал свет
uniform float gone = 0.0;
uniform vec3 kick = vec3(0.0); // зверь внутри толкнулся
uniform vec4 turn[48];
uniform vec4 move[48]; // w: насколько осколок отошёл
varying vec3 at;
varying vec3 dir;
varying flat vec4 spin;
varying flat float loose;
varying flat float shard;
varying flat vec3 ax;
varying flat vec3 ay;
varying flat vec3 az;
varying vec3 through; // чем просвечивает

vec3 spun(vec4 q, vec3 v) {
	return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

void vertex() {
	int i = int(UV2.x + 0.5);
	at = VERTEX;
	dir = NORMAL;
	spin = turn[i];
	loose = move[i].w;
	shard = UV2.x;
	if (loose > 0.0) {
		VERTEX = spun(spin, VERTEX) + move[i].xyz;
		NORMAL = spun(spin, NORMAL);
	}
	ax = normalize(MODEL_MATRIX[0].xyz);
	ay = normalize(MODEL_MATRIX[1].xyz);
	az = normalize(MODEL_MATRIX[2].xyz);
}

// Капли краски: в каждой ячейке своя, разной величины, а в иных и вовсе нет. x: сколько краски, y: какая
vec2 drip(vec3 p, float much, float most) {
	vec3 away;
	vec3 k = cells(p, 0.95, away);
	float r = fract(k.y * 37.7), has = fract(k.y * 91.3);
	float wide = most * (0.18 + 0.82 * r * r);
	// край рваный: капля растеклась по порам
	float z = k.z + (vnoise(p * 4.3) - 0.5) * 0.42 * most + (vnoise(p * 13.0) - 0.5) * 0.34 * most;
	float edge = fwidth(k.z) + 0.035;
	// у соседней ячейки капля кончается сама, а не обрезана по линейке
	float border = smoothstep(0.02, 0.16, k.x + (vnoise(p * 9.0 + 3.0) - 0.5) * 0.14);
	return vec2(smoothstep(wide + edge * 0.5, wide - edge * 0.5, z) * border * step(has, much), fract(k.y * 13.1));
}

void fragment() {
	vec3 n = normalize(dir), p = at, u = at * size;
	float px = length(fwidth(u));
	float side = UV2.y;
	if (gone > 0.0 && hash13(floor(vec3(FRAGCOORD.xy, 0.0))) < gone) discard;
	vec3 slope = vec3(0.0), c;
	float rough, spec = 0.42, dark = 1.0;
	through = vec3(0.0);
	float f1 = 1.0 - smoothstep(0.25, 0.9, px * 45.0), f2 = 1.0 - smoothstep(0.25, 0.9, px * 190.0);
	vec4 a = dnoise(p * 5.3 + own), b = dnoise(p * 17.0 + own), g = dnoise(u * 45.0), h = dnoise(u * 190.0);
	float low = dot(p, up) * size + high; // метров над землёй, пока яйцо цело
	if (side < 0.5) {
		// известь: тон чуть гуляет, местами белёсый налёт
		c = mix(base, base2, smoothstep(0.30, 0.72, vnoise(p * 2.3 + own) * 0.7 + a.w * 0.3));
		c *= 0.93 + 0.10 * a.w + 0.06 * b.w;
		float t = p.y + 0.5;
		// к тупому концу рисунок гуще, и ложится он кучами
		float dense = clamp(0.30 + 0.95 * smoothstep(0.80, 0.18, t + (a.w - 0.5) * 0.35) + (vnoise(p * 3.7 + own * 3.0) - 0.5) * 0.9, 0.05, 1.25);
		vec3 q = p / grain + (a.xyz * 0.012 + b.xyz * 0.006);
		vec3 q2 = q + (g.xyz * 0.0022) * f1;
		// глубокие пятна: краска легла раньше, чем нарос верх скорлупы, поэтому они бледные и сизые
		vec2 deep = drip(q * 7.5 + own + 9.0, dense * 0.75, 0.42);
		c = mix(c, mix(c * vec3(0.72, 0.70, 0.74), ink, 0.12), deep.x * 0.62 * inked * (0.35 + 0.65 * max(blots, specks)));
		float wear = 0.38 + 0.70 * smoothstep(0.22, 0.62, vnoise(u * 60.0) * 0.40 + b.w * 0.35 + g.w * 0.25); // краска стёрлась неровно
		if (blots > 0.01) {
			vec2 k = drip(q2 * 10.5 + own, blots * dense * 0.80, 0.50);
			vec2 k2 = drip(q2 * 21.0 + own + 3.0, blots * dense * 0.72, 0.46);
			vec3 tone = mix(ink, ink2, smoothstep(0.35, 0.75, k.y));
			c = mix(c, tone, clamp(k.x * 0.88 * wear, 0.0, 0.94) * inked);
			c = mix(c, mix(ink, ink2, step(0.6, k2.y)), clamp(k2.x * 0.80 * wear, 0.0, 0.92) * inked);
		}
		if (scrawl > 0.01) {
			// каракули: яйцо поворачивалось, пока краска не высохла
			vec4 l = dnoise(vec3(q.x, q.y * 1.5, q.z) * 8.5 + own + a.xyz * 0.22), l2 = dnoise(vec3(q.x, q.y * 1.3, q.z) * 15.0 + own + 20.0);
			float w1 = abs(l.w - 0.5) / max(length(l.xyz), 0.25) + (g.w - 0.5) * 0.030 * f1, w2 = abs(l2.w - 0.5) / max(length(l2.xyz), 0.25) + (g.w - 0.5) * 0.024 * f1;
			float fat = 0.050 * smoothstep(0.35, 0.75, vnoise(q * 11.0 + own)) * (0.4 + dense), e = px / size * 9.0;
			float thin = 0.045 * smoothstep(0.45, 0.70, vnoise(q * 9.0 + own + 40.0)) * (0.3 + dense);
			float line = smoothstep(fat + e, fat - e * 0.3, w1) * smoothstep(0.004, 0.02, fat), hair = smoothstep(thin + e * 1.7, thin - e * 0.5, w2) * smoothstep(0.004, 0.02, thin);
			c = mix(c, mix(ink, ink2, 0.25), clamp(line * wear * 0.90, 0.0, 0.92) * scrawl * inked);
			c = mix(c, ink2, clamp(hair * wear * 0.62, 0.0, 0.80) * scrawl * inked);
		}
		if (specks > 0.01) {
			vec2 k = drip(q * 46.0 + own + 5.0, specks * dense * 0.62, 0.42);
			c = mix(c, mix(ink, ink2, k.y), k.x * 0.80 * inked * wear * (1.0 - smoothstep(0.3, 1.2, px / size * 46.0)));
			c = mix(c, ink2, specks * dense * 0.05 * inked * smoothstep(0.3, 1.2, px / size * 46.0));
		}
		// поры и рябь, как на настоящей скорлупе
		vec3 away;
		float pore = 0.0;
		if (rich > 0.5 && f2 > 0.02) {
			vec3 o = cells(u * 120.0, 0.8, away);
			pore = smoothstep(0.24, 0.12, o.z) * step(fract(o.y * 7.0), 0.55) * f2;
		}
		c *= 1.0 - 0.38 * pore;
		slope = a.xyz * 0.012 + b.xyz * 0.016 + g.xyz * 0.050 * f1 + h.xyz * 0.045 * f2;
		rough = 0.47 + 0.20 * (vnoise(u * 9.0) - 0.4) + 0.10 * (g.w - 0.5);
		// белёсые потёртости
		float rub = smoothstep(0.60, 0.80, vnoise(p * vec3(9.0, 5.0, 9.0) + own) * 0.6 + g.w * 0.4);
		c = mix(c, c * 0.6 + vec3(0.17, 0.16, 0.135), rub * 0.35);
		// низ: сырая земля прилипла пятнами, выше брызги и соломенная труха
		float grime = smoothstep(0.36, 0.02, low / size + (a.w - 0.5) * 0.20 + (b.w - 0.5) * 0.14);
		float mud = smoothstep(0.50, 0.72, grime * 0.86 + (g.w - 0.5) * 0.35 + (vnoise(u * 16.0) - 0.5) * 0.55);
		c *= mix(vec3(1.0), vec3(0.62, 0.52, 0.38), grime * 0.85);
		c = mix(c, vec3(0.115, 0.082, 0.052) * (0.6 + 0.8 * h.w), mud * 0.72);
		vec3 far = p - up * dot(p, up);
		float chaff = smoothstep(0.74, 0.80, vnoise(vec3(atan(far.x, far.z) * 26.0 + low * 30.0, low * 95.0 - atan(far.x, far.z) * 14.0, own))) * smoothstep(0.42, 0.10, low / size + (b.w - 0.5) * 0.2) * f1;
		c = mix(c, vec3(0.42, 0.32, 0.17) * (0.6 + 0.6 * g.w), chaff * 0.75);
		slope += g.xyz * mud * 0.10 * f1;
		rough = mix(rough, 0.92, max(mud * 0.8, grime * 0.5));
		// трещина идёт по излому осколка
		float went = crack * 1.02 - UV.y + (b.w - 0.5) * 0.03, e = UV.x * size;
		float grow = smoothstep(0.0, 0.55, went) * step(0.0001, crack);
		if (went > 0.0 && crack > 0.0 || loose > 0.0) {
			float jag = vnoise(u * 75.0), k = sqrt(size);
			float wide = k * (0.0010 + 0.0033 * grow) * (0.35 + 1.1 * jag);
			// вдоль трещины верхний слой местами осыпался до белой извести
			float chip = smoothstep(0.52, 0.66, vnoise(u * 26.0 + own) * 0.7 + jag * 0.3) * max(grow, loose);
			float bare = k * (0.0012 + 0.017 * chip) * (0.6 + 0.7 * jag) * max(grow, loose);
			float peel = smoothstep(bare + px, bare - px * 0.5, e) * smoothstep(0.6, 2.0, bare / px);
			c = mix(c, vec3(0.50, 0.465, 0.385) * (0.78 + 0.3 * h.w), peel * 0.85);
			c *= 1.0 - 0.35 * smoothstep(px * 1.5 + 0.0015, 0.0, abs(e - bare)) * chip;
			rough = mix(rough, 0.88, peel);
			// издалека тоньше пикселя трещина не бывает, иначе она рвётся в пунктир
			float thin = max(wide, px * 0.75);
			float line = smoothstep(thin + px * 0.7, thin - px * 0.6, e) * clamp(0.50 + 0.5 * wide / px, 0.5, 1.0) * step(0.0, went) * (1.0 - smoothstep(0.25, 0.7, loose));
			c = mix(c, vec3(0.030, 0.019, 0.013), line * 0.96);
			spec *= 1.0 - 0.8 * line;
			// тронутый осколок стоит чуть иначе
			slope += (hash33(vec3(shard, own, 3.0)) - 0.5) * 0.045 * grow;
		}
		through = base * vec3(1.0, 0.54, 0.24) * mix(1.0, 0.45, clamp(1.0 - dot(c, vec3(0.45)) / max(dot(base, vec3(0.45)), 0.05), 0.0, 1.0)) * (1.0 - loose) * smoothstep(-0.02, 0.30, low / size) * (1.0 - 0.8 * mud);
	} else if (side < 1.5) {
		// изнутри влажная плёнка с тонкими сосудами
		c = vec3(0.40, 0.315, 0.225) * (0.80 + 0.22 * a.w + 0.10 * g.w);
		vec4 v = dnoise(p * 6.0 + own + a.xyz * 0.25), v2 = dnoise(p * 14.0 + own + b.xyz * 0.15);
		float e = px / size * 7.0;
		float vein = smoothstep(0.020 + e, 0.0, abs(v.w - 0.5) / max(length(v.xyz), 0.3)) * smoothstep(0.35, 0.6, vnoise(p * 4.0 + 7.0));
		vein += 0.6 * smoothstep(0.016 + e * 2.0, 0.0, abs(v2.w - 0.5) / max(length(v2.xyz), 0.3)) * smoothstep(0.45, 0.65, vnoise(p * 6.0 + 27.0));
		c = mix(c, vec3(0.21, 0.050, 0.032), clamp(vein, 0.0, 1.0) * 0.42);
		// плёнка сошла у края, под ней белая известь
		float torn = smoothstep(0.030, 0.012, UV.x + (vnoise(u * 34.0) - 0.5) * 0.045);
		c = mix(c, vec3(0.47, 0.435, 0.36) * (0.85 + 0.2 * h.w), torn);
		slope = b.xyz * 0.05 + g.xyz * 0.07 * f1;
		float wet = smoothstep(0.35, 0.60, vnoise(p * 7.0 + 60.0)) * (1.0 - torn);
		c *= 1.0 - 0.22 * wet;
		rough = mix(0.62, 0.20, wet);
		dark = mix(mix(0.05, 0.75, apart), 1.0, smoothstep(0.25, 1.0, loose)); // пока закрыто, внутри темно
	} else {
		// излом: столбики извести поперёк, снаружи полоска краски, изнутри плёнка
		float t = COLOR.r;
		vec3 q = u * 130.0;
		float rod = vnoise(vec3(q.x, q.y, q.z));
		c = vec3(0.50, 0.465, 0.385) * (0.68 + 0.38 * rod + 0.14 * h.w);
		c = mix(c, base * 0.85, smoothstep(0.16, 0.05, t + (rod - 0.5) * 0.12));
		c = mix(c, vec3(0.33, 0.25, 0.17), smoothstep(0.82, 0.95, t + (rod - 0.5) * 0.12));
		slope = h.xyz * 0.20 * f2 + g.xyz * 0.12 * f1;
		rough = 0.86;
		dark = mix(0.45, 1.0, smoothstep(0.2, 0.9, loose)) * mix(1.0, 0.06, smoothstep(0.0, 0.6, t) * (1.0 - smoothstep(0.2, 0.9, loose)));
	}
	float wet = soaked * smoothstep(-0.2, 0.6, dot(n, up));
	c *= mix(1.0, 0.80, wet);
	rough = mix(rough, 0.20, wet * 0.8);
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	if (loose > 0.0) m = spun(spin, m);
	ALBEDO = c * dark;
	NORMAL = normalize((VIEW_MATRIX * vec4(ax * m.x + ay * m.y + az * m.z, 0.0)).xyz);
	ROUGHNESS = clamp(rough, 0.08, 1.0);
	SPECULAR = spec * dark;
	// у самой земли света меньше: рядом солома
	AO = mix(mix(0.30, 1.0, smoothstep(-0.02, 0.20, low / size)), 1.0, loose) * mix(0.4, 1.0, dark);
	AO_LIGHT_AFFECT = 0.35;
}

void light() {
	float nl = dot(NORMAL, LIGHT), nv = max(dot(NORMAL, VIEW), 1e-3);
	vec3 lit = LIGHT_COLOR * ATTENUATION;
	// известь чуть пропускает свет, поэтому граница тени мягкая и тёплая
	DIFFUSE_LIGHT += lit * (max(nl, 0.0) + vec3(0.10, 0.045, 0.015) * smoothstep(-0.35, 0.1, nl) * smoothstep(0.5, 0.0, nl)) / PI;
	if (nl > 0.0) {
		vec3 hv = normalize(LIGHT + VIEW);
		float nh = max(dot(NORMAL, hv), 0.0), a2 = pow(ROUGHNESS, 4.0);
		float d = nh * nh * (a2 - 1.0) + 1.0, r = ROUGHNESS * ROUGHNESS;
		float vis = 0.5 / mix(2.0 * nl * nv, nl + nv, r);
		float f = 0.04 * SPECULAR_AMOUNT + (1.0 - 0.04) * pow(1.0 - max(dot(LIGHT, hv), 0.0), 5.0) * 0.6;
		SPECULAR_LIGHT += lit * nl * a2 / (PI * d * d) * vis * f;
	}
	if (LIGHT_IS_DIRECTIONAL && through.r > 0.0) {
		// солнце с той стороны: луч проходит яйцо насквозь, и зверь на его пути виден тенью
		vec3 w = (INV_VIEW_MATRIX * vec4(LIGHT, 0.0)).xyz, l = vec3(dot(w, ax), dot(w, ay), dot(w, az));
		float shade = 0.0;
		float tm = TIME * 0.9 + own;
		vec4 body_[5] = vec4[5](vec4(0.03, -0.10, -0.04, 0.150), vec4(0.10, -0.20, 0.05, 0.110), vec4(-0.07, 0.04, -0.05, 0.105), vec4(-0.02, 0.15, 0.06, 0.080), vec4(-0.14, -0.13, 0.10, 0.055));
		for (int i = 0; i < 5; i++) {
			vec3 o = body_[i].xyz + kick * (0.4 + 0.3 * float(i)) + 0.008 * vec3(sin(tm + float(i)), sin(tm * 1.3 + float(i) * 2.0), cos(tm * 0.8 + float(i) * 1.4));
			vec3 v = o - at;
			v -= l * max(dot(v, l), 0.0);
			shade += exp(-dot(v, v) / (body_[i].w * body_[i].w)) * 1.7;
		}
		float back = smoothstep(-0.25, 0.85, -dot(normalize(dir), l));
		// при высоком солнце снаружи так светло, что просвет почти не виден
		back *= mix(1.0, 0.30, smoothstep(0.12, 0.55, w.y));
		DIFFUSE_LIGHT += LIGHT_COLOR / PI * through * back * (0.07 + 0.93 * exp(-shade * 1.4)) * 0.34 / max(ALBEDO, vec3(0.04));
	}
}
