shader_type spatial;
render_mode cull_disabled;
// Рыбёшка на мелководье: сверху тёмная, как дно, бок вспыхивает серебром. COLOR: своё число и скорость.
#include "critter.gdshaderinc"
varying float up;
varying float along;

void vertex() {
	along = VERTEX.z;
	up = VERTEX.y / 0.0078;
	float back = clamp((0.030 - VERTEX.z) * 14.0, 0.0, 1.2);
	VERTEX.x += sin(TIME * mix(9.0, 30.0, clamp(COLOR.y, 0.0, 1.0)) + VERTEX.z * 60.0 + COLOR.x * 40.0) * 0.0075 * back * back;
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	vec3 c = mix(vec3(0.40, 0.42, 0.38), vec3(0.060, 0.070, 0.042), smoothstep(-0.45, 0.25, up));
	c = mix(c, vec3(0.05), smoothstep(0.18, 0.05, abs(up - 0.05)) * 0.7);
	c = mix(c, vec3(0.01), smoothstep(0.0032, 0.0022, length(vec2(along - 0.026, up * 0.0078 - 0.0012))));
	ALBEDO = c;
	METALLIC = 0.2;
	ROUGHNESS = 0.45;
}
