shader_type spatial;
render_mode blend_mix, cull_disabled, shadows_disabled, depth_draw_never, diffuse_lambert_wrap;
#include "noise.gdshaderinc"
// Брызги, которые летят как брошенные: у гейзера высоко и узко, под водопадом низко и широко.
// INSTANCE_CUSTOM: угол, насколько вбок, сдвиг по времени, своё число.
uniform float high = 12.0;
uniform float spread = 1.4; // насколько унесёт вбок, м
uniform vec2 base = vec2(0.15, 0.15); // полуширина места, откуда летят
uniform float size = 0.30;
uniform float power = 1.0;
varying float gone;
varying float seed;

void vertex() {
	vec4 s = INSTANCE_CUSTOM;
	float top = high * mix(0.45, 1.0, s.w);
	float up = sqrt(2.0 * 9.8 * top), whole = 2.0 * up / 9.8;
	float k = fract(s.z + TIME / whole);
	float t = k * whole;
	seed = s.w * 31.0;
	vec3 away = vec3(cos(s.x * TAU), 0.0, sin(s.x * TAU));
	vec3 vel = away * spread * s.y / whole * 1.6;
	vec3 at = MODEL_MATRIX[3].xyz + vec3((fract(s.x * 7.3) * 2.0 - 1.0) * base.x, 0.0, (fract(s.x * 3.1 + s.w) * 2.0 - 1.0) * base.y) + vel * t;
	// сила меняет высоту, а не время полёта: иначе капли скакали бы
	at.y += (up * t - 4.9 * t * t) * power;
	vec3 v = vel + vec3(0.0, (up - 9.8 * t) * power, 0.0);
	vec4 eye = VIEW_MATRIX * vec4(at, 1.0);
	vec2 along = (VIEW_MATRIX * vec4(v, 0.0)).xy;
	float fast = length(along);
	along = fast > 0.1 ? along / fast : vec2(0.0, 1.0);
	float w = size * mix(0.5, 1.5, fract(s.w * 5.7)) * (0.55 + 1.3 * k);
	eye.xy += along * VERTEX.y * w * (1.0 + fast * 0.22) + vec2(along.y, -along.x) * VERTEX.x * w;
	VERTEX = (inverse(VIEW_MATRIX * MODEL_MATRIX) * eye).xyz;
	NORMAL = normalize(inverse(mat3(MODEL_MATRIX)) * vec3(0.0, 1.0, 0.0));
	gone = smoothstep(0.0, 0.03, k) * smoothstep(1.0, 0.75, k) * smoothstep(0.02, 0.12, power);
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float n = vnoise(vec3(q * 3.2 + seed, seed)) * 0.6 + vnoise(vec3(q * 8.0 + seed, seed + 3.0)) * 0.4;
	float a = smoothstep(1.0, 0.2, length(q)) * smoothstep(0.38, 0.62, n);
	ALBEDO = vec3(0.86, 0.90, 0.91);
	ALPHA = a * gone * 0.85;
	ROUGHNESS = 0.5;
	SPECULAR = 0.3;
	BACKLIGHT = vec3(0.35);
}
