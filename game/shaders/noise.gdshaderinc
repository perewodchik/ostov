// Общий шум: трёхмерный, поэтому развёртка не нужна и швов нет.
// 1 на полном качестве: мелочи, которые заметны только вблизи. Ставит Shore.grade.
global uniform float rich;
// Дождь: насколько льёт и насколько всё вокруг успело намокнуть. Ставит Weather.
global uniform float rain;
global uniform float soaked;
global uniform vec3 dapple; // свет, который играет на дне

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
// `to` ведёт к середине ячейки: по ней целая чешуйка берёт один цвет.
vec3 plates(vec3 p, float jitter, out vec3 away, out vec3 to) {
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
	to = ra;
	return vec3(b - a, fract(id), a);
}

vec3 cells(vec3 p, float jitter, out vec3 away) {
	vec3 to;
	return plates(p, jitter, away, to);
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

// То же на плоскости. Земле и воде хватает его, а стоит он вдвое дешевле, ячейки втрое.
float hash12(vec2 p) {
	vec3 q = fract(p.xyx * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

vec2 hash22(vec2 p) {
	vec3 q = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
	q += dot(q, q.yzx + 33.33);
	return fract((q.xx + q.yz) * q.zy);
}

// xy наклон, z высота
vec3 flat_noise(vec2 x) {
	vec2 i = floor(x), f = fract(x);
	vec2 u = f * f * (3.0 - 2.0 * f), du = 6.0 * f * (1.0 - f);
	float a = hash12(i), b = hash12(i + vec2(1, 0)), c = hash12(i + vec2(0, 1)), d = hash12(i + vec2(1, 1));
	float k = a - b - c + d;
	return vec3(du * (vec2(b - a, c - a) + k * u.yx), a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y);
}

float flat_fbm(vec2 p) {
	return flat_noise(p).z * 0.5 + flat_noise(p * 2.03 + 7.1).z * 0.27 + flat_noise(p * 4.1 + 3.7).z * 0.15 + flat_noise(p * 8.3 + 1.3).z * 0.08;
}

// Ячейки на плоскости. `t` двигает их середины по кругу: так живут блики и пена.
vec3 flat_cells(vec2 p, float jitter, float t, out vec2 away, out vec2 to) {
	vec2 i = floor(p), f = fract(p);
	float a = 9.0, b = 9.0, id = 0.0;
	vec2 ra = vec2(0.0), rb = vec2(0.0);
	for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) {
		vec2 g = vec2(float(x), float(y));
		vec2 h = hash22(i + g);
		vec2 at = t == 0.0 ? h : 0.5 + 0.5 * sin(t + TAU * h);
		vec2 r = g + mix(vec2(0.5), at, jitter) - f;
		float d = dot(r, r);
		if (d < a) { b = a; rb = ra; a = d; ra = r; id = h.x + h.y * 0.37; }
		else if (d < b) { b = d; rb = r; }
	}
	a = sqrt(a); b = sqrt(b);
	away = ra / max(a, 1e-3) - rb / max(b, 1e-3);
	to = ra;
	return vec3(b - a, fract(id), a);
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

// Круги от капель: в каждой клетке время от времени падает одна. xy: наклон, z: гребешок.
vec3 drops(vec2 p, float t) {
	vec3 o = vec3(0.0);
	for (int k = 0; k < 3; k++) {
		vec2 q = p * (2.3 + float(k) * 1.4) + float(k) * 17.3, i = floor(q);
		vec2 h = hash22(i + floor(t * 1.3 + hash22(i + 5.0).x) * 3.7);
		float age = fract(t * 1.3 + hash22(i + 5.0).x);
		vec2 d = fract(q) - 0.5 - (h - 0.5) * 0.45;
		float r = length(d), front = age * 0.30;
		float ring = exp(-pow((r - front) * 34.0, 2.0)) * (1.0 - age) * step(h.y, 0.75);
		o.xy += d / max(r, 0.01) * ring;
		o.z += ring;
	}
	return o;
}
