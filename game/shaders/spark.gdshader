shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled;
// Светлячок: тёплая точка с мягким ореолом. Разгорается плавно, гаснет чуть медленнее, каждый в своём ритме.
varying float power;

void vertex() {
	float seed = COLOR.x;
	float t = fract(TIME * mix(0.20, 0.34, seed) + seed * 17.0);
	power = smoothstep(0.0, 0.10, t) * smoothstep(0.62, 0.16, t) * COLOR.y;
	vec4 mid = VIEW_MATRIX * vec4(MODEL_MATRIX[3].xyz, 1.0);
	// вдали точка не должна стать мельче пикселя
	float grow = max(1.0, -mid.z / 11.0);
	power /= sqrt(grow);
	POSITION = PROJECTION_MATRIX * (mid + vec4(VERTEX.xy * grow, 0.0, 0.0));
}

void fragment() {
	float r = length(UV * 2.0 - 1.0);
	float core = smoothstep(0.17, 0.05, r), halo = exp(-r * r * 9.0) * smoothstep(1.0, 0.6, r);
	ALBEDO = (vec3(2.6, 2.5, 0.9) * core + vec3(0.42, 0.50, 0.10) * halo) * power;
	ALPHA = 1.0;
}
