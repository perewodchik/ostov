shader_type spatial;
render_mode cull_front, diffuse_burley, specular_schlick_ggx;
#include "touch.gdshaderinc"
// Ровный срез детали на полке. Сквозь обрез видна изнанка кожи: красим её как плоскость среза, и дыра становится торцом.
uniform vec3 back : source_color = vec3(0.3, 0.4, 0.5);
varying vec3 p;
varying flat float owner;

void vertex() {
	p = CUSTOM0.xyz;
	owner = CUSTOM1.w;
}

void fragment() {
	if (only < 0.0 || (owner < 0.5 || whole) && distance(p, crop.xyz) > crop.w) discard;
	if (dot(p, trim.xyz) < trim.w) discard;
	ALBEDO = mix(vec3(0.62, 0.16, 0.17), back, 0.72) * 0.8;
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(-trim.xyz, 0.0)).xyz);
	ROUGHNESS = 0.75;
	SPECULAR = 0.3;
}
