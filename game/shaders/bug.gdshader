shader_type spatial;
render_mode cull_disabled, diffuse_lambert_wrap;
// Бабочка и кузнечик. COLOR.x: своё число. INSTANCE_CUSTOM.x: угол крыла (у кузнечика возраст, крылья трещат сами).
#include "critter.gdshaderinc"
uniform float hops = 0.0;
varying flat float part;
varying float own;
varying vec2 where;

void vertex() {
	part = floor(CUSTOM0.w + 0.5);
	own = COLOR.x;
	where = VERTEX.xz;
	if (part == 1.0 || part == 2.0) {
		float side = UV2.x;
		float a = hops > 0.5 ? 0.35 + 0.75 * sin(TIME * 160.0) : INSTANCE_CUSTOM.x - (part == 2.0 ? 0.10 : 0.0);
		vec2 q = spin(vec2(abs(VERTEX.x), 0.0), a);
		// крыло гибкое: край отстаёт
		VERTEX = vec3(side * q.x, VERTEX.y + q.y, VERTEX.z);
		NORMAL = vec3(-side * sin(a), cos(a), 0.0);
	}
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	if (dot(NORMAL, VIEW) < 0.0) NORMAL = -NORMAL;
	vec3 c;
	if (part == 1.0 || part == 2.0) {
		if (hops > 0.5) {
			// под серыми надкрыльями вспыхивает охра
			c = mix(vec3(0.60, 0.21, 0.05), vec3(0.05, 0.04, 0.03), smoothstep(0.70, 0.86, UV.x));
			BACKLIGHT = c * 0.5;
		} else {
			// четыре породы: охристая, меловая, сизая и бурая
			float k = floor(own * 4.0);
			vec3 main_ = k < 1.0 ? vec3(0.76, 0.31, 0.055) : k < 2.0 ? vec3(0.60, 0.57, 0.46) : k < 3.0 ? vec3(0.21, 0.33, 0.46) : vec3(0.72, 0.52, 0.13);
			vec3 edge = k < 2.0 && k >= 1.0 ? vec3(0.13, 0.11, 0.10) : vec3(0.030, 0.022, 0.020);
			float around = UV.y * 9.0;
			float vein = smoothstep(0.10, 0.02, abs(fract(around) - 0.5)) * smoothstep(0.2, 0.5, UV.x);
			c = main_ * mix(0.55, 1.05, smoothstep(0.0, 0.45, UV.x));
			c = mix(c, edge, vein * 0.55);
			c = mix(c, edge, smoothstep(0.76, 0.86, UV.x + 0.03 * sin(around * 6.283)));
			// светлые точки по тёмному краю и глазок посередине
			float d = length(vec2((UV.x - 0.92) * 9.0, (fract(around) - 0.5) * 1.3));
			c = mix(c, vec3(0.85, 0.78, 0.62), smoothstep(0.42, 0.28, d));
			float spot = length(vec2((UV.x - 0.58) * 6.0, (UV.y - (part == 1.0 ? 0.42 : 0.55)) * 8.0));
			c = mix(c, edge, smoothstep(0.62, 0.50, spot) * step(0.3, fract(own * 9.0)));
			BACKLIGHT = c * 0.75;
		}
	} else {
		c = hops > 0.5 ? mix(vec3(0.20, 0.23, 0.07), vec3(0.32, 0.24, 0.12), step(0.5, own)) * (0.7 + 0.5 * soft(where * 500.0)) : vec3(0.055, 0.042, 0.035);
		if (hops > 0.5 && part == 3.0) c *= mix(0.5, 1.1, step(0.5, fract(where.y * 90.0)));
	}
	ALBEDO = c;
	ROUGHNESS = 0.75;
	SPECULAR = 0.25;
}
