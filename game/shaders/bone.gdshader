shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "noise.gdshaderinc"
// Кость, которая сто лет лежит на ветру: выбеленная сверху, трещины вдоль, поры, у песка бурая.
// COLOR.rgb: вдоль чего тянется кость, a: насколько место открыто. UV.x: метров до песка.
uniform vec3 bone : source_color = vec3(0.851, 0.804, 0.706);
uniform vec3 stain : source_color = vec3(0.44, 0.33, 0.21);
uniform vec3 lichen : source_color = vec3(0.60, 0.44, 0.16);
uniform vec3 moss : source_color = vec3(0.25, 0.30, 0.12);
uniform vec3 sun = vec3(-0.57, 0.55, 0.61); // откуда светит
varying vec3 world;
varying vec3 wn;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
}

void fragment() {
	vec3 n = normalize(wn), p = world;
	vec3 dir = normalize(COLOR.rgb * 2.0 - 1.0 + vec3(0.001));
	float open = COLOR.a, foot = UV.x;
	float px = length(fwidth(p));
	// вдоль кости узор вытянут всемеро
	vec3 q = p - dir * dot(p, dir) * 0.86;
	vec4 a = dnoise(p * 1.3), b = dnoise(q * 5.0 + a.xyz * 0.2), c1 = dnoise(q * 19.0 + b.xyz * 0.15), d = dnoise(p * 64.0);
	float f1 = 1.0 - smoothstep(0.25, 0.9, px * 19.0), f2 = 1.0 - smoothstep(0.25, 0.9, px * 64.0);
	// трещины там, где слой кости рассохся: тонкие, вдоль, местами
	float dry = smoothstep(0.40, 0.68, vnoise(p * 1.9 + 7.0));
	float line = abs(b.w - 0.5) + 0.05 * (c1.w - 0.5);
	float split = (1.0 - smoothstep(0.004, 0.026 + 0.026 * dry, line)) * (0.32 + 0.75 * dry);
	float hair = (1.0 - smoothstep(0.0, 0.05, abs(c1.w - 0.5))) * 0.45 * f1 * dry;
	// поры: губчатая кость видна там, где верхний слой стёрся
	float worn = smoothstep(0.50, 0.72, vnoise(p * 2.6 + 31.0) + 0.10 * (c1.w - 0.5));
	float pores = 0.0;
	if (rich > 0.5 && px * 46.0 < 0.8) {
		vec3 away;
		float hole = cells(p * 46.0, 0.9, away).z;
		pores = (1.0 - smoothstep(0.16, 0.34, hole)) * worn * (1.0 - smoothstep(0.35, 0.8, px * 46.0));
	}
	vec3 slope = a.xyz * 0.07 + b.xyz * 0.17 + c1.xyz * 0.15 * f1 + d.xyz * (0.07 + 0.12 * worn) * f2;
	slope += b.xyz * sign(b.w - 0.5) * split * 0.55;
	// где свет скользит вдоль стены, мелкий рельеф гасим: иначе он ловит солнце там, где карта теней рябит точками
	float glance = dot(n, sun);
	slope *= max(smoothstep(0.02, 0.34, glance), smoothstep(-0.10, -0.45, glance));
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	vec3 c = bone * (0.38 + 0.20 * a.w + 0.16 * b.w + 0.14 * c1.w);
	// каждый сезон снимает свой слой: пятна серее и желтее
	c = mix(c, c * vec3(0.80, 0.80, 0.80), smoothstep(0.50, 0.66, vnoise(p * 1.6 + 19.0) + 0.16 * (c1.w - 0.5)) * 0.8);
	c = mix(c, c * vec3(1.0, 0.90, 0.74), smoothstep(0.35, 0.75, vnoise(q * 2.3 + 3.0)) * 0.75);
	// снизу и в щелях кость не выгорает
	c = mix(c, stain, (1.0 - smoothstep(-0.7, 0.35, n.y + 0.5 * (a.w - 0.5))) * 0.42);
	c = mix(c, stain * 0.55, (1.0 - smoothstep(0.08, 0.86, open)) * 0.94);
	c = mix(c, stain * 0.42, max(split * 0.85, hair));
	c = mix(c, stain * 0.50, pores * 0.8);
	// у песка бурая полоса: досюда её то заносит, то открывает
	float line_ = foot + (a.w - 0.5) * 0.7 + (b.w - 0.5) * 0.20;
	c = mix(c, stain * (0.62 + 0.5 * c1.w), smoothstep(0.75, 0.0, line_) * 0.72);
	c = mix(c, vec3(0.50, 0.43, 0.31) * (0.75 + 0.5 * d.w), smoothstep(0.14, 0.0, foot + (b.w - 0.5) * 0.12) * 0.8);
	// лишайник лепёшками сверху, мох в щелях с теневой стороны
	float up = smoothstep(-0.1, 0.6, m.y);
	float spots = smoothstep(0.62, 0.70, vnoise(p * 5.1 + 13.0) * 0.62 + vnoise(p * 13.0) * 0.38 + 0.08 * (d.w - 0.5) * f2) * up * smoothstep(0.30, 0.55, vnoise(p * 0.7 + 2.0));
	c = mix(c, mix(lichen, vec3(0.50, 0.52, 0.42), step(0.52, vnoise(p * 1.1))) * (0.65 + 0.5 * d.w), spots * 0.62);
	float green = smoothstep(0.55, 0.75, vnoise(p * 3.1 + 40.0) + 0.35 * (1.0 - open) + 0.15 * (c1.w - 0.5)) * smoothstep(0.35, -0.5, dot(n, vec3(0.5, 0.0, 0.85))) * smoothstep(0.9, 0.2, foot);
	c = mix(c, moss * (0.5 + 0.8 * c1.w), green * 0.7);
	float wet = soaked * (0.45 + 0.55 * up);
	c *= mix(1.0, 0.62, wet);
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = mix(0.72 + 0.20 * c1.w, 0.34, wet);
	SPECULAR = 0.35;
	AO = mix(0.12, 1.0, smoothstep(0.05, 0.85, open)) * (1.0 - 0.5 * max(split, pores)) * mix(0.55, 1.0, smoothstep(0.0, 0.35, foot));
	AO_LIGHT_AFFECT = 0.7;
}
