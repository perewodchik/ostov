shader_type spatial;
render_mode blend_add, unshaded, cull_disabled, shadows_disabled, depth_draw_never, depth_test_disabled, fog_disabled;
// Лучи солнца: от светила по экрану расходятся полосы там, где путь к нему ничем не закрыт.
#include "noise.gdshaderinc"
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec3 sun = vec3(-0.57, 0.55, 0.61);
uniform vec3 tint : source_color = vec3(1.0, 0.84, 0.58);
uniform float power = 0.23;
varying flat vec3 at;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
	vec3 v = (VIEW_MATRIX * vec4(normalize(sun), 0.0)).xyz;
	vec4 c = PROJECTION_MATRIX * vec4(v, 0.0);
	// за спиной лучей не видно
	at = vec3(c.xy / max(c.w, 1e-4) * 0.5 + 0.5, smoothstep(0.15, 0.75, -v.z));
}

void fragment() {
	if (at.z <= 0.001) discard;
	vec2 to = at.xy - SCREEN_UV;
	float wide = VIEWPORT_SIZE.x / VIEWPORT_SIZE.y;
	float far = length(to * vec2(wide, 1.0));
	vec2 step_ = to / max(length(to), 1e-4) * min(length(to), 0.9) / 28.0;
	vec2 p = SCREEN_UV + step_ * hash13(vec3(FRAGCOORD.xy, fract(TIME)));
	float open = 0.0, all = 0.0, w = 1.0;
	for (int i = 0; i < 28; i++) {
		vec2 q = clamp(p, vec2(0.002), vec2(0.998));
		float sky = step(texture(depth, q).r, 0.0000005);
		// облака тоже рвут свет на полосы
		open += sky * w;
		all += w;
		w *= 0.965;
		p += step_;
	}
	open /= all;
	float a = atan(to.y, to.x * wide);
	float comb = 0.72 + 0.56 * vnoise(vec3(a * 11.0, TIME * 0.05, 2.0)) * vnoise(vec3(a * 31.0, 5.0, TIME * 0.07)) * 2.0;
	float near = exp(-far * 1.7);
	ALBEDO = tint * open * open * near * comb * at.z * power;
}
