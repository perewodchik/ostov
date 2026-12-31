shader_type spatial;
render_mode specular_schlick_ggx, diffuse_burley;
#include "noise.gdshaderinc"
// Горячая вода: посередине глубокая синь, к краю бирюза, потом жёлтые и рыжие бактерии, каждая при своём тепле.
// UV.x: метров до борта, UV.y: какая по счёту.
varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 p = world.xz;
	float r = UV.x;
	vec3 a = flat_noise(p * 1.3 + UV.y * 7.0), b = flat_noise(p * 5.3), c1 = flat_noise(p * 21.0);
	float e = r + (a.z - 0.5) * 0.55 + (b.z - 0.5) * 0.20;
	vec3 c = mix(vec3(0.24, 0.075, 0.018), vec3(0.50, 0.21, 0.030), smoothstep(0.0, 0.28, e));
	c = mix(c, vec3(0.56, 0.42, 0.085), smoothstep(0.24, 0.55, e));
	c = mix(c, vec3(0.20, 0.44, 0.27), smoothstep(0.52, 0.86, e));
	c = mix(c, vec3(0.025, 0.270, 0.310), smoothstep(0.80, 1.35, e));
	c = mix(c, vec3(0.006, 0.090, 0.170), smoothstep(1.30, 2.90, e));
	// дно видно у края: корка в трещинах
	vec2 aw, to;
	float crust = flat_cells(p * 3.3 + a.xy * 0.3, 1.0, 0.0, aw, to).x;
	c *= mix(1.0, 0.72 + 0.28 * smoothstep(0.0, 0.10, crust), smoothstep(1.3, 0.2, e));
	c *= 0.86 + 0.28 * c1.z * smoothstep(1.6, 0.2, e) + 0.12 * b.z;
	// рябь от пузырей, которые поднимаются посередине
	float far = smoothstep(45.0, 10.0, length(VERTEX));
	vec3 w1 = flat_noise(p * 2.2 + TIME * vec2(0.25, 0.17)), w2 = flat_noise(p * 6.0 - TIME * vec2(0.5, 0.35));
	vec3 hop = drops(p * 0.55, TIME * 0.8) * 0.8 * far;
	vec2 s = (w1.xy * 0.030 + w2.xy * 0.020 + hop.xy * 0.20) * far;
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * vec4(-s.x, 1.0, -s.y, 0.0)).xyz);
	ROUGHNESS = 0.07;
	SPECULAR = 0.5;
}
