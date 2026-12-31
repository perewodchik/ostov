shader_type spatial;
render_mode specular_schlick_ggx;
#include "noise.gdshaderinc"
uniform vec3 back : source_color = vec3(0.3, 0.4, 0.5);
uniform float blink = 0.0;
uniform vec2 mood = vec2(0.0); // злость и страх
instance uniform vec4 lids = vec4(0.0); // то же у дикого зверя: веко, злость, страх, краска у них на вид одна
varying flat vec4 own; // цвет радужки и зрачок: 0 круг, 1 щель, 2 полоса, плюс 4 или 8: с какой стороны переносица
varying vec3 dir;
varying vec3 eye;
varying flat vec3 ax;
varying flat vec3 ay;
varying flat vec3 az;

void vertex() {
	dir = normalize(VERTEX);
	own = INSTANCE_CUSTOM;
	// поворот глаза: во фрагментном шейдере матрица одна на все глаза сразу
	ax = normalize(MODEL_MATRIX[0].xyz);
	ay = normalize(MODEL_MATRIX[1].xyz);
	az = normalize(MODEL_MATRIX[2].xyz);
	eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz - VERTEX;
}

void fragment() {
	vec2 mood_ = mood + lids.yz;
	float blink_ = blink + lids.x;
	vec3 d = normalize(dir);
	vec3 iris = pow(own.rgb, vec3(2.2));
	int pupil = int(own.a + 0.5) % 4;
	int side = int(own.a + 0.5) / 4;
	float inner = side == 0 ? 0.0 : side == 1 ? -d.x : d.x; // в плюс к переносице
	// злой щурится, и веко косо садится к переносице, у испуганного глаз приоткрыт больше и опущен наружу
	float squint = max(mood_.x, 0.55 * mood_.y);
	float upper = mix(0.95, 0.30, squint) - inner * (0.42 * mood_.x - 0.30 * mood_.y * (1.0 - mood_.x));
	float lower = mix(1.0, 0.34, squint);
	// радужка лежит глубже роговицы: взгляд преломляется и доходит до неё со сдвигом
	vec3 v = -normalize(eye);
	vec3 r = refract(v, d, 1.0 / 1.34);
	float deep = 0.20 * smoothstep(0.55, 1.0, d.z);
	vec2 q = d.xy + r.xy / max(-r.z, 0.35) * deep;
	float rad = length(q);
	float a = atan(q.y, q.x);
	const float R = 0.74;
	float fib = vnoise(vec3(cos(a) * 9.0, sin(a) * 9.0, rad * 3.0)) * 0.6 + vnoise(vec3(cos(a) * 26.0, sin(a) * 26.0, rad * 6.0)) * 0.4;
	vec3 col = iris * (0.45 + 0.95 * fib);
	col = mix(col, iris * vec3(1.35, 1.15, 0.7) + 0.05, smoothstep(0.48, 0.24, rad) * 0.7);
	col *= 1.0 - 0.80 * smoothstep(R * 0.72, R, rad);
	float wide = 1.0 - 0.30 * mood_.x + 0.35 * mood_.y; // со злости зрачок сужен, со страху во весь глаз
	float hole = pupil == 0 ? length(q) / 0.43 : pupil == 1 ? length(q / vec2(0.105, 0.56)) : length(q / vec2(0.50, 0.17));
	hole /= wide;
	col = mix(vec3(0.004), col, smoothstep(0.92, 1.06, hole));
	vec3 white = mix(vec3(0.16, 0.10, 0.08), iris * 0.10, 0.4);
	col = mix(col, white, smoothstep(R, R + 0.05, rad));
	// веко бросает тень на верх глаза
	col *= mix(1.0, 0.35, smoothstep(0.10, 0.62, d.y));
	// моргает: веко съезжает по шару
	float lid = smoothstep(0.03, -0.03, mix(upper, -0.75, blink_) - d.y) + smoothstep(0.03, -0.03, d.y + mix(lower, 0.72, blink_));
	lid = clamp(lid, 0.0, 1.0) * step(0.001, max(blink_, squint));
	// под прищуренным веком тень
	col *= 1.0 - 0.6 * smoothstep(0.16, 0.0, upper - d.y) * squint;
	col = mix(col, back * 0.55, lid);
	// слёзная плёнка: у нижнего века вода собирается валиком и ловит свет
	float brim = smoothstep(0.16, 0.02, abs(d.y + 0.50 + 0.10 * d.x * d.x)) * smoothstep(0.0, 0.4, d.z) * (1.0 - lid);
	vec3 wet = normalize(d + vec3(0.0, 0.55, 0.12) * brim);
	NORMAL = normalize((VIEW_MATRIX * vec4(ax * wet.x + ay * wet.y + az * wet.z, 0.0)).xyz);
	// в роговице отражается небо и полоска берега
	vec3 rw = (INV_VIEW_MATRIX * vec4(reflect(-VIEW, NORMAL), 0.0)).xyz;
	vec3 sky = mix(vec3(0.20, 0.27, 0.20), mix(vec3(0.80, 0.90, 1.0), vec3(0.32, 0.52, 0.85), smoothstep(0.1, 0.8, rw.y)), smoothstep(-0.04, 0.10, rw.y));
	float fres = 0.045 + 0.95 * pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 5.0);
	vec3 shine = sky * (fres + 0.05 * brim) * (1.0 - lid);
	ALBEDO = col;
	ROUGHNESS = mix(0.04, 0.75, lid);
	SPECULAR = mix(0.75, 0.25, lid);
	CLEARCOAT = 1.0 - lid;
	CLEARCOAT_ROUGHNESS = 0.02;
	EMISSION = col * 0.10 + shine * 0.9;
}
