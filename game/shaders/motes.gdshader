shader_type spatial;
render_mode blend_add, unshaded, cull_disabled, shadows_disabled, depth_draw_never, fog_disabled;
#include "noise.gdshaderinc"
// Пыльца в воздухе вокруг камеры. Каждая живёт в своей клетке пространства, поэтому облако
// бесконечно, а сама она плывёт по ветру и вспыхивает против солнца.
uniform vec3 sun = vec3(-0.57, 0.55, 0.61);
uniform vec3 box = vec3(15.0, 5.0, 15.0);
uniform float night = 0.0; // ночью вместо пыльцы светлячки
uniform float power = 1.0;
varying float glow;
varying float bug;

void vertex() {
	vec3 seed = MODEL_MATRIX[3].xyz;
	vec3 drift = vec3(TIME * 0.22, sin(TIME * 0.35 + seed.x * 9.0) * 0.35, TIME * 0.13) + 0.22 * sin(vec3(TIME * 0.7, TIME * 0.5, TIME * 0.6) + seed.yzx * 7.0);
	vec3 cam = INV_VIEW_MATRIX[3].xyz;
	vec3 p = seed + drift;
	p = cam + (fract((p - cam) / box + 0.5) - 0.5) * box;
	vec3 v = p - cam;
	float d = length(v);
	float edge = smoothstep(0.5, 0.36, max(abs(v.x) / box.x, abs(v.z) / box.z)) * smoothstep(0.35, 1.1, d);
	float against = pow(max(dot(v / d, normalize(sun)), 0.0), 3.0);
	float size = mix(0.0040, 0.012, fract(seed.x * 3.7 + seed.z)) * (1.0 + 0.10 * d);
	glow = edge * (0.16 + 1.7 * against) * (0.55 + 0.45 * sin(TIME * 2.0 + seed.z * 20.0));
	bug = night;
	if (night > 0.0) {
		// светлячков мало, они ниже и мигают каждый по-своему
		float own = fract(seed.x * 5.3 + seed.y * 2.9);
		float blink = pow(max(sin(TIME * mix(0.7, 1.5, own) + own * 40.0), 0.0), 3.0);
		glow = mix(glow, edge * step(own, 0.16) * blink * 2.6, night);
		size = mix(size, 0.017, night);
	}
	glow *= power;
	vec4 at = VIEW_MATRIX * vec4(p, 1.0);
	at.xy += VERTEX.xy * 2.0 * size;
	POSITION = PROJECTION_MATRIX * at;
}

void fragment() {
	float r = length(UV * 2.0 - 1.0);
	ALBEDO = mix(vec3(1.0, 0.86, 0.55), vec3(0.62, 1.0, 0.22), bug) * (smoothstep(1.0, 0.0, r) + 1.5 * smoothstep(0.35, 0.0, r)) * glow;
}
