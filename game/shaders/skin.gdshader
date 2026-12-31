shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "hide.gdshaderinc"
#include "touch.gdshaderinc"
#include "wild.gdshaderinc"

varying vec4 rest;
varying vec4 more;
varying vec3 obj_n;
varying vec3 at;
varying flat float owner;
varying vec3 place;
const float WATER = -0.32;

void vertex() {
	rest = CUSTOM0;
	more = CUSTOM2;
	obj_n = NORMAL;
	owner = CUSTOM1.w;
	at = VERTEX;
	VERTEX = plop(VERTEX, NORMAL);
	place = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// голая кожа под шерстью чуть глубже, чтобы не просвечивала между пучками
}

void fragment() {
	if (gone(FRAGCOORD.xy, TIME)) discard;
	vec3 p = rest.xyz;
	if (only >= 0.0 && (owner < 0.5 || whole) && distance(p, crop.xyz) > crop.w) discard;
	if (only >= 0.0 && dot(p, trim.xyz) < trim.w) discard;
	vec3 n = normalize(obj_n);
	float px = length(fwidth(p));
	float bare = COLOR.a, wet = more.y, flesh = more.w, open = COLOR.r, thin = more.z;
	float limb = clamp(-rest.w, 0.0, 1.0), head = clamp(rest.w, 0.0, 1.0);
	vec3 slope = vec3(0.0); // насколько кожа наклонена, в долях
	float rough = mix(0.74, 0.44, gloss);
	float pit = 0.0, own = 0.5, seen_ = 0.0;
	vec3 heart = p;

	// складки у суставов и крупная мятость
	vec4 fold = dnoise(p * 26.0 + dnoise(p * 9.0).xyz * 0.6);
	slope += fold.xyz * 0.10 * (1.0 - bare * 0.5);
	float tone = 1.0;

	if (cover == 1) {
		// чешуя: на спине крупная, на морде, животе и пальцах мелкая
		// размер ступенчатый: плавно менять его нельзя, узор растягивается в полосы
		float little = smoothstep(0.35, 0.65, max(max(head * 0.9, limb * smoothstep(0.3, 0.9, COLOR.b)), COLOR.g * 0.62) + (fold.w - 0.5) * 0.25);
		vec3 away = vec3(0.0), k = vec3(0.0), w, to;
		float lod = 1.0 - smoothstep(0.25, 0.9, px * 0.8 / (grain * mix(1.0, 0.56, little)));
		if (little < 0.999) { k += plates(p / grain, 0.72, w, to) * (1.0 - little); away += w * (1.0 - little); if (little < 0.5) heart = p + to * grain; }
		if (little > 0.001) { k += plates(p / (grain * 0.56), 0.72, w, to) * little; away += w * little; if (little >= 0.5) heart = p + to * grain * 0.56; }
		float dome = smoothstep(0.0, 0.42, k.x);
		slope += away * (1.0 - dome) * 0.62 * lod * (1.0 - bare);
		pit = (1.0 - smoothstep(0.0, 0.16, k.x)) * lod * (1.0 - bare);
		own = k.y;
		seen_ = lod;
		tone = mix(1.0, 0.78 + 0.44 * k.y, lod) * (1.0 - 0.62 * pit);
		// чешуйка истёрта посередине и матовая у края
		rough = mix(rough + 0.16, rough - 0.20 * k.y + 0.10 * fold.w, dome);
		// мельчайшие бороздки на каждой чешуйке
		vec4 micro = dnoise(p * 520.0);
		slope += micro.xyz * 0.06 * (1.0 - smoothstep(0.25, 0.9, px * 420.0)) * (1.0 - bare);
	} else {
		// кожа: сеточка морщин и поры
		vec3 away, to;
		// под шерстью своя мелкая сетка, длина меха тут ни при чём
		float net = cover == 2 ? 0.007 : grain;
		float lod = (1.0 - smoothstep(0.25, 0.9, px * 1.1 / net)) * (1.0 - thin);
		vec3 k = plates(p / net * vec3(1.0, 1.25, 1.0) + fold.xyz * 0.12, 0.95, away, to);
		float crack = 1.0 - smoothstep(0.0, 0.20, k.x);
		slope += away * crack * 0.46 * lod * (1.0 - bare);
		pit = crack * lod * 0.6 * (1.0 - bare);
		own = k.y;
		seen_ = lod * 0.8;
		heart = p + to * net;
		tone = (1.0 - 0.34 * pit) * mix(1.0, 0.84 + 0.32 * k.y, lod);
		rough += 0.14 * crack - 0.12 * k.y * lod;
		if (cover == 0 && rich > 0.5) {
			// крупные борозды поверх мелкой сетки: шкура делится на дольки, а дольки на зёрна
			vec3 away3;
			vec3 lobe = cells(p / net * vec3(0.23, 0.30, 0.23) + fold.xyz * 0.16 + (fold.w - 0.5) * 0.25, 1.0, away3);
			float furrow = (1.0 - smoothstep(0.0, 0.11, lobe.x)) * (1.0 - bare) * (1.0 - thin) * smoothstep(0.30, 0.60, fold.w * 0.5 + lobe.y * 0.5);
			slope += away3 * furrow * 0.40;
			tone *= (1.0 - 0.30 * furrow) * (0.90 + 0.20 * lobe.y);
			pit = max(pit, furrow * 0.6);
			rough += 0.12 * furrow + 0.14 * (lobe.y - 0.5);
		}
		vec4 micro = dnoise(p * 380.0);
		slope += micro.xyz * 0.07 * (1.0 - smoothstep(0.25, 0.9, px * 300.0));
	}

	// рисунок собран из целых чешуек и зёрен, поэтому край у него зернистый, а не размытый
	vec4 look = COLOR;
	look.g = clamp(look.g + (own - 0.5) * 0.16 * seen_ * (1.0 - bare), 0.0, 1.0);
	vec4 mark_ = more;
	mark_.x += (own - 0.5) * scale * 0.10 * seen_;
	vec3 c = coat(vec4(mix(p, heart, seen_ * (1.0 - bare)), rest.w), look, mark_, n);
	if (cover == 1) c = mix(c, c * vec3(0.78, 1.08, 1.20) + 0.015, smoothstep(0.75, 1.0, own) * 0.5 * seen_);
	c *= tone;

	slope *= 1.0 - 0.8 * smoothstep(0.3, 0.9, thin);
	// нос, веки, губы, подушечки: своя тёмная влажная кожа
	float lip = bare * (1.0 - flesh);
	if (lip > 0.01) {
		vec3 away2;
		vec3 pebble = cells(p * 260.0, 0.9, away2);
		slope += away2 * (1.0 - smoothstep(0.0, 0.35, pebble.x)) * 0.30 * lip * (1.0 - smoothstep(0.25, 0.9, px * 200.0));
		c = mix(c, mix(mark, vec3(0.05, 0.035, 0.04), 0.5) * (0.8 + 0.4 * pebble.y), lip * 0.92);
	}
	c = mix(c, vec3(0.62, 0.16, 0.17) * (0.7 + 0.6 * fold.w), flesh);
	rough = mix(rough, 0.30, max(wet, bare * 0.5));

	// пыль: лежит сверху, забивается в морщины, на ногах её больше. Без неё тёмная шкура как литая
	float dry = (1.0 - bare) * (1.0 - flesh) * (1.0 - wet);
	float dust = dry * clamp((0.04 + 0.08 * smoothstep(0.2, 0.9, n.y)) * (0.35 + 1.3 * fold.w) + limb * smoothstep(0.55, 1.0, COLOR.b) * 0.14 * smoothstep(0.15, 0.85, fold.w * 0.7 + own * 0.3) + 0.09 * pit, 0.0, 0.4);
	// у воды шкура мокрая: темнее, гуще цветом и блестит
	float soak = smoothstep(0.17, 0.02, place.y - WATER + (fold.w - 0.5) * 0.10) * (1.0 - flesh);
	soak = max(soak, soaked * 0.72 * (1.0 - flesh));
	if (cover != 2) c = mix(c, vec3(0.33, 0.265, 0.185), dust * (1.0 - soak));
	rough = mix(rough + dust * 0.4, 0.20 + 0.10 * pit, soak * 0.85);
	c *= mix(1.0, 0.55, soak);

	// в складках темнее и теплее: свет там уже прошёл через кожу
	float crease = 1.0 - smoothstep(0.25, 0.95, open);
	c = mix(c, c * mix(vec3(0.42, 0.30, 0.34), vec3(0.75), 0.25), crease * 0.8);
	if (cover == 2) {
		c = c * mix(0.52, 1.0, bare);
		rough = mix(0.95, rough, bare);
	}
	ALBEDO = max(c * dye.rgb, vec3(0.004));
	vec3 bent = normalize(n - (slope - dot(slope, n) * n));
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(bent, 0.0)).xyz);
	ROUGHNESS = clamp(rough + 0.16 * (fold.w - 0.5), 0.12, 1.0);
	SPECULAR = mix(0.40, 0.55, max(wet, soak));
	AO = mix(1.0, open, 0.9) * (1.0 - 0.5 * pit);
	AO_LIGHT_AFFECT = 0.35;
	// просвечивает тонкое, а не всё тело: иначе оно восковое
	SSS_STRENGTH = cover == 2 ? 0.05 : mix(0.09, 0.34, thin);
	BACKLIGHT = vec3(0.85, 0.28, 0.18) * thin * 0.45;
	RIM = 0.06;
	RIM_TINT = 0.6;
	EMISSION = warm(owner, clamp(dot(NORMAL, VIEW), 0.0, 1.0), at);
}
