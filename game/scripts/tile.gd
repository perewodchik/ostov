class_name Tile
extends Control
# Клетка лотка с объёмной картинкой. Картинку берут мышью и несут на зверя.

signal taken(at: Vector2)
signal hovered(on: bool)

var picture: Texture2D
var title := ""
var off := false
## Её сейчас держат в руке: в клетке остаётся тень.
var gone := false
var on := false
var _hover := 0.0
var _over := false


func _init(p: Texture2D, name_: String, side := 112.0) -> void:
	picture = p
	title = name_
	custom_minimum_size = Vector2(side, side)
	mouse_entered.connect(func() -> void:
		_over = true
		hovered.emit(true))
	mouse_exited.connect(func() -> void:
		_over = false
		hovered.emit(false))


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT and e.pressed and not off:
		taken.emit(e.global_position)
		accept_event()


func _process(dt: float) -> void:
	_hover = move_toward(_hover, 1.0 if _over and not off else 0.0, dt * 7.0)
	queue_redraw()


func _draw() -> void:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(Look.WELL.lerp(Look.PAPER, 0.35 * _hover), 0.85)
	box.set_corner_radius_all(20)
	box.corner_detail = 10
	box.border_color = Look.OCHRE if on else Color(Look.INK, 0.06 + 0.10 * _hover)
	box.set_border_width_all(3 if on else 1)
	draw_style_box(box, Rect2(Vector2.ZERO, size))
	if picture == null:
		return
	var e := ease(_hover, 0.4)
	var s := size * (0.90 + 0.16 * e)
	var c := size * 0.5 + Vector2(0, -7.0 * e)
	# тень остаётся на дне клетки, а сама вещь приподнимается
	draw_texture_rect(picture, Rect2(c - s * 0.5 + Vector2(3, 6 + 9 * e), s), false, Color(0.12, 0.08, 0.03, 0.16))
	draw_set_transform(c, 0.05 * sin(e * PI) - 0.03 * e)
	draw_texture_rect(picture, Rect2(-s * 0.5, s), false, Color(1, 1, 1, 0.22 if gone else 0.4 if off else 1.0))
	draw_set_transform(Vector2.ZERO)
