shader_type spatial;
render_mode blend_mix, cull_disabled, shadows_disabled, depth_draw_never, diffuse_lambert_wrap, specular_disabled;
#include "noise.gdshaderinc"
// Клуб пыли: растёт, тает и мягко входит в землю.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform float now = 0.0;
uniform float life = 1.6;
varying float age;
varying float seed;

void vertex() {
	float t = now - INSTANCE_CUSTOM.w;
	age = clamp(t / life, 0.0, 1.0);
	seed = fract(INSTANCE_CUSTOM.w * 7.31 + INSTANCE_CUSTOM.x * 3.7);
	float s = length(MODEL_MATRIX[0].xyz) * (0.7 + 3.0 * sqrt(age)) * step(t, life) * step(0.0, t);
	// о воздух пыль тормозит сразу и дальше просто висит
	vec3 at = MODEL_MATRIX[3].xyz + INSTANCE_CUSTOM.xyz * (1.0 - exp(-3.2 * t)) / 3.2;
	MODELVIEW_MATRIX = VIEW_MATRIX * mat4(INV_VIEW_MATRIX[0], INV_VIEW_MATRIX[1], INV_VIEW_MATRIX[2], vec4(at, 1.0));
	VERTEX *= s;
	NORMAL = normalize((inverse(mat3(INV_VIEW_MATRIX))) * vec3(0.0, 1.0, 0.0));
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	// рваное облачко, а не ватный шарик: край съеден шумом, середина почти прозрачна
	float n = fbm(vec3(q * 1.9 + seed * 17.0, seed * 9.0 + age * 1.4));
	float a = smoothstep(0.95, 0.0, length(q * vec2(0.85, 1.15))) * smoothstep(0.30, 0.68, n + 0.12 * (1.0 - age));
	vec4 f = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth, SCREEN_UV).r, 1.0);
	a *= smoothstep(0.0, 0.18, VERTEX.z - f.z / f.w);
	ALBEDO = COLOR.rgb;
	ALPHA = a * COLOR.a * smoothstep(0.0, 0.12, age) * (1.0 - age) * (1.0 - age) * 0.75;
}
