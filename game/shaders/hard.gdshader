shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;
#include "noise.gdshaderinc"
#include "touch.gdshaderinc"
uniform vec3 accent : source_color = vec3(0.9, 0.4, 0.1);
uniform vec3 mark : source_color = vec3(0.05, 0.05, 0.1);
uniform vec3 belly : source_color = vec3(0.9, 0.85, 0.8);
// 1: деталь на полке, рог светлый, чтобы читался на тёмном
uniform float light = 0.0;
uniform float root = 0.0; // сколько корня спрятать: он сидел бы в коже
varying vec3 at;
varying flat float owner;
varying flat float seed;

void vertex() {
	owner = UV2.x;
	seed = COLOR.g;
	at = VERTEX;
	VERTEX = plop(VERTEX, NORMAL);
}

void fragment() {
	if (only >= 0.0 && (UV.x < root || dot(at, trim.xyz) < trim.w)) discard;
	float t = UV.x, kind = COLOR.r * 4.0;
	float n1 = vnoise(vec3(UV.y * 22.0, t * 5.0, seed * 40.0));
	vec3 c; float rough;
	if (kind < 0.5) {
		// рог, коготь, копыто: слоями, к кончику темнее и глаже
		float rings = sin(t * 95.0 + n1 * 2.5) * 0.5 + 0.5;
		c = mix(mix(vec3(0.42, 0.36, 0.31), vec3(0.80, 0.70, 0.55), light), mix(vec3(0.045, 0.040, 0.045), vec3(0.42, 0.34, 0.27), light), smoothstep(0.05, 0.75, t)) * (0.72 + 0.35 * n1 + 0.16 * rings * (1.0 - t));
		rough = mix(0.58, 0.24, t);
	} else if (kind > 1.4 && kind < 1.6) {
		c = vec3(0.60, 0.20, 0.22) * (0.8 + 0.3 * n1);
		rough = 0.25;
	} else if (kind < 1.5) {
		c = mix(vec3(0.52, 0.36, 0.20), vec3(0.88, 0.82, 0.68), smoothstep(0.0, 0.35, t)) * (0.85 + 0.2 * n1);
		rough = 0.22;
	} else if (kind > 2.5) {
		// клюв: роговой, тёплый, с глянцем и тёмным кончиком
		c = mix(accent * 1.05 + 0.03, mix(accent, vec3(0.95, 0.80, 0.45), 0.45), smoothstep(0.1, 0.5, t));
		c = mix(c, vec3(0.07, 0.05, 0.05), smoothstep(0.72, 0.98, t)) * (0.80 + 0.35 * n1);
		rough = 0.30;
	} else {
		c = mix(mix(mark, accent, 0.30), accent, smoothstep(0.05, 0.55, t)) * (0.65 + 0.6 * n1);
		c = mix(c, mix(accent, belly, 0.6), smoothstep(0.70, 1.0, t));
		rough = 0.45;
		BACKLIGHT = accent * 0.5;
	}
	ALBEDO = c;
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	EMISSION = warm(owner, clamp(dot(NORMAL, VIEW), 0.0, 1.0), at);
}
