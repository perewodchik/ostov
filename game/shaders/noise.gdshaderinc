// Общий шум: трёхмерный, поэтому развёртка не нужна и швов нет.
float hash13(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float vnoise(vec3 x) {
	vec3 i = floor(x), f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(
		mix(mix(hash13(i), hash13(i + vec3(1, 0, 0)), f.x), mix(hash13(i + vec3(0, 1, 0)), hash13(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash13(i + vec3(0, 0, 1)), hash13(i + vec3(1, 0, 1)), f.x), mix(hash13(i + vec3(0, 1, 1)), hash13(i + vec3(1, 1, 1)), f.x), f.y),
		f.z);
}

float fbm(vec3 p) {
	return vnoise(p) * 0.5 + vnoise(p * 2.03 + 7.1) * 0.27 + vnoise(p * 4.1 + 3.7) * 0.15 + vnoise(p * 8.3 + 1.3) * 0.08;
}

// Мелкое не должно рябить вдали: гасим узор, когда он мельче пикселя.
float fade(vec3 p, float freq) {
	return 1.0 - smoothstep(0.25, 0.9, length(fwidth(p)) * freq);
}

vec3 hash33(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yxz + 33.33);
	return fract((p.xxy + p.yxx) * p.zyx);
}

// Ячейки: x = расстояние до границы, y = случайное число ячейки, z = до центра.
// `away` это направление от границы внутрь: готовый наклон, без лишних замеров.
vec3 cells(vec3 p, float jitter, out vec3 away) {
	vec3 i = floor(p), f = fract(p);
	float a = 9.0, b = 9.0, id = 0.0;
	vec3 ra = vec3(0.0), rb = vec3(0.0);
	for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
		vec3 g = vec3(float(x), float(y), float(z));
		vec3 h = hash33(i + g);
		vec3 r = g + mix(vec3(0.5), h, jitter) - f;
		float d = dot(r, r);
		if (d < a) { b = a; rb = ra; a = d; ra = r; id = h.x + h.y * 0.37; }
		else if (d < b) { b = d; rb = r; }
	}
	a = sqrt(a); b = sqrt(b);
	away = ra / max(a, 1e-3) - rb / max(b, 1e-3);
	return vec3(b - a, fract(id), a);
}

// Шум вместе с наклоном.
vec4 dnoise(vec3 x) {
	vec3 i = floor(x), f = fract(x);
	vec3 u = f * f * (3.0 - 2.0 * f), du = 6.0 * f * (1.0 - f);
	float a = hash13(i), b = hash13(i + vec3(1, 0, 0)), c = hash13(i + vec3(0, 1, 0)), d = hash13(i + vec3(1, 1, 0));
	float e = hash13(i + vec3(0, 0, 1)), g = hash13(i + vec3(1, 0, 1)), h = hash13(i + vec3(0, 1, 1)), k = hash13(i + vec3(1, 1, 1));
	float k0 = a, k1 = b - a, k2 = c - a, k3 = e - a, k4 = a - b - c + d, k5 = a - c - e + h, k6 = a - b - e + g, k7 = -a + b + c - d + e - g - h + k;
	return vec4(du * (vec3(k1, k2, k3) + u.yzx * vec3(k4, k5, k6) + u.zxy * vec3(k6, k4, k5) + k7 * u.yzx * u.zxy),
		k0 + k1 * u.x + k2 * u.y + k3 * u.z + k4 * u.x * u.y + k5 * u.y * u.z + k6 * u.z * u.x + k7 * u.x * u.y * u.z);
}

// Глубина с экрана в точку перед камерой. У запасного рисовальщика (OpenGL) глубина лежит в других пределах.
vec3 seen(vec2 uv, float d, mat4 inv) {
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	vec4 v = inv * vec4(vec3(uv, d) * 2.0 - 1.0, 1.0);
#else
	vec4 v = inv * vec4(uv * 2.0 - 1.0, d, 1.0);
#endif
	return v.xyz / v.w;
}
