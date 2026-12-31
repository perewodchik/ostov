shader_type spatial;
render_mode cull_disabled;
// Лягушка. COLOR.x: оттенок, COLOR.y: насколько вытянулась в прыжке.
#include "critter.gdshaderinc"
varying vec3 at;
varying float eye;
varying float hue;

void vertex() {
	at = VERTEX;
	eye = CUSTOM0.w * UV2.x;
	hue = COLOR.x;
	// горло дышит
	VERTEX.y -= 0.0022 * (0.5 + 0.5 * sin(TIME * 7.0 + hue * 40.0)) * smoothstep(0.02, 0.04, at.z) * step(at.y, 0.036);
	VERTEX = mix(VERTEX, CUSTOM0.xyz, COLOR.y);
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	vec3 back = mix(vec3(0.075, 0.095, 0.028), vec3(0.15, 0.095, 0.040), hue);
	vec3 under = vec3(0.42, 0.38, 0.25);
	float n = soft(at.xz * 150.0 + hue * 50.0) * 0.6 + soft(at.xz * 420.0) * 0.4;
	vec3 c = mix(under, back, smoothstep(-0.25, 0.30, (INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).y + (n - 0.5) * 0.5));
	c = mix(c, back * 0.32, smoothstep(0.55, 0.64, soft(at.xz * vec2(95.0, 75.0) + 7.0 + hue * 20.0)) * step(0.012, at.y));
	// светлая полоска по хребту
	c = mix(c, under * 0.6, smoothstep(0.0026, 0.0004, abs(at.x)) * smoothstep(0.036, 0.044, at.y) * 0.45);
	c = mix(c, mix(vec3(0.55, 0.36, 0.08), vec3(0.008), smoothstep(0.35, 0.55, eye)), step(0.05, eye));
	ALBEDO = c;
	ROUGHNESS = mix(0.42, 0.06, eye);
	SPECULAR = 0.55;
}
