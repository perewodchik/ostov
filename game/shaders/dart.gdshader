shader_type spatial;
render_mode cull_disabled;
// Стрекоза: тело плотное, крылья прозрачные и дрожат быстрее, чем видит глаз.
#include "critter.gdshaderinc"
varying flat float part;
varying float own;
varying float head;
varying vec2 where;

void vertex() {
	part = floor(CUSTOM0.w + 0.5);
	own = COLOR.x;
	head = UV2.x;
	where = VERTEX.xz;
	if (part > 0.5) {
		float beat = sin(TIME * 190.0 + (part > 1.5 ? 2.2 : 0.0) + own * 9.0);
		vec2 q = spin(vec2(abs(VERTEX.x), 0.0), 0.12 + 0.40 * beat);
		VERTEX = vec3(UV2.x * q.x, VERTEX.y + q.y, VERTEX.z);
	}
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	if (part > 0.5) {
		if (dot(NORMAL, VIEW) < 0.0) NORMAL = -NORMAL;
		float edge = smoothstep(0.88, 1.0, UV.x);
		float net = max(smoothstep(0.38, 0.5, abs(fract(UV.y * 8.0) - 0.5)), smoothstep(0.40, 0.5, abs(fract(UV.x * 9.0) - 0.5)));
		// тёмное пятнышко у вершины, как у настоящих
		float mark = smoothstep(0.03, 0.02, abs(UV.y - 0.36)) * step(0.72, UV.x);
		ALPHA = clamp(0.10 + 0.22 * net + 0.35 * edge + 0.7 * mark, 0.0, 0.85);
		ALBEDO = mix(vec3(0.75, 0.80, 0.82), vec3(0.08, 0.06, 0.05), max(net * 0.6, mark));
		ROUGHNESS = 0.12;
		SPECULAR = 0.9;
	} else {
		vec3 c = mix(vec3(0.045, 0.13, 0.17), vec3(0.34, 0.075, 0.02), step(0.5, own));
		c *= mix(0.30, 1.0, step(0.22, fract(where.y * 95.0)));
		c = mix(c, vec3(0.10, 0.12, 0.05), step(0.0, where.y));
		c = mix(c, vec3(0.16, 0.05, 0.025), step(0.5, head));
		ALBEDO = c;
		ROUGHNESS = 0.4;
		SPECULAR = 0.4;
		ALPHA = 1.0;
	}
}
