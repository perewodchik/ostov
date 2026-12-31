shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform float water = -0.32;
uniform vec3 stone : source_color = vec3(0.27, 0.29, 0.32);
uniform vec3 pale : source_color = vec3(0.47, 0.455, 0.43);
uniform vec3 moss : source_color = vec3(0.16, 0.27, 0.07);
uniform vec3 lichen : source_color = vec3(0.60, 0.52, 0.27);
// во сколько раз мельче рисунок: для камня у самой камеры
uniform float fine = 1.0;
// высота земли под камнем: у подошвы он темнее и в песке
instance uniform float ground = -100.0;
varying vec3 world;
varying vec3 wn;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
}

float blot(vec3 p) {
	return vnoise(p) * 0.62 + vnoise(p * 2.7 + 5.3) * 0.38;
}

void fragment() {
	vec3 p = world * fine;
	float px = length(fwidth(p));
	vec3 n = normalize(wn);
	vec4 a = dnoise(p * 1.9), b = dnoise(p * 6.3 + a.xyz * 0.25), c1 = dnoise(p * 21.0), d = dnoise(p * 74.0);
	float f1 = 1.0 - smoothstep(0.25, 0.9, px * 21.0), f2 = 1.0 - smoothstep(0.25, 0.9, px * 74.0);
	float beds = vnoise(vec3(p.x * 0.8, p.y * 10.0 + a.w * 3.0, p.z * 0.8));
	vec3 away;
	vec3 crack = cells(p * vec3(1.1, 2.3, 1.1) + a.xyz * 0.30 + b.xyz * 0.10 + c1.xyz * 0.022, 0.95, away);
	// трещина рваная: то расходится, то пропадает совсем, иначе видна решётка
	float torn = smoothstep(0.42, 0.66, blot(p * 1.7 + 21.0));
	float split = (1.0 - smoothstep(0.0, 0.015 + 0.075 * torn * c1.w, crack.x)) * torn;
	// скол: каждый кусок повёрнут по-своему, на стыке ребро. Без этого камень похож на обмылок
	vec3 slope = (fract(crack.y * vec3(13.7, 71.3, 37.9)) - 0.5) * 0.55;
	float dent = 0.0;
	if (rich > 0.5) {
		vec3 away2;
		vec3 chip = cells(p * vec3(4.1, 6.3, 4.1) + b.xyz * 0.22 + c1.xyz * 0.05, 1.0, away2);
		slope += (fract(chip.y * vec3(23.1, 57.7, 91.3)) - 0.5) * 0.52;
		dent = 1.0 - smoothstep(0.0, 0.10, chip.x);
	}
	// острые складки вместо мягких волн
	slope += a.xyz * 0.06 + b.xyz * sign(b.w - 0.5) * 0.16 + c1.xyz * sign(c1.w - 0.5) * 0.20 * f1 + d.xyz * 0.16 * f2 + away * split * 0.55;
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	vec3 c = mix(stone, pale, smoothstep(0.30, 0.78, a.w * 0.6 + beds * 0.45)) * (0.72 + 0.26 * b.w + 0.22 * c1.w);
	// зёрна гранита: светлый шпат и чёрная слюда
	float fg = 1.0 - smoothstep(0.25, 0.9, px * 190.0);
	if (rich > 0.5 && fg > 0.0) {
		float grain = vnoise(p * 190.0 + c1.xyz * 0.4);
		c = mix(c, vec3(0.045), smoothstep(0.30, 0.20, grain) * 0.65 * fg);
		c = mix(c, vec3(0.56, 0.52, 0.48), smoothstep(0.68, 0.80, grain) * 0.45 * fg);
	}
	c *= 1.0 - 0.6 * split;
	c *= 1.0 - 0.25 * dent * c1.w;
	c = mix(c, c * vec3(1.14, 0.98, 0.84), smoothstep(0.55, 0.8, vnoise(p * 2.7 + 9.0)) * 0.6);
	float spots = smoothstep(0.60, 0.68, blot(p * 7.2 + 13.0) + (d.w - 0.5) * 0.10 * f2) * smoothstep(-0.2, 0.4, m.y);
	c = mix(c, mix(lichen, vec3(0.42, 0.44, 0.40), step(0.5, vnoise(p * 1.3))) * (0.7 + 0.5 * d.w), spots * 0.50);
	// мох держится в тени и во впадинах, край у него лохматый
	float green = smoothstep(0.35, 0.62, m.y * 0.7 + n.y * 0.3 + (blot(p * 3.6) - 0.5) * 1.3 + (c1.w - 0.5) * 0.35) * smoothstep(0.42, 0.56, blot(p * 1.3 + 4.0) + (d.w - 0.5) * 0.12 * f2);
	c = mix(c, moss * (0.45 + 0.7 * c1.w + 0.6 * d.w * f2), green * 0.88);
	float high = world.y - water;
	float wet = smoothstep(0.24, 0.05, high + (b.w - 0.5) * 0.14);
	wet = max(wet, soaked * (0.75 + 0.25 * smoothstep(0.0, 0.6, m.y)));
	// полоса прилива: у воды камень тёмный от водорослей, над ней налёт соли
	c = mix(c, vec3(0.055, 0.060, 0.035), smoothstep(0.13, 0.0, high + (b.w - 0.5) * 0.12) * 0.6);
	c *= mix(1.0, 0.45, wet);
	// подошва: тень и песок, который намело и прилип
	float foot = world.y - ground;
	float low = ground > -50.0 ? smoothstep(0.16, 0.0, foot + (b.w - 0.5) * 0.10) : 0.0;
	c = mix(c, vec3(0.34, 0.295, 0.225) * (0.6 + 0.6 * d.w), low * smoothstep(0.35, 0.65, c1.w * 0.6 + b.w * 0.4) * 0.65 * (1.0 - wet));
	c *= COLOR.rgb; // у обычных камней белый
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = mix(mix(0.66 + 0.24 * c1.w, 0.96, green), 0.20, wet);
	SPECULAR = 0.42;
	AO = (1.0 - 0.55 * split) * (1.0 - 0.60 * low);
	AO_LIGHT_AFFECT = 0.4;
}
