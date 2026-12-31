shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;
#include "hide.gdshaderinc"
#include "touch.gdshaderinc"
#include "wild.gdshaderinc"
uniform float wind = 1.0;
varying vec3 tint;
varying vec3 lit;
varying float tip;

void vertex() {
	float t = CUSTOM1.y, seed = CUSTOM1.z;
	tip = t;
	// цвет берётся у корня и один на весь пучок: так рисунок остаётся чётким
	vec3 c = coat(CUSTOM0, COLOR, CUSTOM2, NORMAL);
	c *= 0.78 + 0.44 * fract(seed * 7.13);
	c = mix(c, mix(c, vec3(1.0, 0.96, 0.90), 0.22), step(0.90, fract(seed * 13.7)) * smoothstep(0.3, 1.0, t));
	float root = mix(0.30, 1.0, smoothstep(0.0, 0.55, t));
	tint = c * root * mix(0.6, 1.0, COLOR.r) * (1.0 + 0.22 * t * t);
	lit = warm(CUSTOM1.x, clamp(dot(NORMAL, normalize((inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz - VERTEX)), 0.0, 1.0), VERTEX) * (0.4 + 0.6 * t);
	if (only >= 0.0 && CUSTOM1.x < 0.5 && distance(CUSTOM0.xyz, crop.xyz) > crop.w) VERTEX = vec3(0.0); // чужой пучок: стянут в точку и не виден
	if (seed > dye.w) VERTEX = vec3(0.0); // пучки появляются по одному, пока дикий зверь подходит
	VERTEX = plop(VERTEX, NORMAL);
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// мокрый мех темнеет и слипается
	float soak = max(smoothstep(0.17, 0.0, w.y + 0.32), 0.62 * soaked);
	tint *= mix(1.0, 0.50, soak);
	VERTEX += vec3(sin(TIME * 1.7 + w.z * 5.0 + w.y * 3.0), 0.0, cos(TIME * 1.3 + w.x * 6.0)) * 0.0035 * t * t * wind;
}

void fragment() {
	ALBEDO = tint * dye.rgb;
	NORMAL = FRONT_FACING ? NORMAL : NORMAL;
	ROUGHNESS = 0.62;
	SPECULAR = 0.28;
	EMISSION = lit * 0.7;
}

// Мех светится по краю, когда солнце за зверем: свет проходит сквозь кончики волос.
void light() {
	float nl = dot(NORMAL, LIGHT);
	vec3 sun = LIGHT_COLOR * ATTENUATION / PI;
	DIFFUSE_LIGHT += sun * max(nl + 0.45, 0.0) / 2.1;
	float edge = pow(1.0 - clamp(abs(dot(NORMAL, VIEW)), 0.0, 1.0), 2.2);
	// белый мех и так светлый: полный свет выбивает его в сплошное белое пятно
	float calm = mix(1.0, 0.30, smoothstep(0.15, 0.65, dot(ALBEDO, vec3(0.3, 0.6, 0.1))));
	float against = calm * pow(clamp(dot(-VIEW, LIGHT) * 0.5 + 0.5, 0.0, 1.0), 2.0);
	DIFFUSE_LIGHT += sun * edge * against * smoothstep(0.15, 1.0, tip) * 3.8;
	SPECULAR_LIGHT += sun * vec3(1.0, 0.90, 0.74) * edge * against * smoothstep(0.45, 1.0, tip) * 0.42;
	// шелковистый блик поперёк волоса
	vec3 h = normalize(LIGHT + VIEW);
	SPECULAR_LIGHT += sun * pow(clamp(dot(NORMAL, h), 0.0, 1.0), 22.0) * 0.10 * smoothstep(0.2, 0.9, tip) * max(nl, 0.0);
}
