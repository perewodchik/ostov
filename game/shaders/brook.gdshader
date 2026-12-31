shader_type spatial;
render_mode blend_mix, depth_draw_never, shadows_disabled, specular_schlick_ggx;
#include "noise.gdshaderinc"
// Ручей: мелкая прозрачная вода, рябь бежит вниз. COLOR.rg: куда течёт, b: насколько быстро, a: глубина. UV.y: метры пути.
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 dir = normalize(COLOR.rg * 2.0 - 1.0 + 0.001);
	vec2 p = world.xz;
	float deep = COLOR.a, fast = COLOR.b;
	float far = smoothstep(50.0, 12.0, length(VERTEX));
	// вдоль течения рябь вытянута
	vec2 q = vec2(dot(p, dir), dot(p, vec2(-dir.y, dir.x)));
	float t = TIME * mix(0.7, 2.2, fast);
	vec3 a = flat_noise(vec2(q.x * 1.6 - t * 1.4, q.y * 3.6)), b = flat_noise(vec2(q.x * 5.0 - t * 5.0, q.y * 9.0) + a.xy * 0.4);
	vec2 s = (a.xy * vec2(1.6, 3.6) * 0.045 + b.xy * vec2(5.0, 9.0) * 0.011) * far * mix(0.7, 1.6, fast);
	vec2 tilt = dir * s.x + vec2(-dir.y, dir.x) * s.y;
	vec2 aw, to;
	float web = flat_cells(vec2(q.x * 1.6 - t * 1.6, q.y * 3.0) + a.xy * 0.2, 1.0, TIME + 1.0, aw, to).x;
	float edge = smoothstep(0.10, 0.02, deep);
	float foam = (1.0 - smoothstep(0.0, 0.10 + 0.25 * fast, web)) * clamp(edge * 0.5 + fast * 0.9 - 0.15, 0.0, 1.0) * smoothstep(0.35, 0.65, a.z + 0.25 * fast);
	ALBEDO = mix(mix(vec3(0.10, 0.12, 0.08), vec3(0.020, 0.050, 0.048), smoothstep(0.05, 0.5, deep)), vec3(0.78, 0.82, 0.82), foam);
	ALPHA = smoothstep(0.0, 0.04, deep) * smoothstep(0.0, 1.6, UV.y) * max(mix(0.42, 0.86, smoothstep(0.0, 0.45, deep)), foam);
	NORMAL = normalize((VIEW_MATRIX * vec4(-tilt.x, 1.0, -tilt.y, 0.0)).xyz);
	ROUGHNESS = mix(0.06, 0.7, foam);
	SPECULAR = 0.55;
}
