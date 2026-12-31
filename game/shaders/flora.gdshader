shader_type spatial;
render_mode cull_disabled, diffuse_lambert_wrap, specular_schlick_ggx;
// Большая зелень: лес, великан, мангры, кусты, грибы, сочные столбики. Сетки строит crates/world/src/flora.rs.
// Мелкой листвы в сетке нет: на каждой ленте-веточке листья вырезаны здесь, поэтому густой полог стоит дёшево.
#include "noise.gdshaderinc"
#include "stir.gdshaderinc"
uniform vec3 dark : source_color = vec3(0.012, 0.034, 0.012);
uniform vec3 light : source_color = vec3(0.170, 0.255, 0.070);
uniform vec3 bark : source_color = vec3(0.155, 0.125, 0.100);
uniform vec3 petal : source_color = vec3(0.77, 0.33, 0.12);
/// Насколько размашисто качается, м.
uniform float sway = 0.25;
/// Как далеко от корня чувствует удар по стволу.
uniform float wide = 1.5;
/// Низкое гнётся под зверем, высокое нет.
uniform float low = 0.0;
/// Под пологом сумрачно и там, куда тени от солнца уже не достают.
uniform float gloom = 0.0;
/// Во сколько раз борозды коры мельче: у толстого ствола их больше.
uniform float grain = 1.0;
uniform float reach = 0.0;
/// Насколько темно вокруг: ставит Shore.paint. Ночью светятся пластинки под шляпками.
uniform float night = 0.0;
varying vec3 place;
varying vec3 out_;
varying flat float tissue;
varying float seed;
varying float high;

