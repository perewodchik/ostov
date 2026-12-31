shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, specular_disabled, shadows_disabled;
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
	// первая прядь широкая и бледная, остальные тоньше. Вдали не тоньше пары точек
	float wide = mix(0.13, 0.34, step(own, 0.01)) * (1.0 + 0.35 * sin(far * 0.8 + own * 20.0)) * max(1.0, d / 14.0);
	VERTEX = at + side * (UV.y - 0.5) * 2.0 * wide;
	NORMAL = vec3(0.0, 1.0, 0.0);
	// у самой камеры не лезет в глаза
	thick = smoothstep(0.7, 2.2, d) * mix(1.0, 0.42, step(own, 0.01));
	// вдоль взгляда прядь сложена гармошкой: там она бледнее
	thick *= mix(0.36, 1.0, smoothstep(0.08, 0.45, length(cross(normalize(on), eye / d))));
}

void fragment() {
	float y = UV.y * 2.0 - 1.0;
	float s = far - TIME * 0.55;
	// только крупный узор: мелкий вдоль взгляда сжимается и похож на волосы
	float n = vnoise(vec3(s * 0.55, y * 0.5 + own * 13.0, own * 7.0 + TIME * 0.06)) * 0.62 + vnoise(vec3(s * 1.25, y * 1.1 + own * 5.0, own * 3.0 + TIME * 0.10)) * 0.38;
	float a = exp(-y * y * 3.2) * smoothstep(1.0, 0.75, abs(y)) * smoothstep(0.30, 0.74, n);
	vec3 f = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	a *= smoothstep(0.0, 0.15, VERTEX.z - f.z);
	ALBEDO = tint;
	ALPHA = clamp(a * ends(far) * thick * power * 0.50, 0.0, 1.0);
}

// Солнце пронизывает его насквозь: светлый с любой стороны, а вечером и ночью тускнеет вместе со всем.
void light() {
	DIFFUSE_LIGHT += LIGHT_COLOR * ATTENUATION * 0.19;
}
