shader_type sky;
render_mode use_half_res_pass;
#include "noise.gdshaderinc"
uniform vec3 zenith : source_color = vec3(0.10, 0.27, 0.56);
uniform vec3 middle : source_color = vec3(0.34, 0.56, 0.80);
uniform vec3 haze : source_color = vec3(0.86, 0.84, 0.78);
uniform vec3 sun_color : source_color = vec3(1.0, 0.86, 0.66);
uniform vec3 lit_color = vec3(1.08, 1.02, 0.94);
uniform vec3 dark_color = vec3(0.50, 0.55, 0.66);
uniform float cover_ = 0.0; // насколько затянуто
uniform float mist = 0.0;
uniform float stars = 0.0;
uniform float moon = 0.0;

float cloud(vec2 p, float detail) {
	vec3 q = vec3(p, 0.0);
	float n = vnoise(q) * 0.5 + vnoise(q * 2.1 + 3.1) * 0.26 + vnoise(q * 4.3 + 7.7) * 0.14;
	if (detail > 0.5) n += vnoise(q * 9.1 + 1.7) * 0.07 + vnoise(q * 19.0 + 5.0) * 0.035;
	return n;
}

void sky() {
	vec3 d = EYEDIR;
	float up = max(d.y, 0.0);
	float s = max(dot(d, LIGHT0_DIRECTION), 0.0);
	vec3 c = mix(middle, zenith, pow(smoothstep(0.02, 0.75, up), 0.75));
	c = mix(c, haze, exp(-up * 8.5) * 0.86);
	c += sun_color * (pow(s, 6.0) * 0.16 + pow(s, 60.0) * 0.30);
	if (stars > 0.01 && d.y > 0.0) {
		vec3 q = d * 190.0, i = floor(q);
		vec3 h = hash33(i);
		float one = smoothstep(0.42, 0.05, length(fract(q) - 0.5 - (h - 0.5) * 0.4)) * step(0.988, hash13(i + 9.0));
		// дымка Млечного пути: полоса наискосок
		float band = exp(-pow(dot(d, normalize(vec3(0.55, 0.35, -0.75))) * 3.2, 2.0)) * smoothstep(0.35, 0.75, cloud(d.xz * 2.3 + d.y, 1.0));
		c += (vec3(0.75, 0.85, 1.0) * one * (0.25 + 1.5 * h.x * h.x) + vec3(0.030, 0.036, 0.055) * band) * stars * smoothstep(0.02, 0.25, d.y);
	}
	if (d.y > 0.012) {
		// кучевые: низ в тени, верх на солнце
		vec2 p = d.xz / (d.y + 0.10) * 0.95 + vec2(1.7, 0.4);
		float n = cloud(p, 1.0);
		float lit = cloud(p + LIGHT0_DIRECTION.xz * 0.16, 0.0);
		float cover = smoothstep(mix(0.50, 0.12, cover_), mix(0.68, 0.40, cover_), n);
		float shade = clamp(0.62 + (n - lit) * 3.2, 0.0, 1.0);
		vec3 k = mix(dark_color, lit_color, shade) + sun_color * pow(s, 8.0) * 0.35;
		// перистые выше
		vec2 w = d.xz / (d.y + 0.25);
		float wisp = smoothstep(0.50, 0.85, cloud(vec2(w.x * 1.2 + w.y * 0.5, w.y * 5.0), 1.0)) * 0.35;
		float far = smoothstep(0.012, 0.16, d.y);
		c = mix(c, lit_color * 0.93, wisp * far);
		c = mix(c, mix(haze, k, smoothstep(0.03, 0.30, d.y)), cover * far * 0.94);
	}
	if (d.y < 0.0) c = mix(haze * 0.9, vec3(0.20, 0.22, 0.17), smoothstep(0.0, -0.25, d.y));
	// в тумане неба не видно совсем, только светлее вокруг солнца
	c = mix(c, haze * (1.0 + 0.35 * pow(s, 5.0)), mist * mix(0.55, 1.0, exp(-up * 2.5)));
	float disc = smoothstep(0.9996, 0.9999, s) * 12.0;
	if (moon > 0.5) {
		// луна крупнее солнца, с пятнами и ореолом
		vec3 f = (d - LIGHT0_DIRECTION * dot(d, LIGHT0_DIRECTION)) * 60.0;
		disc = smoothstep(0.99972, 0.99982, s) * (0.75 + 0.55 * vnoise(f * 2.2 + 4.0)) * 1.1 + pow(s, 900.0) * 0.10;
	}
	c += LIGHT0_COLOR * disc * (1.0 - cover_ * 0.97) * (1.0 - mist * 0.93);
	COLOR = c * 0.92;
}
