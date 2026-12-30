shader_type sky;
render_mode use_half_res_pass;
#include "noise.gdshaderinc"
uniform vec3 zenith : source_color = vec3(0.10, 0.27, 0.56);
uniform vec3 middle : source_color = vec3(0.34, 0.56, 0.80);
uniform vec3 haze : source_color = vec3(0.86, 0.84, 0.78);
uniform vec3 sun_color : source_color = vec3(1.0, 0.86, 0.66);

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
	if (d.y > 0.012) {
		// кучевые: низ в тени, верх на солнце
		vec2 p = d.xz / (d.y + 0.10) * 0.95 + vec2(1.7, 0.4);
		float n = cloud(p, 1.0);
		float lit = cloud(p + LIGHT0_DIRECTION.xz * 0.16, 0.0);
		float cover = smoothstep(0.50, 0.68, n);
		float shade = clamp(0.62 + (n - lit) * 3.2, 0.0, 1.0);
		vec3 k = mix(vec3(0.50, 0.55, 0.66), vec3(1.08, 1.02, 0.94), shade) + sun_color * pow(s, 8.0) * 0.35;
		// перистые выше
		vec2 w = d.xz / (d.y + 0.25);
		float wisp = smoothstep(0.50, 0.85, cloud(vec2(w.x * 1.2 + w.y * 0.5, w.y * 5.0), 1.0)) * 0.35;
		float far = smoothstep(0.012, 0.16, d.y);
		c = mix(c, vec3(1.0, 0.98, 0.95), wisp * far);
		c = mix(c, mix(haze, k, smoothstep(0.03, 0.30, d.y)), cover * far * 0.94);
	}
	if (d.y < 0.0) c = mix(haze * 0.9, vec3(0.20, 0.22, 0.17), smoothstep(0.0, -0.25, d.y));
	c += LIGHT0_COLOR * smoothstep(0.9996, 0.9999, s) * 12.0;
	COLOR = c * 0.92;
}
