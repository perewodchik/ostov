shader_type spatial;
render_mode cull_disabled, diffuse_lambert_wrap, specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform vec3 dark : source_color = vec3(0.030, 0.075, 0.022);
uniform vec3 light : source_color = vec3(0.29, 0.39, 0.115);
uniform vec3 dry : source_color = vec3(0.66, 0.55, 0.30);
uniform vec3 bloom : source_color = vec3(0.86, 0.34, 0.52);
uniform vec3 bark : source_color = vec3(0.20, 0.15, 0.12);
uniform float sway = 0.06;
uniform float stiff = 0.0;
varying vec3 tint;
varying float leaf;

void vertex() {
	vec3 root = MODEL_MATRIX[3].xyz;
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float t = UV.x, seed = INSTANCE_CUSTOM.x;
	float gust = vnoise(vec3(root.xz * 0.35 - vec2(TIME * 0.9, TIME * 0.4), 0.0)) + 0.35 * sin(TIME * 2.6 + seed * 20.0 + w.x * 2.0);
	float h = VERTEX.y;
	VERTEX.xz += (inverse(mat3(MODEL_MATRIX)) * vec3(0.8, 0.0, 0.5)).xz * gust * sway * h * mix(1.0, 0.25, stiff);
	float patch_ = fbm(vec3(root.xz * 0.45, 3.0));
	vec3 g = mix(dark, light, clamp(t * 0.85 + 0.12 + (patch_ - 0.5) * 0.5, 0.0, 1.0));
	g = mix(g, dry * (0.6 + 0.5 * t), smoothstep(0.50, 0.75, patch_ * 0.7 + seed * 0.4) * 0.45 * t);
	leaf = 1.0;
	if (UV.y > 0.75) { g = mix(bloom, bloom * vec3(1.1, 1.5, 1.3), fract(seed * 5.0)) * (0.7 + 0.5 * t); }
	else if (UV.y > 0.25) { g = bark * (0.6 + 0.9 * vnoise(vec3(VERTEX.xz * 14.0, VERTEX.y * 26.0))); leaf = 0.0; }
	tint = g * (0.82 + 0.36 * fract(seed * 11.0));
}

void fragment() {
	ALBEDO = tint;
	vec3 n = FRONT_FACING ? NORMAL : -NORMAL;
	// трава освещается как поляна, а не как россыпь ножей
	NORMAL = normalize(mix(n, (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz, 0.45 * leaf));
	ROUGHNESS = mix(0.9, 0.52, leaf);
	SPECULAR = 0.30;
	BACKLIGHT = tint * vec3(0.75, 0.80, 0.45) * leaf;
}
