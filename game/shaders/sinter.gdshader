shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx, cull_disabled;
#include "noise.gdshaderinc"
// Накипь вокруг горячей воды: белёсая кромка, снаружи натёки, рыжие там, где вода переливается.
// UV.x: место по кругу, UV.y: поперёк борта, от подошвы снаружи до воды внутри. COLOR.r: своё число лужи.
varying vec3 world;
varying vec3 wn;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
}

void fragment() {
	vec3 p = world, n = normalize(wn);
	float px = length(fwidth(p));
	float f1 = 1.0 - smoothstep(0.25, 0.9, px * 17.0), f2 = 1.0 - smoothstep(0.25, 0.9, px * 70.0);
	vec4 a = dnoise(p * 1.7), b = dnoise(p * vec3(6.0, 3.0, 6.0) + a.xyz * 0.3), c1 = dnoise(p * 17.0), d = dnoise(p * 70.0);
	// ступеньки в палец высотой: накипь растёт слоями
	float lie = p.y * 26.0 + b.w * 2.2;
	float step_ = abs(fract(lie) - 0.5) * 2.0;
	float thin = 1.0 - smoothstep(0.25, 0.9, px * 26.0);
	vec3 slope = a.xyz * 0.05 + b.xyz * 0.10 + c1.xyz * 0.14 * f1 + d.xyz * 0.10 * f2;
	slope.y += (step_ - 0.5) * 0.5 * thin * (1.0 - smoothstep(0.6, 0.95, abs(n.y)));
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	vec3 c = mix(vec3(0.62, 0.55, 0.42), vec3(0.78, 0.74, 0.65), smoothstep(0.3, 0.7, a.w * 0.5 + b.w * 0.5)) * (0.80 + 0.25 * c1.w);
	// где вода переливается, растут рыжие плёнки: полосами вниз
	float spill = smoothstep(0.42, 0.66, flat_noise(vec2(UV.x * 23.0, COLOR.r * 50.0)).z * 0.62 + flat_noise(vec2(UV.x * 71.0, UV.y * 2.0)).z * 0.38 + 0.12 * (c1.w - 0.5));
	vec3 film = mix(vec3(0.50, 0.17, 0.035), vec3(0.60, 0.40, 0.10), smoothstep(0.35, 0.7, b.w));
	c = mix(c, film * (0.75 + 0.5 * c1.w), spill * 0.82 * smoothstep(0.98, 0.6, UV.y));
	c = mix(c, vec3(0.40, 0.17, 0.035), smoothstep(0.72, 0.90, UV.y) * 0.75);
	float wet = max(max(spill * 0.8, smoothstep(0.55, 0.72, UV.y)), soaked);
	c *= mix(1.0, 0.72, wet);
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = mix(0.85, 0.24, wet);
	SPECULAR = 0.45;
	AO = 0.7 + 0.3 * step_ * thin;
}
