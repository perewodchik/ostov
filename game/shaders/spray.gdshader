shader_type spatial;
render_mode blend_mix, cull_disabled, shadows_disabled, depth_draw_never, diffuse_lambert_wrap, specular_disabled;
#include "noise.gdshaderinc"
// Водяная пыль и рваные языки воды: тело всплеска, вокруг которого летят капли.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform float now = 0.0;
uniform float life = 0.75;
varying float age;
varying float seed;

void vertex() {
	float t = now - INSTANCE_CUSTOM.w;
	age = clamp(t / life, 0.0, 1.0);
	seed = fract(INSTANCE_CUSTOM.w * 7.31 + INSTANCE_CUSTOM.x * 3.7);
	float s = length(MODEL_MATRIX[0].xyz) * (0.45 + 1.5 * sqrt(age)) * step(t, life) * step(0.0, t);
	vec3 v = INSTANCE_CUSTOM.xyz;
	vec3 at = MODEL_MATRIX[3].xyz + v * (1.0 - exp(-1.1 * t)) / 1.1 - vec3(0.0, 2.9 * t * t, 0.0);
	// язык тянется туда, куда летит
	vec3 e = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	vec2 go = (VIEW_MATRIX * vec4(v - vec3(0.0, 5.8 * t, 0.0), 0.0)).xy;
	float fast = length(go);
	go = fast > 0.05 ? go / fast : vec2(0.0, 1.0);
	e.xy += (go * VERTEX.y * (1.0 + 0.35 * min(fast, 3.0)) + vec2(-go.y, go.x) * VERTEX.x) * 2.0 * s;
	VERTEX = e;
	MODELVIEW_MATRIX = mat4(1.0);
	NORMAL = normalize((VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz + vec3(0.0, 0.0, 0.4));
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float n = fbm(vec3(q * vec2(7.0, 3.2) + seed * 19.0, seed * 7.0 + age * 1.1));
	// к концу жизни вода рвётся в клочья: порог растёт
	float a = smoothstep(1.0, 0.35, length(q)) * smoothstep(0.36 + 0.28 * age, 0.70 + 0.22 * age, n);
	vec4 f = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth, SCREEN_UV).r, 1.0);
	a *= smoothstep(0.0, 0.08, VERTEX.z - f.z / f.w);
	ALBEDO = vec3(0.70, 0.78, 0.82);
	BACKLIGHT = vec3(0.30, 0.36, 0.38);
	ALPHA = a * COLOR.a * smoothstep(0.0, 0.08, age) * (1.0 - age);
}
