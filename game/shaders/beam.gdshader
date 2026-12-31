shader_type spatial;
render_mode unshaded, blend_add, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled;
// Луч солнца сквозь полог: полотно вдоль луча, повёрнутое к камере. Середина ярче, внизу тает.
uniform vec3 sun = vec3(0.0, 1.0, 0.0);
uniform vec3 tint : source_color = vec3(1.0, 0.9, 0.7);
uniform float power = 0.0;
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
varying float seed;
varying vec3 at;

void vertex() {
	vec3 root = MODEL_MATRIX[3].xyz;
	seed = INSTANCE_CUSTOM.x;
	float wide = INSTANCE_CUSTOM.y, high = INSTANCE_CUSTOM.z;
	vec3 eye = CAMERA_POSITION_WORLD;
	vec3 side = normalize(cross(sun, eye - root));
	at = root + sun * (UV.y * high) + side * (UV.x - 0.5) * wide * mix(1.25, 0.8, UV.y);
	POSITION = PROJECTION_MATRIX * VIEW_MATRIX * vec4(at, 1.0);
	VERTEX = (inverse(MODEL_MATRIX) * vec4(at, 1.0)).xyz;
}

void fragment() {
	float x = abs(UV.x - 0.5) * 2.0;
	// внутри луча свет идёт прядями и медленно плывёт вместе с листвой
	float strand = 0.65 + 0.35 * sin(UV.x * 17.0 + seed * 40.0 + 0.4 * sin(TIME * 0.35 + seed * 9.0)) * sin(UV.x * 7.0 + seed * 13.0);
	float k = pow(max(1.0 - x, 0.0), 1.6) * strand * smoothstep(0.0, 0.18, UV.y) * smoothstep(1.0, 0.55, UV.y);
	k *= 0.72 + 0.28 * sin(TIME * 0.5 + seed * 30.0);
	vec4 v = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth, SCREEN_UV).r, 1.0);
	k *= smoothstep(0.0, 1.2, VERTEX.z - v.z / v.w) * smoothstep(0.8, 3.5, -VERTEX.z) * smoothstep(75.0, 45.0, -VERTEX.z);
	ALBEDO = tint * k * power;
}
