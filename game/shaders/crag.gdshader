shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
// Скалы издалека: тёмный базальт столбами или слоистый камень игл.
// COLOR.r: насколько место открыто, g: своё число столба или иглы. UV.x: метров до земли.
uniform float water = -0.32;
uniform vec3 stone : source_color = vec3(0.17, 0.165, 0.16);
uniform vec3 pale : source_color = vec3(0.36, 0.34, 0.31);
uniform vec3 rust : source_color = vec3(0.38, 0.22, 0.12);
uniform vec3 moss : source_color = vec3(0.19, 0.26, 0.08);
uniform float beds = 0.0; // 1: слои разного цвета
uniform float green_ = 1.0; // сколько мха
uniform float birds = 0.0; // 1: наверху белёсые потёки
uniform vec3 sun = vec3(-0.57, 0.55, 0.61); // откуда светит
varying vec3 world;
varying vec3 wn;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
}

void fragment() {
	vec3 p = world, n = normalize(wn);
	float px = length(fwidth(p));
	float open = COLOR.r, own = COLOR.g, foot = UV.x;
	vec4 a = dnoise(p * 0.45), b = dnoise(p * 1.9 + a.xyz * 0.3), c1 = dnoise(p * 7.7 + b.xyz * 0.2), d = dnoise(p * 34.0), e = dnoise(p * 120.0);
	float f1 = 1.0 - smoothstep(0.25, 0.9, px * 7.7), f2 = 1.0 - smoothstep(0.25, 0.9, px * 34.0), f3 = 1.0 - smoothstep(0.25, 0.9, px * 120.0);
	// слои лежат с тем же наклоном, что и полки в сетке
	float lie = p.y + 0.10 * p.x + 0.05 * p.z + 0.5 * (a.w - 0.5) + 0.10 * (b.w - 0.5);
	float thin = 1.0 - smoothstep(0.25, 0.9, px * 5.0);
	float layer = vnoise(vec3(0.0, lie * 0.62, 3.0)), seam = vnoise(vec3(p.x * 0.10, lie * 4.6, p.z * 0.10));
	float cut = smoothstep(0.30, 0.22, seam) * beds * thin;
	// скол: каждый кусок повёрнут по-своему
	vec3 away;
	vec3 chip = cells(p * mix(vec3(1.5, 0.9, 1.5), vec3(1.1, 2.6, 1.1), beds) + a.xyz * 0.25 + c1.xyz * 0.03, 1.0, away);
	vec3 slope = (fract(chip.y * vec3(13.7, 71.3, 37.9)) - 0.5) * 0.36;
	float split = 1.0 - smoothstep(0.0, 0.05, chip.x + 0.05 * (c1.w - 0.5));
	split *= smoothstep(0.42, 0.62, vnoise(p * 0.9 + 9.0));
	if (rich > 0.5 && f1 > 0.0) {
		vec3 away2;
		vec3 chip2 = cells(p * vec3(4.7, 6.5, 4.7) + b.xyz * 0.25, 1.0, away2);
		slope += (fract(chip2.y * vec3(23.1, 57.7, 91.3)) - 0.5) * 0.42 * f1;
	}
	slope += a.xyz * 0.05 + b.xyz * sign(b.w - 0.5) * 0.13 + c1.xyz * sign(c1.w - 0.5) * 0.17 * f1 + d.xyz * 0.17 * f2 + e.xyz * 0.12 * f3 + away * split * 0.35;
	slope.y += cut * 0.5;
	// где свет скользит вдоль стены, мелкий рельеф гасим: иначе он ловит солнце там, где карта теней рябит точками
	float glance = dot(n, sun);
	slope *= max(smoothstep(0.02, 0.34, glance), smoothstep(-0.10, -0.45, glance));
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	vec3 c = mix(stone, pale, smoothstep(0.25, 0.85, a.w * 0.45 + b.w * 0.30 + own * 0.28 + 0.12 * (c1.w - 0.5)));
	// слои: серый, охристый, светлый
	c = mix(c, mix(rust, pale * 1.25, smoothstep(0.35, 0.65, vnoise(vec3(lie * 0.9, 8.0, 0.0)))), beds * smoothstep(0.45, 0.62, layer) * 0.70);
	c *= 1.0 - 0.45 * cut;
	c *= 0.74 + 0.22 * b.w + 0.22 * c1.w + 0.16 * d.w * f2;
	c = mix(c, rust * (0.6 + 0.6 * c1.w), smoothstep(0.58, 0.76, vnoise(p * vec3(0.9, 0.35, 0.9) + 17.0) + 0.10 * (c1.w - 0.5)) * 0.42 * (1.0 - beds * 0.5));
	c *= 1.0 - 0.55 * split;
	// в щелях темно, там не бывает солнца
	c *= mix(0.42, 1.0, smoothstep(0.10, 0.80, open));
	// потёки дождя вниз по стене
	float wall = 1.0 - smoothstep(0.35, 0.75, abs(n.y));
	float run = smoothstep(0.55, 0.78, vnoise(vec3(p.x * 1.6, p.y * 0.12, p.z * 1.6) + 5.0) + 0.08 * (c1.w - 0.5));
	c *= 1.0 - 0.40 * run * wall;
	float high = world.y - water;
	float guano = birds * smoothstep(0.56, 0.72, vnoise(vec3(p.x * 2.1, p.y * 0.22, p.z * 2.1) + 31.0) + 0.16 * (n.y) + 0.10 * (c1.w - 0.5)) * smoothstep(5.0, 11.0, high);
	c = mix(c, vec3(0.60, 0.58, 0.53) * (0.8 + 0.3 * c1.w), guano * 0.45);
	float up = smoothstep(0.35, 0.75, m.y * 0.5 + n.y * 0.5 + (c1.w - 0.5) * 0.35);
	float spots = smoothstep(0.60, 0.68, vnoise(p * 3.7 + 13.0) * 0.6 + vnoise(p * 9.7) * 0.4 + (d.w - 0.5) * 0.10 * f2);
	c = mix(c, mix(vec3(0.58, 0.44, 0.17), vec3(0.45, 0.47, 0.40), step(0.42, vnoise(p * 0.8))) * (0.7 + 0.5 * d.w), spots * 0.24 * smoothstep(-0.5, 0.4, n.y) * smoothstep(1.2, 2.4, high));
	float green = up * smoothstep(0.40, 0.58, vnoise(p * 0.8 + 4.0) * 0.6 + vnoise(p * 2.9) * 0.4 + (d.w - 0.5) * 0.10 * f2) * smoothstep(1.0, 2.6, high);
	c = mix(c, moss * (0.5 + 0.7 * c1.w + 0.5 * d.w * f2), green * 0.86 * green_);
	// у моря: полоса водорослей, над ней ракушки и соль
	float line = high + (b.w - 0.5) * 0.5;
	c = mix(c, vec3(0.42, 0.42, 0.38) * (0.6 + 0.8 * d.w), smoothstep(1.5, 1.0, line) * smoothstep(0.55, 0.85, line) * 0.40 * step(high, 3.0));
	c = mix(c, vec3(0.050, 0.058, 0.030) * (0.6 + 0.8 * c1.w), smoothstep(0.75, 0.40, line) * 0.80);
	float wet = max(smoothstep(0.85, 0.35, line), soaked * (0.75 + 0.25 * up));
	c *= mix(1.0, 0.52, wet);
	// подошва темнее, туда намело
	float low = smoothstep(0.55, 0.0, foot + (b.w - 0.5) * 0.35) * smoothstep(0.4, 0.9, high);
	c = mix(c, vec3(0.20, 0.175, 0.125) * (0.6 + 0.7 * c1.w), low * 0.65);
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = mix(mix(0.70 + 0.22 * c1.w, 0.96, green * green_), 0.24, wet);
	SPECULAR = 0.42;
	AO = mix(0.35, 1.0, smoothstep(0.05, 0.85, open)) * (1.0 - 0.5 * split) * (1.0 - 0.45 * low);
	AO_LIGHT_AFFECT = 0.4;
}
