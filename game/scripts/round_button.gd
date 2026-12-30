class_name RoundButton
extends Control
# Круглая кнопка: значок карандашом, картинка или мазок краски. Подрастает под мышью.

signal pressed
signal hovered(on: bool)

var icon := ""
var picture: Texture2D
var zoom := 1.0
## Мазки краски: один цвет или спина, живот, яркое и узор.
var paint: PackedColorArray
var on := false:
	set(v):
		on = v
		queue_redraw()
var disabled := false
var tip := ""
var flat := false
var _hover := 0.0
var _down := false
var _over := false


func _init(size_ := 52.0) -> void:
	custom_minimum_size = Vector2(size_, size_)
	size_flags_vertical = SIZE_SHRINK_CENTER
	mouse_entered.connect(func() -> void:
		_over = true
		hovered.emit(true))
	mouse_exited.connect(func() -> void:
		_over = false
		hovered.emit(false))


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		if _down and not e.pressed and not disabled and Rect2(Vector2.ZERO, size).has_point(e.position):
			pressed.emit()
		_down = e.pressed
		accept_event()


func _process(dt: float) -> void:
	var to := (0.4 if _down else 1.0) if _over and not disabled else 0.0
	if not is_equal_approx(_hover, to):
		_hover = move_toward(_hover, to, dt * 8.0)
		queue_redraw()


func _draw() -> void:
	var c := size * 0.5
	var r := minf(size.x, size.y) * 0.5 - 4.0 + 3.0 * _hover
	var dim := 0.35 if disabled else 1.0
	if not flat:
		draw_circle(c + Vector2(0, 3), r + 1.5, Color(0.10, 0.08, 0.05, 0.22 * dim), true, -1.0, true)
	var bg := Look.PAPER if not flat else Color(Look.WELL, 0.75)
	draw_circle(c, r, Color(bg.lerp(Look.OCHRE, 0.18 * _hover), (0.95 if not flat else bg.a) * (0.6 + 0.4 * dim)), true, -1.0, true)
	if paint.size() == 1:
		draw_circle(c, r * 0.80, paint[0], true, -1.0, true)
		draw_circle(c + Vector2(-0.26, -0.30) * r, r * 0.17, Color(1, 1, 1, 0.35), true, -1.0, true)
	elif paint.size() >= 4:
		_orb(c, r * 0.84)
	if picture:
		var s := Vector2.ONE * r * 2.0 * zoom * (1.0 + 0.08 * _hover)
		draw_texture_rect(picture, Rect2(c - s * 0.5, s), false, Color(1, 1, 1, dim))
	if icon:
		Look.icon(self, icon, c, r * 1.12, Color(Look.INK, 0.85 * dim))
	if on:
		draw_arc(c, r + 1.0, 0, TAU, 64, Look.OCHRE, 3.0, true)


## Маленький зверёк из четырёх красок: спина сверху, живот снизу, полосы и яркий бок.
func _orb(c: Vector2, r: float) -> void:
	draw_circle(c, r, paint[0], true, -1.0, true)
	var low := PackedVector2Array()
	for i in 25:
		var a := lerpf(0.10 * PI, 0.90 * PI, i / 24.0)
		low.append(c + Vector2(cos(a), sin(a)) * r)
	draw_colored_polygon(low, paint[1])
	for i in 3:
		var x := (i - 1) * 0.46
		var top := -sqrt(1.0 - x * x) * 0.97
		draw_line(c + Vector2(x, top) * r, c + Vector2(x * 0.9 - 0.06, top + 0.55) * r, paint[3], r * 0.17, true)
	draw_circle(c + Vector2(0.50, 0.12) * r, r * 0.23, paint[2], true, -1.0, true)
	draw_circle(c + Vector2(-0.34, -0.42) * r, r * 0.12, Color(1, 1, 1, 0.35), true, -1.0, true)
