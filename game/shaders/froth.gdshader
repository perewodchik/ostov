shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, shadows_disabled, specular_schlick_ggx;
#include "noise.gdshaderinc"
// Пена там, куда падает вода: у подошвы кипит, дальше расходится кругами и рвётся в кружево.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec2 foot;
uniform float wide = 2.6; // полширины полотна
uniform float reach = 9.0;
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 p = world.xz;
	// до линии, вдоль которой падает полотно
	vec2 o = vec2(p.x - foot.x, p.y - foot.y - clamp(p.y - foot.y, -wide, wide));
	float r = length(o);
	vec2 out_ = o / max(r, 0.01);
	float wob = flat_noise(p * 0.7 + TIME * 0.15).z - 0.5;
	float much = exp(-max(r + wob * 1.6 - 0.8, 0.0) / (reach * 0.26));
	// пена уезжает от подошвы, поэтому узор меряем вдоль этого пути
	vec2 q = p - out_ * TIME * 0.9 * 0.35;
	vec2 a, b, to;
	float big = flat_cells(q * 1.5 + wob, 1.0, TIME * 0.7 + 1.0, a, to).x;
	float tiny = flat_cells(p * 5.0 - out_ * TIME * 0.8 + a * 0.25, 1.0, TIME * 1.3 + 1.0, b, to).x;
	float ring = pow(sin(r * 3.4 - TIME * 4.2 + wob * 3.0) * 0.5 + 0.5, 3.0) * exp(-r * 0.28);
	float web = (1.0 - smoothstep(0.0, 0.05 + 0.75 * much, big)) * 0.75 + (1.0 - smoothstep(0.0, 0.05 + 0.85 * much, tiny)) * 0.6;
	float boil = smoothstep(1.9, 0.3, r + 1.3 * wob) * (0.65 + 0.35 * flat_noise(p * 6.0 + TIME * 3.0).z);
	float foam = clamp(max(web * smoothstep(0.02, 0.6, much + 0.22 * ring), boil), 0.0, 1.0);
	vec3 bed = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	ALBEDO = vec3(0.80, 0.84, 0.84) * (0.86 + 0.14 * tiny);
	ALPHA = foam * 0.88 * smoothstep(reach, reach * 0.5, r) * smoothstep(0.0, 0.05, VERTEX.z - bed.z);
	NORMAL = normalize((VIEW_MATRIX * vec4(b.x * 0.3 + out_.x * ring, 1.0, b.y * 0.3 + out_.y * ring, 0.0)).xyz);
	ROUGHNESS = 0.7;
	SPECULAR = 0.3;
}
