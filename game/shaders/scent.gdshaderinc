// Дорога запаха: от еды (0) к зверю (reach), в метрах. Точки лежат через равные отрезки.
uniform vec4 path[64];
uniform float pitch = 1.0;
uniform float whole = 10.0; // длина дороги
uniform float reach = 10.0; // докуда запах уже дошёл: здесь стоит зверь
uniform float power = 1.0;
uniform vec3 tint : source_color = vec3(1.0, 0.8, 0.6);

vec3 along(float s) {
	float k = clamp(s / pitch, 0.0, 62.999);
	int i = int(k);
	float t = k - float(i);
	vec3 a = path[max(i - 1, 0)].xyz, b = path[i].xyz, c = path[i + 1].xyz, d = path[min(i + 2, 63)].xyz;
	return 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
}

// Качается, как дымок: чем дальше от еды, тем шире и выше.
vec3 sway(float s, float own) {
	float t = TIME;
	float w = smoothstep(0.0, 3.0, s);
	return w * vec3(sin(s * 0.62 - t * 0.55 + own * 6.3) * 0.20 + sin(s * 1.7 - t * 0.9 + own * 11.0) * 0.06,
		0.10 * sin(s * 0.9 - t * 0.7 + own * 9.0) + 0.05 * sin(s * 2.3 - t * 1.1 + own * 4.0),
		sin(s * 0.55 - t * 0.5 + own * 14.0) * 0.20);
}

// Тает у еды и у самой морды.
float ends(float s) {
	return smoothstep(0.2, 1.6, s) * smoothstep(0.0, 1.8, reach - s);
}
