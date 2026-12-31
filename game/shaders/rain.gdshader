shader_type spatial;
render_mode blend_mix, unshaded, cull_disabled, shadows_disabled, depth_draw_never;
#include "noise.gdshaderinc"
// Дождь вокруг камеры: каждая капля это тонкая полоска вдоль своего пути. Частота по силе дождя.
uniform vec3 tint : source_color = vec3(0.7, 0.75, 0.8);
uniform vec3 box = vec3(16.0, 10.0, 16.0);
varying float seen_;

void vertex() {
	vec3 seed = MODEL_MATRIX[3].xyz;
	float own = fract(seed.x * 7.31 + seed.z * 3.17);
	vec3 fall = vec3(1.1, -9.5 - 2.5 * own, 0.6);
	vec3 cam = INV_VIEW_MATRIX[3].xyz;
	vec3 p = seed + fall * TIME;
	p = cam + (fract((p - cam) / box + 0.5) - 0.5) * box;
	vec3 v = p - cam;
	float d = length(v);
	vec3 along = normalize(fall), side = normalize(cross(along, v));
	float long_ = mix(0.16, 0.34, own);
	// вдали полоска тоньше пикселя, поэтому там она шире и прозрачнее
	float wide = max(0.0021, d * 0.00075);
	p += along * VERTEX.y * long_ + side * VERTEX.x * 2.0 * wide;
	seen_ = step(own, rain) * sqrt(0.0021 / wide) * smoothstep(0.5, 0.36, max(abs(v.x) / box.x, abs(v.z) / box.z)) * smoothstep(0.4, 1.2, d);
	POSITION = PROJECTION_MATRIX * VIEW_MATRIX * vec4(p, 1.0);
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	ALBEDO = tint;
	ALPHA = clamp((1.0 - q.x * q.x) * (1.0 - q.y * q.y) * seen_ * 0.62, 0.0, 1.0);
}
