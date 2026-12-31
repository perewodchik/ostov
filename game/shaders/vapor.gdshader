shader_type spatial;
render_mode blend_mix, cull_disabled, shadows_disabled, depth_draw_never, diffuse_lambert_wrap, specular_disabled;
#include "noise.gdshaderinc"
// Пар над горячей водой и водяная пыль под водопадом. Каждый клуб рождается внизу, растёт, поднимается и тает.
// INSTANCE_CUSTOM: где в круге родился (угол и доля радиуса), сдвиг по времени, своё число.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform float round = 2.0; // на какой площади
uniform float high = 8.0; // докуда поднимается
uniform float life = 7.0;
uniform vec2 size = vec2(1.0, 4.0); // в начале и в конце
uniform vec3 wind = vec3(1.2, 0.0, 0.5); // куда снесло к концу
uniform vec3 tint : source_color = vec3(0.90, 0.93, 0.95);
uniform float much = 0.35;
uniform float power = 1.0;
varying float age;
varying float seed;
varying float close;

void vertex() {
	vec4 s = INSTANCE_CUSTOM;
	age = fract(s.z + TIME / life * mix(0.85, 1.15, s.w));
	seed = s.w * 17.0 + floor(s.z + TIME / life * mix(0.85, 1.15, s.w)) * 3.1;
	float r = round * sqrt(s.y);
	vec3 at = MODEL_MATRIX[3].xyz + vec3(cos(s.x * TAU) * r, 0.0, sin(s.x * TAU) * r) * mix(1.0, 0.55, age * step(6.0, high));
	at += vec3(0.0, high * (1.0 - pow(1.0 - age, 1.6)), 0.0) + wind * age * age;
	at.xz += 0.5 * size.x * sin(vec2(TIME * 0.4, TIME * 0.33) + seed) * age;
	float k = mix(size.x, size.y, sqrt(age)) * mix(0.75, 1.25, s.w);
	float turn = seed * 2.0 + TIME * 0.05 * (s.w - 0.5);
	vec2 v = vec2(VERTEX.x * cos(turn) - VERTEX.y * sin(turn), VERTEX.x * sin(turn) + VERTEX.y * cos(turn)) * k;
	vec4 eye = VIEW_MATRIX * vec4(at, 1.0);
	close = smoothstep(1.0, 4.0, -eye.z);
	eye.xy += v;
	VERTEX = (inverse(VIEW_MATRIX * MODEL_MATRIX) * eye).xyz;
	NORMAL = normalize(inverse(mat3(MODEL_MATRIX)) * vec3(0.0, 1.0, 0.0));
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float n = fbm(vec3(q * 1.35 + seed, seed * 0.7 + age * 1.8));
	float a = smoothstep(1.0, 0.1, length(q)) * smoothstep(0.30, 0.72, n);
	vec3 f = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	a *= smoothstep(0.0, 1.2, VERTEX.z - f.z);
	ALBEDO = tint;
	ALPHA = a * much * power * smoothstep(0.0, 0.12, age) * smoothstep(1.0, 0.35, age) * close;
	BACKLIGHT = vec3(0.35);
}
