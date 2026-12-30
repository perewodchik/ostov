shader_type spatial;
render_mode specular_schlick_ggx, cull_back, depth_draw_always;
#include "noise.gdshaderinc"
uniform sampler2D screen : hint_screen_texture, filter_linear_mipmap, repeat_disable;
uniform sampler2D depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec3 deep : source_color = vec3(0.012, 0.19, 0.27);
uniform vec3 hills : source_color = vec3(0.17, 0.30, 0.36);
uniform vec3 horizon : source_color = vec3(0.58, 0.72, 0.84);
uniform vec3 zenith : source_color = vec3(0.20, 0.42, 0.72);
uniform vec3 absorb = vec3(1.35, 0.40, 0.30);
uniform vec4 rings[16]; // место, миг и сила каждого круга
uniform float now = 0.0;
varying vec3 world;

vec4 waves(vec2 p, float t) {
	vec4 w = dnoise(vec3(p * 0.55 + vec2(t * 0.22, t * 0.10), t * 0.16)) * vec4(0.55, 0.55, 0.55, 1.0) * 0.13;
	w += dnoise(vec3(p.yx * 1.7 + vec2(-t * 0.35, t * 0.28), t * 0.3)) * vec4(1.7, 1.7, 1.7, 1.0) * 0.032;
	w += dnoise(vec3(p * 5.1 + vec2(t * 0.6, -t * 0.4), t * 0.5)) * vec4(5.1, 5.1, 5.1, 1.0) * 0.0075;
	w += dnoise(vec3(p * 14.0 - vec2(t * 0.8, t * 0.5), t * 0.9)) * vec4(14.0, 14.0, 14.0, 1.0) * 0.0016;
	return w;
}

vec3 seen(vec2 uv, float d, mat4 inv) {
	vec4 v = inv * vec4(uv * 2.0 - 1.0, d, 1.0);
	return v.xyz / v.w;
}