void vertex() {
	vec3 root = MODEL_MATRIX[3].xyz;
	seed = INSTANCE_CUSTOM.x;
	tissue = floor(COLOR.b * 15.0 + 0.5);
	if (reach > 0.0) VERTEX *= smoothstep(reach, reach * 0.85, distance(root.xz, MAIN_CAM_INV_VIEW_MATRIX[3].xz));
	high = VERTEX.y;
	mat3 back = inverse(mat3(MODEL_MATRIX));
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float flex = COLOR.g;
	if (tissue > 7.5) flex = INSTANCE_CUSTOM.w; // плод качается вместе с веткой, пока висит
	// порыв общий для всего, что стоит рядом: плоды не отрываются от листвы
	float gust = vnoise(vec3(w.xz * 0.16 - vec2(TIME * 0.7, TIME * 0.3), 0.0)) + 0.25 * sin(TIME * 1.7 + w.x * 0.7 + w.z * 0.5);
	vec3 go = vec3(0.8, 0.0, 0.5) * (gust - 0.4) * sway * flex;
	if (tissue == 1.0) {
		// каждая веточка трепещет сама
		float k = w.x * 2.1 + w.z * 1.7;
		go += vec3(sin(TIME * 2.3 + k), cos(TIME * 2.9 + k * 1.3), sin(TIME * 2.6 + k * 0.7)) * 0.030 * flex * UV.y * (0.4 + gust);
	}
	for (int i = 0; i < knocks; i++) {
		vec2 off = root.xz - knock[i].xy;
		float t0 = knock[i].z;
		float much = knock[i].w * exp(-t0 * 2.6) * sin(t0 * 17.0 + 0.5) * smoothstep(wide, wide * 0.3, length(off));
		go += vec3(off.x, 0.25 * sin(t0 * 23.0 + w.x * 3.0), off.y) / max(length(off), 0.3) * much * flex * 0.42;
	}
	if (wakes > 0 && low > 0.0) {
		vec2 push = wash(root.xz);
		go += vec3(push.x, -0.2 * length(push), push.y) * flex * 0.75 * low;
	}
	w += go;
	if (beasts > 0 && low > 0.0) w = mix(w, yield_to(w, root.y), low);
	VERTEX = (inverse(MODEL_MATRIX) * vec4(w, 1.0)).xyz;
	place = w;
	out_ = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

// Листья на веточке: пары по бокам, наклонены вперёд. x: край (плюс внутри), y: поперёк листа, z: своё число листа.
vec3 sprig(vec2 uv, float pairs) {
	float x = abs(uv.x), y = uv.y * pairs - x * pairs * 0.24 + 0.12;
	float row = floor(y), f = fract(y) - 0.5;
	float own = hash13(vec3(row, sign(uv.x) + 3.0, floor(place.x * 0.8) + floor(place.y * 0.8) * 7.0 + floor(place.z * 0.8) * 13.0));
	float body = (row + 0.5) / pairs;
	float len = (0.50 + 0.50 * sin(PI * clamp(body * 0.85 + 0.12, 0.0, 1.0))) * (0.62 + 0.42 * own);
	float a = x / max(len, 0.05);
	float w = a < 1.0 ? 1.04 * sqrt(a + 0.02) * pow(1.0 - a, 0.62) : -1.0;
	// вдали листья сливаются, иначе крона рябит и редеет
	w += 0.26 * smoothstep(0.2, 0.9, fwidth(uv.y) * pairs) * step(a, 1.0);
	float in_ = (row < 0.0 || row >= pairs) ? -1.0 : w - abs(f);
	in_ = max(in_, 0.05 - x * 2.0); // сам прутик
	return vec3(in_, f, own);
}

void fragment() {
	float tone = COLOR.r, far = -VERTEX.z;
	vec3 n = FRONT_FACING ? NORMAL : -NORMAL;
	vec3 c = bark;
	float rough_ = 0.88, thin = 0.0, shade = mix(0.35, 1.0, tone);
	vec3 own_tone = mix(vec3(0.82, 0.93, 0.92), vec3(1.15, 1.06, 0.76), fract(seed * 17.0));
	if (tissue == 1.0) {
		vec3 leaf = sprig(UV, floor(COLOR.a * 16.0 + 0.5));
		if (leaf.x < 0.0) discard;
		if (!IN_SHADOW_PASS && melts(place, FRAGCOORD.xy, 1.0)) discard;
		c = mix(dark, light, clamp(tone * (0.72 + 0.55 * leaf.z), 0.0, 1.0)) * own_tone;
		// редкие листья желтеют, половинки листа ловят свет по-разному
		c = mix(c, vec3(0.30, 0.25, 0.06), step(0.982, leaf.z) * 0.45);
		c *= mix(0.80, 1.10, smoothstep(0.0, 0.16, abs(leaf.y))) * mix(0.90, 1.08, step(0.0, leaf.y));
		// свет у кроны общий, как у шара, поэтому изнанка нормаль не меняет
		n = normalize(NORMAL + (VIEW_MATRIX * vec4(vec3(leaf.z, fract(leaf.z * 7.0), fract(leaf.z * 13.0)) - 0.5, 0.0)).xyz * 0.75);
		rough_ = 0.50;
		thin = 1.0;
	} else {
		// плод не тает: его высматривают
		if (!IN_SHADOW_PASS && tissue != 8.0 && melts(place, FRAGCOORD.xy, tissue == 0.0 ? 0.60 : 1.1)) discard;
		if (tissue == 2.0) {
			// мясистый лист: светлая жилка посередине, боковые к краям, между ними вздуто
			float side = abs(UV.x), rib = fract((UV.y - side * 0.22) * 9.0) - 0.5;
			float vein = max(smoothstep(0.07, 0.0, side), 0.55 * smoothstep(0.10, 0.0, abs(rib)) * smoothstep(1.0, 0.7, side));
			float near = 1.0 - smoothstep(9.0, 22.0, far);
			c = mix(dark, light, 0.35 + 0.65 * tone) * own_tone * (0.86 + 0.28 * COLOR.a);
			c = mix(c, light * 1.35, vein * 0.55 * near) * (1.0 - 0.14 * smoothstep(0.25, 0.5, abs(rib)) * near);
			c = mix(c, vec3(0.26, 0.17, 0.06), smoothstep(0.62, 0.80, vnoise(place * 9.0)) * smoothstep(0.7, 1.0, max(side, UV.y)) * 0.8);
			n = normalize(n + (VIEW_MATRIX * vec4(0.0, 0.6, 0.0, 0.0)).xyz * 0.6);
			rough_ = 0.36;
			thin = 0.8;
			shade = mix(0.45, 1.0, UV.y);
		} else if (tissue == 3.0) {
			// пластинки под шляпкой, ночью светятся
			float k = fract(UV.x * 7.0);
			float gill = smoothstep(0.0, 0.35, k) * smoothstep(1.0, 0.65, k);
			c = mix(vec3(0.24, 0.19, 0.13), vec3(0.62, 0.55, 0.42), gill * (0.4 + 0.6 * UV.y));
			EMISSION = vec3(0.045, 0.46, 0.37) * night * (0.25 + 0.75 * gill) * (0.65 + 0.35 * sin(TIME * 0.8 + seed * 30.0)) * 1.1;
			thin = 0.4;
		} else if (tissue == 4.0) {
			// шляпка: рыжая или бурая, к краю светлее, с бородавками
			float hue = fract(seed * 9.0 + COLOR.r * 0.35);
			vec3 cap = mix(vec3(0.19, 0.085, 0.045), vec3(0.42, 0.21, 0.10), hue);
			cap = mix(cap, vec3(0.50, 0.42, 0.29), smoothstep(0.75, 0.95, hue));
			c = mix(cap * 1.75, cap, smoothstep(0.0, 0.45, UV.y)) * (0.80 + 0.40 * vnoise(vec3(cos(UV.x) * 5.0, UV.y * 2.0, sin(UV.x) * 5.0)));
			float wart = smoothstep(0.70, 0.78, vnoise(vec3(cos(UV.x) * (1.0 - UV.y) * 16.0, 3.0, sin(UV.x) * (1.0 - UV.y) * 16.0)));
			c = mix(c, vec3(0.62, 0.55, 0.42), wart * 0.8 * (1.0 - smoothstep(4.0, 12.0, far)));
			// свет из-под края чуть просвечивает
			EMISSION = vec3(0.03, 0.34, 0.27) * night * smoothstep(0.35, 0.0, UV.y) * 0.35;
			rough_ = 0.34;
			thin = 0.35;
		} else if (tissue == 5.0) {
			// сочная мякоть: сизый налёт, рёбра с колючками
			float ridge = COLOR.a > 0.5 ? pow(abs(sin(UV.x * 4.0)), 6.0) : 0.0;
			c = mix(vec3(0.060, 0.095, 0.050), vec3(0.175, 0.235, 0.120), tone) * own_tone;
			c = mix(c, vec3(0.38, 0.42, 0.33), 0.35 * smoothstep(0.4, 0.7, vnoise(place * 5.0)));
			float spine = ridge * smoothstep(0.32, 0.5, abs(fract(UV.y * 17.0) - 0.5)) * (1.0 - smoothstep(6.0, 14.0, far));
			c = mix(c, vec3(0.70, 0.60, 0.42), spine);
			rough_ = 0.46;
			thin = 0.25;
		} else if (tissue == 6.0) {
			// подушка или ножка гриба
			if (COLOR.a > 0.3) {
				vec3 away;
				vec3 tuft = cells(place * 26.0, 0.9, away);
				float near = 1.0 - smoothstep(6.0, 18.0, far);
				c = mix(vec3(0.090, 0.105, 0.045), vec3(0.330, 0.335, 0.175), tone * mix(0.75, 0.35 + 0.9 * smoothstep(0.6, 0.0, tuft.z), near)) * mix(vec3(1.0), vec3(1.25, 0.95, 0.70), fract(seed * 7.0) * 0.7);
				n = normalize(n - (VIEW_MATRIX * vec4(away, 0.0)).xyz * 0.45 * near);
				float bloom = step(0.93, tuft.y) * smoothstep(0.35, 0.2, tuft.z) * step(0.45, fract(seed * 3.0));
				c = mix(c, vec3(0.75, 0.70, 0.52), bloom * near);
			} else c = vec3(0.50, 0.43, 0.32) * (0.75 + 0.4 * vnoise(place * vec3(60.0, 9.0, 60.0)));
			rough_ = 0.92;
		} else if (tissue == 7.0) {
			c = petal * (0.6 + 0.8 * UV.y);
			thin = 0.9;
			rough_ = 0.6;
		} else if (tissue == 8.0) {
			if (COLOR.a > 0.5) {
				c = mix(vec3(0.115, 0.075, 0.045), vec3(0.23, 0.17, 0.09), vnoise(vec3(UV.x * 5.0, UV.y * 1.5, seed * 9.0))) * (0.7 + 0.6 * vnoise(vec3(UV.x * 26.0, UV.y * 4.0, 2.0)));
				rough_ = 0.85;
			} else {
				// спелый плод: охра с румянцем, крап и влажный блик
				c = mix(vec3(0.52, 0.175, 0.018), vec3(0.42, 0.060, 0.014), smoothstep(0.2, 0.85, UV.y + 0.35 * (vnoise(vec3(UV.x, UV.y * 2.0, seed * 20.0)) - 0.5)));
				c = mix(c, vec3(0.58, 0.34, 0.09), smoothstep(0.72, 0.80, vnoise(vec3(UV.x * 9.0, UV.y * 22.0, seed))) * 0.5);
				rough_ = 0.34;
				thin = 0.10;
			}
			shade = 1.0;
		} else {
			// кора: продольные борозды, пятна лишайника и мох там, где сыро и куда не светит солнце
			// вдоль ветки борозды петляют и рвутся, иначе кора полосатая
			float bend = UV.x + 0.55 * (vnoise(vec3(UV.y * 1.7, UV.x * 0.8, seed)) - 0.5);
			vec3 q = vec3(cos(bend) * 2.2 * grain, UV.y * 1.1 * sqrt(grain), sin(bend) * 2.2 * grain);
			vec4 deep = dnoise(q * vec3(3.0, 1.6, 3.0));
			float near = 1.0 - smoothstep(16.0, 46.0, far);
			float crack = smoothstep(0.02, 0.36, abs(deep.w - 0.5) * 2.0);
			float fibre = vnoise(q * vec3(11.0, 3.5, 11.0));
			c = bark * mix(1.0, mix(0.50, 1.08, crack) * (0.62 + 0.55 * fibre + 0.25 * vnoise(place * 60.0)), near) * mix(0.85, 1.15, fract(seed * 13.0));
			c = mix(c, vec3(0.36, 0.37, 0.31), smoothstep(0.60, 0.74, fbm(place * vec3(1.7, 0.9, 1.7))) * 0.45);
			float damp = COLOR.a * 0.85 + 0.45 * out_.y - 0.18 * out_.z - 0.30;
			float grown = fbm(place * vec3(2.6, 1.6, 2.6) + 4.0);
			float fluff = fbm(place * 21.0);
			float moss = smoothstep(0.60, 0.44, grown + 0.12 * fibre + 0.30 * (fluff - 0.5) - damp * 0.42) * smoothstep(0.12, 0.35, COLOR.a);
			vec3 green = mix(vec3(0.040, 0.060, 0.014), vec3(0.150, 0.190, 0.045), mix(0.4, smoothstep(0.25, 0.75, 0.6 * fluff + 0.4 * vnoise(place * 95.0)), near));
			c = mix(c, green, moss * 0.92);
			n = normalize(n - (VIEW_MATRIX * vec4(cross(out_, vec3(0.0, 1.0, 0.0)) * deep.x * 0.35 + vec3(0.0, deep.y * 0.10, 0.0), 0.0)).xyz * near * (1.0 - 0.6 * moss));
			rough_ = mix(0.86, 0.97, moss) - 0.25 * soaked * (1.0 - moss);
		}
	}
	// под пологом темно и там, где теней от солнца уже нет
	float under = gloom * smoothstep(38.0, 62.0, far) * smoothstep(12.0, 5.0, high);
	ALBEDO = c * (1.0 - 0.62 * under);
	NORMAL = n;
	ROUGHNESS = rough_;
	SPECULAR = mix(0.28, 0.14, gloom);
	AO = shade * (1.0 - 0.5 * under);
	AO_LIGHT_AFFECT = 0.35;
	BACKLIGHT = c * vec3(1.15, 1.20, 0.45) * thin * (1.0 - 0.6 * under);
}
