shader_type spatial;
render_mode cull_disabled;
// Рыба: тёмная спина, серебряный бок, виляет хвостом.
instance uniform float own = 0.5;

void vertex() {
	float back = clamp(0.45 - VERTEX.z, 0.0, 1.0);
	VERTEX.x += sin(TIME * mix(9.0, 13.0, own) + VERTEX.z * 7.0 + own * 40.0) * 0.085 * back * back;
}

void fragment() {
	float up = UV.y;
	vec3 dorsal = mix(vec3(0.05, 0.13, 0.17), vec3(0.20, 0.13, 0.05), own);
	vec3 side = mix(vec3(0.62, 0.68, 0.70), vec3(0.78, 0.52, 0.28), own * own);
	float spot = step(0.72, fract(UV.x * 9.0 + own * 3.0)) * smoothstep(0.45, 0.7, up);
	ALBEDO = mix(mix(vec3(0.80, 0.80, 0.76), side, smoothstep(0.15, 0.45, up)), dorsal, max(smoothstep(0.62, 0.85, up), 0.6 * spot));
	// глаз
	float eye = length(vec2((UV.x - 0.13) * 3.2, UV.y - 0.62));
	ALBEDO = mix(ALBEDO, vec3(0.01), smoothstep(0.10, 0.07, eye));
	METALLIC = 0.45;
	ROUGHNESS = 0.28;
	if (!FRONT_FACING) NORMAL = -NORMAL;
}
