shader_type spatial;
render_mode cull_disabled, diffuse_lambert_wrap, specular_schlick_ggx;
// Веточка с ягодами в зубах: листья, кора и ягоды. Кусты на берегу рисует flora.gdshader.
#include "noise.gdshaderinc"
varying flat vec2 part; // из чего (0 лист, 1 ветка, 2 ягода) и своё случайное число
varying vec2 inside; // по листу: вдоль и поперёк
varying vec3 at;
varying vec3 lean;
const vec3 tint = vec3(0.9);

void vertex() {
	at = VERTEX;
	lean = NORMAL;
	part = UV2;
	inside = UV;
}

void fragment() {
	vec3 n = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(FRONT_FACING ? lean : -lean, 0.0)).xyz);
	vec3 up_ = (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz;
	float px = length(fwidth(at));
	if (part.x < 0.5) {
		// лист: светлая жилка, от неё косые, край потемнее, у молодых краснота
		float x = abs(inside.y - 0.5) * 2.0, t = inside.x;
		float near = 1.0 - smoothstep(0.0012, 0.006, px);
		float side = smoothstep(0.16, 0.0, abs(fract((t - x * 0.22) * 6.5) - 0.5)) * smoothstep(1.0, 0.55, x) * near;
		float rib = smoothstep(0.10, 0.02, x) * smoothstep(1.0, 0.8, t);
		float young = smoothstep(0.62, 0.95, part.y);
		vec3 old = mix(vec3(0.030, 0.082, 0.022), vec3(0.082, 0.150, 0.034), fract(part.y * 7.7));
		vec3 c = mix(old, mix(vec3(0.20, 0.27, 0.055), vec3(0.34, 0.13, 0.055), smoothstep(0.80, 1.0, part.y)), young * 0.85);
		// редкий лист желтеет с края или поеден пятнами
		float sick = step(0.88, fract(part.y * 31.3));
		float spot = vnoise(at * 60.0);
		c = mix(c, vec3(0.36, 0.25, 0.055), sick * smoothstep(0.35, 0.95, x * 0.6 + t * 0.5 + (spot - 0.5) * 0.5));
		c = mix(c, vec3(0.10, 0.055, 0.025), smoothstep(0.74, 0.80, spot) * 0.7 * near);
		c *= 0.80 + 0.35 * vnoise(at * 130.0) * near + 0.12 * (1.0 - near);
		c = mix(c, mix(vec3(0.21, 0.27, 0.10), vec3(0.33, 0.10, 0.06), young), max(rib * 0.65, side * 0.32) * mix(0.35, 1.0, near));
		c *= 1.0 - 0.22 * smoothstep(0.80, 1.0, x);
		// испод светлее и матовый
		if (!FRONT_FACING) c = mix(c, vec3(0.135, 0.180, 0.085), 0.55);
		ALBEDO = c * tint;
		NORMAL = normalize(mix(n, up_, 0.22));
		ROUGHNESS = (FRONT_FACING ? mix(0.50, 0.66, spot) : 0.78);
		SPECULAR = 0.32;
		BACKLIGHT = c * tint * mix(vec3(1.5, 1.7, 0.6), vec3(2.0, 1.1, 0.5), young);
	} else if (part.x < 1.5) {
		// кора серо-бурая в мелких рубчиках, плодоножки зелёные с краснотой
		float fib = vnoise(vec3(at.x * 160.0, at.y * 34.0, at.z * 160.0));
		vec3 c = mix(vec3(0.085, 0.062, 0.046), vec3(0.205, 0.170, 0.130), fib);
		c = mix(c, vec3(0.20, 0.16, 0.055), step(0.5, part.y));
		ALBEDO = c * tint;
		NORMAL = n;
		ROUGHNESS = 0.86;
	} else {
		// ягода: тугая, с сизым налётом сверху и засохшей звёздочкой на кончике
		float bloom_ = smoothstep(0.30, 0.75, vnoise(at * 95.0)) * smoothstep(-0.3, 0.7, dot(n, up_));
		vec3 c = mix(vec3(0.62, 0.075, 0.022), vec3(0.36, 0.008, 0.026), smoothstep(0.35, 0.75, part.y));
		c = mix(c, vec3(0.10, 0.006, 0.030), smoothstep(0.82, 1.0, part.y));
		c = mix(c, vec3(0.42, 0.30, 0.36), bloom_ * 0.20);
		c = mix(c, vec3(0.030, 0.014, 0.010), smoothstep(0.90, 0.97, inside.x));
		ALBEDO = c * mix(0.75, 1.0, tint.r);
		NORMAL = n;
		ROUGHNESS = mix(0.17, 0.42, bloom_);
		SPECULAR = 0.55;
		// просвечивает на солнце
		BACKLIGHT = vec3(0.50, 0.035, 0.020) * smoothstep(1.0, 0.5, part.y);
	}
}
