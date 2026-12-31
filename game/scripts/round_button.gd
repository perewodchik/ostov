class_name RoundButton
extends Control
# Кнопка без плашки: значок, слово или краска. Под мышью светлеет, выбранная тёплая.

signal pressed
signal hovered(on: bool)

var icon := ""
var text := "":
	set(v):
		text = v
		_fit()
var big := true
## Главная кнопка: слово на тёплой заливке.
var solid := false
## Черта под выбранным словом, черта слева у выбранного значка.
var line := ""
var paint: PackedColorArray
var on := false:
	set(v):
		on = v
		queue_redraw()
var disabled := false:
	set(v):
		if v != disabled:
			disabled = v
			mouse_default_cursor_shape = CURSOR_ARROW if v else CURSOR_POINTING_HAND
			queue_redraw()
var glyph := 42.0
var _hover := 0.0
var _down := false
var _over := false


func _init(size_ := 64.0) -> void:
	custom_minimum_size = Vector2(size_, size_)
	size_flags_vertical = SIZE_SHRINK_CENTER
	mouse_default_cursor_shape = CURSOR_POINTING_HAND
	mouse_entered.connect(func() -> void:
		_over = true
		hovered.emit(true))
	mouse_exited.connect(func() -> void:
		_over = false
		hovered.emit(false))


func _fit() -> void:
	var w := Look.font(big).get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.MID if big else Look.SMALL).x
	custom_minimum_size = Vector2(w + (144.0 if solid else 28.0), 72.0 if solid else 60.0)
	queue_redraw()


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		if _down and not e.pressed and not disabled and Rect2(Vector2.ZERO, size).has_point(e.position):
			pressed.emit()
		_down = e.pressed
		accept_event()


func _process(dt: float) -> void:
	var to := 1.0 if _over and not disabled else 0.0
	if not is_equal_approx(_hover, to):
		_hover = move_toward(_hover, to, dt * 8.0)
		queue_redraw()


func _draw() -> void:
	var c := size * 0.5
	var push := 0.95 if _down and _over else 1.0
	var ink := Look.OCHRE if on and not text else Look.FAINT if disabled else Look.PAPER if on else Look.SOFT.lerp(Look.PAPER, _hover)
	if solid:
		Look.bar(self, Rect2(c - size * 0.5 * push, size * push), Look.OCHRE.lerp(Color(1.0, 0.72, 0.45), _hover))
		ink = Look.INK
	if text:
		var f := Look.font(big)
		var s := Look.MID if big else Look.SMALL
		var w := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, s).x
		if not solid:
			draw_string_outline(f, Vector2(c.x - w * 0.5, c.y + (f.get_ascent(s) - f.get_descent(s)) * 0.5), text, HORIZONTAL_ALIGNMENT_LEFT, -1, s, 9, Color(Look.NIGHT, 0.6))
		draw_string(f, Vector2(c.x - w * 0.5, c.y + (f.get_ascent(s) - f.get_descent(s)) * 0.5), text, HORIZONTAL_ALIGNMENT_LEFT, -1, s, ink)
		if on:
			Look.bar(self, Rect2(c.x - w * 0.47, c.y + s * 0.92, w * 0.94, 4), Look.OCHRE)
	if paint.size() == 1:
		var r := minf(size.x, size.y) * 0.5 - 9.0
		if on or _hover > 0.0:
			draw_circle(c, r + 5.5, Color(Look.OCHRE if on else Look.PAPER, 1.0 if on else _hover * 0.8), false, 3.0, true)
		Look.dot(self, c, r * push, paint[0])
	if icon:
		Look.icon(self, icon, c, glyph * (1.0 + 0.06 * _hover) * push, ink)
		if on and line == "left":
			Look.bar(self, Rect2(-20, c.y - 15, 4, 30), Look.OCHRE)
