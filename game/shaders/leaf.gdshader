shader_type spatial;
render_mode blend_mix, cull_disabled, shadows_disabled, diffuse_lambert_wrap, specular_schlick_ggx;
// Обрывок листа: вылетает, тормозит о воздух и падает, кувыркаясь.
uniform float now = 0.0;
uniform float life = 1.8;
varying float age;

mat3 spin(vec3 a, float t) {
	float c = cos(t), s = sin(t);
	vec3 k = a * (1.0 - c);
	return mat3(k.x * a + vec3(c, a.z * s, -a.y * s), k.y * a + vec3(-a.z * s, c, a.x * s), k.z * a + vec3(a.y * s, -a.x * s, c));
}

void vertex() {
	float t = now - INSTANCE_CUSTOM.w;
	age = clamp(t / life, 0.0, 1.0);
	float seed = fract(INSTANCE_CUSTOM.w * 7.31 + INSTANCE_CUSTOM.x * 3.7);
	float s = length(MODEL_MATRIX[0].xyz) * step(t, life) * step(0.0, t);
	vec3 at = MODEL_MATRIX[3].xyz + INSTANCE_CUSTOM.xyz * (1.0 - exp(-4.0 * t)) / 4.0;
	// падает не камнем: качается из стороны в сторону
	at.y -= 0.75 * max(t - 0.15, 0.0) * smoothstep(0.1, 0.7, t);
	at.xz += 0.06 * vec2(sin(t * 6.0 + seed * 20.0), cos(t * 5.0 + seed * 9.0)) * smoothstep(0.2, 0.8, t);
	mat3 r = spin(normalize(vec3(seed - 0.5, 0.6, fract(seed * 5.0) - 0.5)), t * mix(4.0, 11.0, seed) + seed * 6.28);
	VERTEX = r * vec3(VERTEX.x * 0.42, 0.10 * VERTEX.y * VERTEX.y, VERTEX.y) * 2.0 * s + at;
	NORMAL = r * vec3(0.0, 1.0, 0.0);
	MODELVIEW_MATRIX = VIEW_MATRIX;
	MODELVIEW_NORMAL_MATRIX = mat3(VIEW_MATRIX);
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	// лист: заострён с обоих концов
	if (abs(q.x) > (1.0 - q.y * q.y) * (0.85 - 0.25 * q.y)) { discard; }
	NORMAL = FRONT_FACING ? NORMAL : -NORMAL;
	ALBEDO = COLOR.rgb * (0.8 + 0.35 * smoothstep(0.0, 0.12, abs(q.x)));
	ROUGHNESS = 0.6;
	BACKLIGHT = COLOR.rgb * vec3(0.8, 0.9, 0.4);
	ALPHA = 1.0 - smoothstep(0.75, 1.0, age);
}