// Круги от лап: наклон воды и гребешок пены.
vec3 ripples(vec2 p) {
	vec3 o = vec3(0.0);
	for (int i = 0; i < 16; i++) {
		float t = now - rings[i].z;
		if (t > 2.6 || t < 0.0) continue;
		vec2 d = p - rings[i].xy;
		float r = length(d);
		float front = 0.10 + t * 0.95;
		if (r > front + 0.35) continue;
		float ring = exp(-pow(abs(r - front) * 7.0 / (1.0 + t), 2.0));
		float k = rings[i].w * exp(-t * 1.5);
		o.xy += d / max(r, 0.02) * sin((r - front) * 34.0) * ring * k * 0.55;
		o.z = max(o.z, k * (ring * 0.50 * smoothstep(0.8, 0.0, t) + smoothstep(0.20, 0.02, r) * smoothstep(0.55, 0.0, t)));
	}
	return o;
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float dist = length(VERTEX);
	float calm = 1.0 / (1.0 + dist * 0.030);
	vec4 w = waves(world.xz, TIME);
	vec3 hop = dist < 40.0 ? ripples(world.xz) : vec3(0.0);
	vec3 n = normalize(vec3(-w.x * calm - hop.x, 1.0, -w.y * calm - hop.y));
	// у третьей и второй волны оси переставлены, это не важно: рябь без направления
	vec3 vn = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	NORMAL = vn;
	// что под водой, со сдвигом от преломления
	vec3 floor0 = seen(SCREEN_UV, texture(depth, SCREEN_UV).r, INV_PROJECTION_MATRIX);
	float thick0 = max(VERTEX.z - floor0.z, 0.0);
	// у края экрана за ним ничего нет: там преломление сходит на нет
	vec2 rim = smoothstep(vec2(0.0), vec2(0.07), SCREEN_UV) * smoothstep(vec2(1.0), vec2(0.93), SCREEN_UV);
	vec2 uv = SCREEN_UV + vn.xy * 0.045 * rim.x * rim.y * clamp(thick0, 0.0, 1.0) / (1.0 + dist * 0.08);
	vec3 bed = seen(uv, texture(depth, uv).r, INV_PROJECTION_MATRIX);
	if (bed.z > VERTEX.z) { uv = SCREEN_UV; bed = floor0; }
	float path = length(bed - VERTEX);
	vec3 through = exp(-absorb * path * 0.95);
	vec3 body = deep * (0.9 + 0.4 * w.w);
	vec3 below = textureLod(screen, uv, 0.0).rgb * through + body * (1.0 - through);
	// отражение: сначала то, что есть на экране, иначе небо от движка
	vec3 view = normalize(VERTEX);
	float fres = 0.02 + 0.98 * pow(1.0 - max(dot(-view, vn), 0.0), 5.0);
	// вдали рябь повёрнута к нам склонами, поэтому зеркало там слабее
	fres *= mix(1.0, 0.62, smoothstep(12.0, 70.0, dist));
	vec3 r = reflect(view, vn);
	vec3 hit = vec3(0.0);
	float got = 0.0;
	if (r.z < 0.35) {
		float step_ = 0.12 + dist * 0.012;
		vec3 q = VERTEX + r * step_ * (0.5 + 0.5 * hash13(vec3(FRAGCOORD.xy, 1.0)));
		for (int i = 0; i < 34; i++) {
			q += r * step_;
			step_ *= 1.11;
			vec4 c = PROJECTION_MATRIX * vec4(q, 1.0);
			vec2 s = c.xy / c.w * 0.5 + 0.5;
			if (s.x < 0.0 || s.x > 1.0 || s.y < 0.0 || s.y > 1.0 || c.w <= 0.0) break;
			float z = seen(s, texture(depth, s).r, INV_PROJECTION_MATRIX).z;
			float gap = z - q.z;
			if (gap > 0.0 && gap < step_ * 2.4 + 0.12) {
				hit = textureLod(screen, s, 0.6).rgb;
				vec2 e = smoothstep(vec2(0.0), vec2(0.10), s) * smoothstep(vec2(1.0), vec2(0.90), s);
				got = e.x * e.y;
				break;
			}
		}
	}
	// за краем экрана отражаются те же горы и небо, иначе видна граница
	vec3 rw = (INV_VIEW_MATRIX * vec4(r, 0.0)).xyz;
	vec3 away = mix(hills, mix(horizon, zenith, smoothstep(0.16, 0.75, rw.y)), smoothstep(0.10, 0.20, rw.y + 0.05 + 0.10 * smoothstep(20.0, 90.0, dist) + (vnoise(vec3(rw.xz * 7.0, 0.0)) - 0.5) * 0.10));
	hit = mix(away, hit, got);
	// пена у берега: полосы бегут к кромке
	vec3 bw = (INV_VIEW_MATRIX * vec4(floor0, 1.0)).xyz;
	float over = max(world.y - bw.y, 0.0);
	float lace = fbm(vec3(world.xz * 3.2, TIME * 0.25)) * 0.6 + vnoise(vec3(world.xz * 13.0, TIME * 0.6)) * 0.4;
	float run = sin(over * 34.0 - TIME * 1.6 + lace * 5.0) * 0.5 + 0.5;
	float foam = smoothstep(0.17, 0.0, over) * smoothstep(0.36, 0.66, lace * 0.75 + run * 0.35) + smoothstep(0.022, 0.0, over) * 0.45 * lace;
	// вдоль взгляда вода над дном тянется далеко, а пена нужна только у самой кромки
	foam *= smoothstep(0.85, 0.15, length(bw.xz - world.xz)) * smoothstep(60.0, 25.0, dist);
	float fizz = vnoise(vec3(world.xz * 21.0, now * 1.3)) * 0.55 + vnoise(vec3(world.xz * 47.0, now * 2.0)) * 0.45;
	float churn = clamp(hop.z, 0.0, 1.0) * smoothstep(0.80 - 0.42 * clamp(hop.z, 0.0, 1.0), 0.92, fizz + 0.16);
	foam = clamp(foam + churn * 0.8, 0.0, 1.0) * 0.82;
	vec3 white = vec3(0.86, 0.90, 0.90);
	ALBEDO = mix(vec3(0.0), white, foam);
	EMISSION = (below * (1.0 - fres) + hit * fres) * (1.0 - foam);
	ROUGHNESS = mix(0.045 + 0.10 * (1.0 - calm), 0.8, foam);
	SPECULAR = mix(0.12, 0.4, foam);
	METALLIC = 0.0;
	// кромка тает, а не режет песок
	ALPHA = smoothstep(0.0, 0.012, over);
}
