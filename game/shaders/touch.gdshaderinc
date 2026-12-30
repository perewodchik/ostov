// Отклик на руку: часть под мышью светится по краю, от места, где прилепили, бежит волна.
uniform float hot = -1.0;
uniform float hot_much = 0.0;
uniform vec3 pop_at = vec3(0.0);
uniform float pop_age = 9.0;
// Для картинок лотка: показать только эту часть и кусочек кожи вокруг.
uniform float only = -1.0;
uniform vec4 crop = vec4(0.0, 0.0, 0.0, 9.0);
uniform vec4 trim = vec4(0.0, 0.0, 0.0, -1.0); // ровный обрез у корня
uniform bool whole = false; // обрезать кругом и саму часть

float bell(float x) { return exp(-x * x); }

vec3 plop(vec3 v, vec3 n) {
	float d = distance(v, pop_at);
	float ring = bell((d - pop_age * 1.5) * 9.0) * exp(-pop_age * 4.5);
	float jelly = sin(pop_age * 30.0) * exp(-pop_age * 8.0) * exp(-d * d * 30.0);
	return v + n * (ring * 0.022 + jelly * 0.020) * step(pop_age, 1.2);
}

vec3 warm(float owner, float facing, vec3 at) {
	float me = 1.0 - step(0.5, abs(owner - hot));
	float d = distance(at, pop_at);
	float ring = bell((d - pop_age * 1.5) * 11.0) * exp(-pop_age * 4.0) * step(pop_age, 1.2);
	return vec3(1.0, 0.62, 0.22) * (me * hot_much * (0.10 + 0.95 * pow(1.0 - facing, 2.2)) + ring * 0.9);
}
