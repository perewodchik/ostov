shader_type spatial;
render_mode cull_disabled, shadows_disabled, diffuse_lambert_wrap;
// Листья и пушинки, которых тёплый воздух кружит столбом. Всё движение считается здесь.
uniform float high = 27.0;
uniform float reach = 5.0;
uniform float power = 1.0;
varying vec3 tint;
varying float gone;

void vertex() {
	vec4 s = INSTANCE_CUSTOM;
	float t = fract(s.y + TIME * mix(0.045, 0.080, s.z));
	float a = s.x * TAU + TIME * mix(0.5, 1.1, s.w) + t * 5.0;
	float r = reach * mix(0.15, 0.85, sqrt(s.w)) * (0.55 + 0.45 * t);
	vec3 at = vec3(sin(a) * r, t * high, cos(a) * r) + 0.4 * sin(vec3(TIME * 0.9, TIME * 1.3, TIME * 1.1) + s.xyz * 30.0);
	float roll = TIME * mix(1.5, 4.0, s.x) + s.z * 30.0;
	vec3 u = normalize(vec3(cos(roll), 0.6 * sin(roll * 1.3), sin(roll))), v = normalize(cross(u, vec3(0.3, 1.0, 0.2)));
	bool leaf = s.x < 0.55;
	float size = (leaf ? 0.14 : 0.06) * smoothstep(0.0, 0.04, t) * smoothstep(1.0, 0.85, t) * power;
	// вплотную к камере лист закрыл бы пол-экрана
	size *= smoothstep(3.0, 9.0, distance(INV_VIEW_MATRIX[3].xyz, (MODEL_MATRIX * vec4(at, 1.0)).xyz));
	VERTEX = at + (u * VERTEX.x * (leaf ? 2.4 : 1.0) + v * VERTEX.y) * size;
	NORMAL = normalize(cross(u, v));
	tint = leaf ? mix(vec3(0.22, 0.25, 0.06), vec3(0.34, 0.20, 0.06), s.w) : vec3(0.92, 0.90, 0.82);
	gone = leaf ? 1.0 : 0.0;
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	// листик острый с двух концов, пушинка круглая
	float r = mix(length(q), abs(q.y) + q.x * q.x, gone);
	if (r > 1.0) discard;
	ALBEDO = tint;
	BACKLIGHT = tint * 0.5;
	ROUGHNESS = 0.8;
}
