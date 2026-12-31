class_name LifeHud
extends Control
# Слова берега: две тонкие полоски слева внизу, строка про то, что рядом, и имя зверя, на которого смотришь.
# Пока всё хорошо и рядом никого, экран пустой.

const WIDE := 190.0
const RED := Color(0.80, 0.24, 0.17)

var life: Life
var _keys := KeyStrip.new()
var _veil := ColorRect.new()
var _pain := 0.0
var _bars := 0.0
var _show := [100.0, 100.0]
var _mark := 0.0
var _whom: Beast = null
var _was := []


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE
	var s := Shader.new()
	s.code = "shader_type canvas_item;\nuniform float much = 0.0;\nvoid fragment() {\n\tvec2 p = (UV - 0.5) * vec2(1.7, 1.5);\n\tCOLOR = vec4(0.30, 0.02, 0.015, much * smoothstep(0.42, 1.05, length(p)));\n}"
	_veil.material = ShaderMaterial.new()
	_veil.material.shader = s
	_veil.mouse_filter = MOUSE_FILTER_IGNORE
	add_child(_veil)
	_veil.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_keys.modulate.a = 0.0
	add_child(_keys)


## Меня ударили.
func hurt(power: float) -> void:
	_pain = minf(maxf(_pain, 0.35 + 0.5 * power), 0.9)


func _process(dt: float) -> void:
	visible = life.main.walk.on and life.visible
	if not visible:
		return
	_pain = move_toward(_pain, 0.0, dt * 1.1)
	var low := smoothstep(35.0, 8.0, life.hp()) * (0.30 + 0.06 * sin(Time.get_ticks_msec() * 0.004))
	_veil.material.set_shader_parameter("much", maxf(_pain, low))
	_veil.visible = maxf(_pain, low) > 0.004
	_show = [lerpf(_show[0], life.hp(), 1.0 - exp(-dt * 6.0)), lerpf(_show[1], life.fullness(), 1.0 - exp(-dt * 6.0))]
	_bars = move_toward(_bars, 0.0 if life.hp() >= 99.0 and life.fullness() >= 99.0 else 1.0, dt * 2.0)
	var list := life.hints()
	if list and list != _was:
		_was = list
		_keys.lay(list)
		_keys.size = _keys.custom_minimum_size
	_keys.modulate.a = move_toward(_keys.modulate.a, 1.0 if list else 0.0, dt * 6.0)
	if not list and _keys.modulate.a <= 0.0: _was = []
	# строка клавиш берега внизу: тогда эта встаёт над ней
	var up: float = 110.0 + 70.0 * life.main.hud._keys_shade.modulate.a
	_keys.position = Vector2((size.x - _keys.size.x) * 0.5, size.y - up)
	if life.before: _whom = life.before
	_mark = move_toward(_mark, 1.0 if life.before and life.before == _whom else 0.0, dt * 5.0)
	queue_redraw()


func _draw() -> void:
	if _bars > 0.0:
		var y := size.y - 92.0
		for i in 2:
			var part: float = clampf(_show[i] / 100.0, 0.0, 1.0)
			var c := Look.PAPER if part > 0.3 else Look.OCHRE
			Look.icon(self, ["heart", "leaf"][i], Vector2(48, y), 24, Color(c, 0.85 * _bars))
			var r := Rect2(72, y - 2.5, WIDE, 5)
			Look.bar(self, r.grow(1.5), Color(Look.NIGHT, 0.40 * _bars))
			Look.bar(self, r, Color(Look.PAPER, 0.20 * _bars))
			if part > 0.02: Look.bar(self, Rect2(r.position, Vector2(maxf(WIDE * part, 5.0), 5)), Color(c, 0.92 * _bars))
			y += 30.0
	if _mark > 0.0 and is_instance_valid(_whom): _name(_whom)


## Имя и доверие над зверем: пять точек, а у друга сердце.
func _name(b: Beast) -> void:
	var cam := get_viewport().get_camera_3d()
	var at := b.global_position + Vector3.UP * (b.box().end.y + 0.25)
	if cam == null or cam.is_position_behind(at):
		return
	var p := cam.unproject_position(at)
	# камера рисует в точках окна, а бумага в своих
	p *= size / get_viewport().get_visible_rect().size
	p.y = maxf(p.y, 60.0)
	var kin: Vector2i = b.get_meta("kin")
	var text: String = life.kinds[kin.x].name
	if kin.y: text += ", детёныш"
	var f := Look.font(true)
	var wide := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 21).x
	var a := _mark
	draw_string_outline(f, p - Vector2(wide * 0.5, 14), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 21, 7, Color(Look.NIGHT, 0.55 * a))
	draw_string(f, p - Vector2(wide * 0.5, 14), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 21, Color(Look.PAPER, a))
	var trust := life.trust(b)
	if trust >= Life.FRIEND:
		Look.icon(self, "heart", p, 22, Color(Look.OCHRE, a))
		return
	for i in 5:
		var c := p + Vector2((i - 2) * 13.0, 0)
		var full := clampf(trust / 3.0 - i, 0.0, 1.0)
		draw_circle(c, 4.6, Color(Look.NIGHT, 0.45 * a), true, -1.0, true)
		draw_circle(c, 3.2, Color(Look.PAPER, 0.28 * a), true, -1.0, true)
		if full > 0.0: draw_circle(c, 1.4 + 1.8 * full, Color(Look.OCHRE, a), true, -1.0, true)
