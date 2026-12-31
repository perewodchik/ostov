shader_type spatial;
render_mode cull_disabled;
// Краб и его норка. COLOR: шаг, насколько идёт, клешни, какая сторона крупнее. У норки COLOR.x: ил или песок.
#include "critter.gdshaderinc"
varying flat float part;
varying vec3 at;
varying vec3 kind; // свой оттенок, ил, вес
varying float along;

void vertex() {
	part = floor(CUSTOM0.w + 0.5);
	at = VERTEX;
	along = UV2.x;
	kind = vec3(INSTANCE_CUSTOM.x, INSTANCE_CUSTOM.y, UV2.y);
	if (part == 4.0 || part == 5.0) {
		kind = vec3(fract(INSTANCE_CUSTOM.x * 13.0), COLOR.x, 0.0);
	} else {
		if (part == 1.0) {
			// нога идёт по кругу: вбок по земле, обратно по воздуху
			float ph = COLOR.x + UV2.y, w = UV2.x;
			VERTEX.x += sin(ph) * 0.017 * w * COLOR.y;
			VERTEX.y += max(cos(ph), 0.0) * 0.018 * w * COLOR.y;
		} else if (part == 2.0) {
			// клешня поднимается от плеча, крупная выше
			float a = -COLOR.z * (UV2.y > 0.0 ? 1.15 : 0.7) * smoothstep(0.1, 0.7, UV2.x);
			vec2 o = CUSTOM0.yz;
			VERTEX.yz = o + spin(VERTEX.yz - o, a);
			NORMAL.yz = spin(NORMAL.yz, a);
			VERTEX.x *= 1.0 + 0.12 * max(COLOR.z, 0.0);
		}
		if (part < 4.0) {
			// на бегу тело покачивается
			VERTEX.y += 0.004 * sin(COLOR.x * 2.0) * COLOR.y * (part == 1.0 ? 1.0 - UV2.x : 1.0);
			VERTEX.x *= COLOR.w; // у одних крупная клешня справа, у других слева
			NORMAL.x *= COLOR.w;
		}
	}
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	float mud = kind.y;
	vec3 sand = mix(vec3(0.52, 0.43, 0.30), vec3(0.150, 0.122, 0.092), smoothstep(0.2, 0.7, mud));
	if (part == 4.0) {
		float r = along;
		float n = soft(at.xz * 260.0) * 0.5 + soft(at.xz * 90.0) * 0.5;
		// у самой дыры песок сырой, край её рваный
		vec3 c = mix(sand * 0.62, sand * (0.82 + 0.4 * n), smoothstep(0.05, 0.13, r));
		float hole = smoothstep(0.047, 0.036, r + 0.010 * (soft(vec2(atan(at.x, at.z) * 3.0, 2.0)) - 0.5));
		ALBEDO = mix(c, vec3(0.006, 0.005, 0.004), hole);
		// к краю кучка рассыпается по зёрнам
		if (r > 0.105 && grain(floor(at.xz * 420.0)) < smoothstep(0.105, 0.165, r)) discard;
		ROUGHNESS = mix(0.95, 0.6, mud);
		SPECULAR = 0.2 * (1.0 - hole);
	} else if (part == 5.0) {
		ALBEDO = sand * (0.62 + 0.32 * soft(at.xz * 300.0));
		ROUGHNESS = 0.95;
		SPECULAR = 0.15;
	} else {
		// песчаный краб под цвет пляжа, на иле тёмный с рыжими клешнями
		vec3 base = mix(mix(vec3(0.36, 0.265, 0.155), vec3(0.32, 0.175, 0.090), kind.x), vec3(0.115, 0.105, 0.110), smoothstep(0.2, 0.7, mud));
		vec3 warm = mix(vec3(0.50, 0.22, 0.075), vec3(0.62, 0.20, 0.060), smoothstep(0.1, 0.6, mud));
		vec3 c = base;
		if (part == 0.0) {
			float top = smoothstep(0.028, 0.050, at.y);
			float spots = smoothstep(0.52, 0.70, soft(at.xz * vec2(130.0, 170.0) + kind.x * 30.0));
			c = mix(base * vec3(1.35, 1.3, 1.2), base * 0.85, top);
			c = mix(c, base * 0.36, spots * top * 0.75);
			// борозды на спинке
			float groove = smoothstep(0.0028, 0.0, abs(abs(at.x) - 0.017 - 0.10 * at.z * at.z * 60.0 * 0.3)) * smoothstep(-0.03, -0.01, at.z) * top;
			c *= 1.0 - 0.45 * groove;
		} else if (part == 1.0) {
			c = mix(base * 1.05, warm * 0.8, 0.35);
			c *= mix(0.65, 1.1, step(0.5, fract(along * 4.0 + 0.2 * soft(at.xz * 200.0)))) ;
			c = mix(c, base * 0.35, smoothstep(0.90, 1.0, along));
		} else if (part == 2.0) {
			c = mix(base, warm, smoothstep(0.5, 0.8, along));
			c = mix(c, vec3(0.80, 0.70, 0.58), smoothstep(0.86, 1.0, UV.x) * step(0.99, along));
			c *= 0.85 + 0.3 * soft(at.xz * 240.0);
		} else {
			c = mix(base, vec3(0.012), smoothstep(0.6, 0.9, along));
		}
		ALBEDO = c;
		ROUGHNESS = part == 3.0 ? mix(0.4, 0.08, along) : mix(0.55, 0.32, mud);
		SPECULAR = 0.4;
	}
}
