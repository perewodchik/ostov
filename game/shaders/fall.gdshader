shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, shadows_disabled, diffuse_lambert_wrap, specular_schlick_ggx;
#include "noise.gdshaderinc"
// Падающая вода. UV.y это секунды от края: узор привязан к ним и потому сам ускоряется и вытягивается, как настоящая струя.
// COLOR.b: доля пути.
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform float seed = 0.0;
uniform float thick = 1.0;
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// полотно дышит: чем дальше упало, тем сильнее
	float t = UV.y - TIME;
	VERTEX += vec3(-0.10, 0.0, 0.12) * (vnoise(vec3(UV.x * 5.0 + seed, t * 3.0, seed)) - 0.5) * smoothstep(0.1, 1.2, UV.y) * 2.0;
}

void fragment() {
	float t = UV.y, u = UV.x + 0.03 * (vnoise(vec3(UV.x * 6.0, (UV.y - TIME) * 2.0, seed)) - 0.5);
	float px = fwidth(UV.x), py = fwidth(UV.y);
	float run = t - TIME * 0.92;
	float f1 = 1.0 - smoothstep(0.2, 0.7, max(px * 34.0, py * 7.0)), f2 = 1.0 - smoothstep(0.2, 0.7, max(px * 95.0, py * 17.0));
	// пряди: крупные живут долго, мелкие рвутся на капли
	float big = vnoise(vec3(u * 8.0 + seed * 3.0, run * 1.7, seed));
	float mid = mix(0.5, vnoise(vec3(u * 34.0, run * 6.0, seed + 4.0)), f1);
	float tiny = mix(0.5, vnoise(vec3(u * 95.0, run * 15.0, seed + 9.0)), f2);
	float body = big * 0.50 + mid * 0.33 + tiny * 0.17;
	float torn = mix(0.18, 0.47, smoothstep(0.15, 1.7, t));
	float side = min(u, 1.0 - u) + 0.22 * (big - 0.5) + 0.10 * (mid - 0.5);
	float a = smoothstep(torn - 0.10, torn + 0.24, body) * smoothstep(0.02, 0.16 + 0.24 * COLOR.b, side);
	// у самого края вода ещё гладкая и тёмная, белеет, пока падает
	float white = smoothstep(0.05, 0.55, t + 0.35 * (mid - 0.5));
	vec3 clear = vec3(0.16, 0.25, 0.25);
	ALBEDO = mix(clear, mix(vec3(0.60, 0.68, 0.71), vec3(0.90, 0.92, 0.92), smoothstep(0.35, 0.70, body)), white);
	vec3 seen_ = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	a *= smoothstep(0.0, 0.10, VERTEX.z - seen_.z);
	a *= smoothstep(0.0, 0.05, t + 0.03);
	// в самом низу полотно тает в пене
	a *= smoothstep(1.0, 0.93, COLOR.b);
	ALPHA = a * thick * mix(0.88, 0.80, white);
	vec3 n = NORMAL;
	n += (VIEW_MATRIX * vec4((mid - 0.5) * 0.4, 0.25, (big - 0.5) * 1.6 + (mid - 0.5) * 1.4, 0.0)).xyz;
	NORMAL = normalize(n);
	ROUGHNESS = mix(0.10, 0.62, white);
	SPECULAR = 0.40;
	BACKLIGHT = vec3(0.30, 0.34, 0.35) * white;
}
