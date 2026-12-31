shader_type spatial;
render_mode cull_disabled;
// Тень дикого зверя бросает простая сетка. Она чуть худее настоящей, чтобы не затенять её саму.
void vertex() {
	VERTEX -= NORMAL * 0.005;
}
