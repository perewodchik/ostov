shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, specular_disabled, shadows_disabled;
#include "scent.gdshaderinc"
// Пушинки, которые несёт запах: плывут вдоль той же дороги, каждая со своей скоростью.
varying float glow;

void vertex() {
	vec4 own = INSTANCE_CUSTOM;
	float s = mod(own.x * whole + TIME * mix(0.45, 0.85, own.y), whole);
	float round_ = own.z * 6.283 + TIME * 0.5 * (own.w - 0.5);
	vec3 at = along(s) + sway(s, floor(own.w * 3.0) / 3.0) + vec3(cos(round_), 0.55 * sin(round_ * 1.3), sin(round_)) * mix(0.04, 0.26, own.w);
	vec4 mid = VIEW_MATRIX * vec4(at, 1.0);
	float d = -mid.z;
	float size = mix(0.013, 0.040, own.y * own.y) * max(1.0, d / 7.0);
	glow = ends(s) * power * (0.65 + 0.35 * sin(TIME * mix(0.8, 1.9, own.z) + own.x * 50.0)) * smoothstep(0.7, 2.0, d);
	POSITION = PROJECTION_MATRIX * (mid + vec4(VERTEX.xy * 2.0 * size, 0.0, 0.0));
	NORMAL = normalize((VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
}

void fragment() {
	float r = length(UV * 2.0 - 1.0);
	ALBEDO = mix(tint, vec3(1.0, 0.97, 0.90), 0.55);
	EMISSION = ALBEDO * 0.04;
	ALPHA = clamp((smoothstep(1.0, 0.0, r) * 0.6 + smoothstep(0.5, 0.1, r)) * glow, 0.0, 1.0);
}

// Солнце пронизывает его насквозь: светлый с любой стороны, а вечером и ночью тускнеет вместе со всем.
void light() {
	DIFFUSE_LIGHT += LIGHT_COLOR * ATTENUATION * 0.26;
}
