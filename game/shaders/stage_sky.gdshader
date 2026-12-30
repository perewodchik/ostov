shader_type sky;
render_mode use_debanding;
// Задник редактора: тот же берег вокруг, но размытый и приглушённый. Слева, где лежат детали, темнее.
uniform sampler2D shore : source_color, filter_linear, repeat_enable;
uniform float left = 0.30; // какая доля экрана слева под деталями
uniform vec3 night = vec3(0.058, 0.082, 0.100);

// обратно через ACES: на экране должно выйти ровно то, что задумано
vec3 back(vec3 y) {
	vec3 t = clamp(y, 0.0, 0.92) * 0.955;
	vec3 a = 1.0 - 0.983729 * t;
	vec3 b = 0.0245786 - 0.432951 * t;
	vec3 c = -(0.0000905 + 0.238081 * t);
	return (-b + sqrt(b * b - 4.0 * a * c)) / (2.0 * a) / 1.8;
}

void sky() {
	vec2 uv = vec2(atan(EYEDIR.x, -EYEDIR.z) / TAU, 0.5 - EYEDIR.y / max(length(EYEDIR.xz), 0.05) / 1.6782);
	uv.y = clamp(uv.y, 0.002, 0.998);
	vec3 c = textureLod(shore, uv, 0.0).rgb;
	if (AT_CUBEMAP_PASS) {
		// отражения: берег поярче и большой мягкий ящик света сверху
		COLOR = c * 0.55 + vec3(1.0, 0.95, 0.88) * 3.0 * smoothstep(0.70, 0.90, dot(EYEDIR, normalize(vec3(-0.2, 0.9, 0.4))));
	} else {
		c = pow(c, vec3(1.0 / 2.2));
		float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
		c = mix(vec3(l), c, 0.50) * vec3(0.76, 0.98, 1.10);
		c = pow(c, vec3(1.25)) * 0.52;
		vec2 s = SCREEN_UV;
		c *= 1.0 - 0.55 * smoothstep(0.22, 0.85, length((s - vec2(0.66, 0.52)) * vec2(1.0, 0.9)));
		c = mix(c, night, 0.80 * smoothstep(left * 2.1, left * 0.15, s.x));
		COLOR = back(pow(c, vec3(2.2)));
	}
}
