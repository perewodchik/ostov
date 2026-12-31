class_name Tile
extends Control
# Место живой детали на полке. Само почти ничего не рисует: деталь под ним настоящая, её показывает Shelf.

signal taken(at: Vector2)
signal hovered(on: bool)
## Нажали на закрытую.
signal refused

var title := ""
var off := false
## Ещё не открыта: стоит тенью, а под рукой только вздрагивает.
var locked := false
var _shake := 0.0
## Деталь сейчас в руке: на её месте остаётся точка.
var gone := false
var on := false
## Подпись под образцом краски: ниже его края, иначе пушистый образец её закрывает.
var label := ""
var over := false


func _init(name_: String, side := 168.0) -> void:
	title = name_
	size = Vector2(side, side)
	mouse_default_cursor_shape = CURSOR_POINTING_HAND
	mouse_entered.connect(func() -> void:
		over = true
		hovered.emit(true))
	mouse_exited.connect(func() -> void:
		over = false
		hovered.emit(false))


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT and e.pressed and not off:
		if locked:
			_shake = 1.0
			refused.emit()
		else:
			taken.emit(e.global_position)
		accept_event()


## Насколько деталь сейчас в стороне от своего места.
func sway() -> float:
	return sin(_shake * 26.0) * 9.0 * _shake


func _process(dt: float) -> void:
	_shake = maxf(_shake - dt * 2.6, 0.0)
	queue_redraw()


func _draw() -> void:
	var c := size * 0.5
	if gone:
		draw_circle(c, 5.0, Color(Look.PAPER, 0.35), true, -1.0, true)
	if label:
		var f := Look.font(on)
		var w := f.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL).x
		draw_string(f, Vector2(c.x - w * 0.5, size.y + 14), label, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL, Look.PAPER if on or over else Look.SOFT)
		if on:
			Look.bar(self, Rect2(c.x - w * 0.47, size.y + 21, w * 0.94, 4), Look.OCHRE)
