shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, diffuse_lambert_wrap, specular_disabled, shadows_disabled;
#include "noise.gdshaderinc"
#include "scent.gdshaderinc"
// Запах: рваные прозрачные пряди, которые ветер тянет низко над землёй от еды к зверю.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
varying float far;
varying float own;
varying float thick;

void vertex() {
	own = UV2.x;
	far = UV.x * whole;
	thick = 1.0;
	vec3 at = along(far) + sway(far, own);
	vec3 on = along(far + 0.25) + sway(far + 0.25, own) - at;
	vec3 eye = INV_VIEW_MATRIX[3].xyz - at;
	float d = length(eye);
	vec3 side = normalize(cross(normalize(on), eye / d));
	// вдали прядь не тоньше пары точек
	float wide = (0.10 + 0.05 * sin(far * 0.8 + own * 20.0)) * max(1.0, d / 14.0);
	VERTEX = at + side * (UV.y - 0.5) * 2.0 * wide;
	NORMAL = vec3(0.0, 1.0, 0.0);
	// у самой камеры не лезет в глаза
	thick = smoothstep(0.7, 2.2, d);
}

void fragment() {
	float y = UV.y * 2.0 - 1.0;
	float s = far - TIME * 0.55;
	float n = fbm(vec3(s * 0.75, y * 0.7 + own * 13.0, own * 7.0 + TIME * 0.05));
	float line = fbm(vec3(s * 0.5 + 9.0, y * 2.6 + own * 5.0, own * 3.0));
	float a = smoothstep(1.0, 0.1, abs(y)) * smoothstep(0.36, 0.66, n) * (0.45 + 0.9 * smoothstep(0.35, 0.65, line));
	vec3 f = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	a *= smoothstep(0.0, 0.15, VERTEX.z - f.z);
	ALBEDO = tint;
	EMISSION = tint * 0.10;
	ALPHA = clamp(a * ends(far) * thick * power * 0.62, 0.0, 1.0);
}
