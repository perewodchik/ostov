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
varying vec3 world;
varying vec3 wn;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
}

void fragment() {
	vec3 p = world * fine;
	vec3 n = normalize(wn);
	vec4 a = dnoise(p * 1.9), b = dnoise(p * 6.3 + a.xyz * 0.25), c1 = dnoise(p * 21.0), d = dnoise(p * 74.0);
	float beds = vnoise(vec3(p.x * 0.8, p.y * 10.0 + a.w * 3.0, p.z * 0.8));
	vec3 away;
	vec3 crack = cells(p * vec3(1.1, 2.3, 1.1) + a.xyz * 0.30 + b.xyz * 0.10 + c1.xyz * 0.022, 0.95, away);
	// трещина рваная: то расходится, то пропадает совсем, иначе видна решётка
	float torn = smoothstep(0.42, 0.66, fbm(p * 1.7 + 21.0));
	float split = (1.0 - smoothstep(0.0, 0.015 + 0.075 * torn * c1.w, crack.x)) * torn;
	vec3 slope = a.xyz * 0.10 + b.xyz * 0.20 + c1.xyz * 0.20 * fade(p, 21.0) + d.xyz * 0.14 * fade(p, 74.0) + away * split * 0.55;
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	vec3 c = mix(stone, pale, smoothstep(0.30, 0.78, a.w * 0.6 + beds * 0.45)) * (0.62 + 0.42 * b.w + 0.30 * c1.w);
	c *= 1.0 - 0.6 * split;
	c = mix(c, c * vec3(1.18, 0.98, 0.80), smoothstep(0.55, 0.8, vnoise(p * 2.7 + 9.0)) * 0.6);
	float spots = smoothstep(0.60, 0.70, fbm(p * 5.2 + 13.0)) * smoothstep(-0.2, 0.4, m.y);
	c = mix(c, mix(lichen, vec3(0.50, 0.53, 0.47), step(0.5, vnoise(p * 1.3))) * (0.7 + 0.5 * d.w), spots * 0.65);
	float green = smoothstep(0.25, 0.75, m.y + (fbm(p * 3.0) - 0.5) * 1.3) * smoothstep(0.42, 0.60, fbm(p * 1.1 + 4.0));
	c = mix(c, moss * (0.55 + 1.0 * c1.w), green * 0.88);
	float wet = smoothstep(0.24, 0.05, world.y - water + (b.w - 0.5) * 0.14);
	c *= mix(1.0, 0.42, wet);
	c *= COLOR.rgb; // у обычных камней белый
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = mix(mix(0.74, 0.96, green), 0.22, wet);
	SPECULAR = 0.42;
	AO = 1.0 - 0.55 * split;
}
