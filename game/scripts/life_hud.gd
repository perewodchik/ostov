class_name LifeHud
extends Control
# Слова берега: две тонкие полоски слева внизу, строка про то, что рядом, и имя зверя, на которого смотришь.
# Пока всё хорошо и рядом никого, экран пустой.

const WIDE := 190.0
## Имена и короткие слова над зверями: на телефоне они втрое меньше.
const BOLD := 32
const RED := Color(0.80, 0.24, 0.17)

## Знак и клавиша, которой на него отвечают.
const SIGNS := [["1", "песня"], ["2", "поклон"], ["3", "прыжок"]]

var life: Life
var _night := ColorRect.new()
var _sore := {} # номер зверя -> [здоровье, сколько ещё показывать]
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
	_keys.plate = true
	add_child(_keys)
	_night.color = Color(0.015, 0.02, 0.03, 0.0)
	_night.mouse_filter = MOUSE_FILTER_IGNORE
	add_child(_night)
	_night.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)


## Меня ударили.
func hurt(power: float) -> void:
	_pain = minf(maxf(_pain, 0.35 + 0.5 * power), 0.9)


func _process(dt: float) -> void:
	visible = life.main.walk.on and life.visible and not life.main.birth.busy
	if not visible:
		return
	_pain = move_toward(_pain, 0.0, dt * 1.1)
	var low := smoothstep(35.0, 8.0, life.hp()) * (0.30 + 0.06 * sin(Time.get_ticks_msec() * 0.004))
	_veil.material.set_shader_parameter("much", maxf(_pain, low))
	_veil.visible = maxf(_pain, low) > 0.004
	# без сил: сперва видно, как он упал, потом темнеет
	_night.color.a = smoothstep(1.6, 3.6, life.faint)
	_watch(dt)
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
		var y := size.y - 104.0
		Look.plate(self, Rect2(26, y - 22, WIDE + 66, 74), 0.75 * _bars)
		for i in 2:
			var part: float = clampf(_show[i] / 100.0, 0.0, 1.0)
			var c := Look.PAPER if part > 0.3 else Look.OCHRE
			Look.icon(self, ["heart", "leaf"][i], Vector2(48, y), 24, Color(c, 0.85 * _bars))
			var r := Rect2(72, y - 2.5, WIDE, 5)
			Look.bar(self, r.grow(1.5), Color(Look.NIGHT, 0.40 * _bars))
			Look.bar(self, r, Color(Look.PAPER, 0.20 * _bars))
			if part > 0.02: Look.bar(self, Rect2(r.position, Vector2(maxf(WIDE * part, 5.0), 5)), Color(c, 0.92 * _bars))
			y += 30.0
	if _mark > 0.0 and is_instance_valid(_whom): _name(_whom, _mark)
	for id: int in life.pulses:
		var b: Beast = life.beasts.get(id)
		if b and (b != _whom or _mark <= 0.0): _name(b, minf(life.pulses[id] * 2.0, 1.0))
	_guide()
	for id: int in life.beasts:
		var b: Beast = life.beasts[id]
		if not b.is_ready() or not b.visible: continue
		var at: Variant = null
		if id in _sore or id in life.asks or life.act_of(b) in [Life.THREAT, Life.LOST]: at = _over(b)
		if at == null: continue
		if id in _sore: _wound(at, b, _sore[id])
		if life.act_of(b) == Life.THREAT and life.eye_of(b) == life.main.net.slot: _warn(at)
		elif id in life.asks: _ask(at, life.asks[id])
		elif life.act_of(b) == Life.LOST and (b != _whom or _mark <= 0.0): _text(at, "потерялся", BOLD, Color(Look.PAPER, 0.88 + 0.12 * sin(Time.get_ticks_msec() * 0.004)))


## Кого ранили, у того какое-то время видно, сколько в нём осталось сил.
func _watch(dt: float) -> void:
	for id: int in life.beasts:
		var hp := life.health(life.beasts[id])
		var s: Array = _sore.get(id, [])
		if s.is_empty():
			if hp < 97.0 and hp > 0.0 and life.beasts[id].position.distance_to(life.main.walk.position) < 18.0 and life.act_of(life.beasts[id]) in [Life.FIGHT, Life.FLEE, Life.THREAT, Life.DOWN]: _sore[id] = [100.0, 5.0]
			continue
		if absf(s[0] - hp) > 1.5: s[1] = 5.0
		s[0] = lerpf(s[0], hp, 1.0 - exp(-dt * 7.0))
		s[1] -= dt
	for id: int in _sore.keys():
		if _sore[id][1] <= 0.0 or id not in life.beasts: _sore.erase(id)


## Где на бумаге место над головой зверя. Пусто, если он за спиной или далеко.
func _over(b: Beast) -> Variant:
	var cam := get_viewport().get_camera_3d()
	var at := b.global_position + Vector3.UP * (b.box().end.y + 0.25)
	if cam == null or cam.is_position_behind(at) or cam.global_position.distance_to(at) > 26.0: return null
	var p := cam.unproject_position(at) * (size / get_viewport().get_visible_rect().size)
	# над именем ещё встанет знак, а под верхней строкой, пока она видна, всё чуть ниже
	var top := 282.0 if life.led >= 0 else 184.0 if life.main.hud._said_left > 0.0 else 98.0
	return Vector2(clampf(p.x, 90.0, size.x - 90.0), maxf(p.y, top))


func _text(p: Vector2, text: String, s: int, c: Color, plate := 1.0) -> void:
	var f := Look.font(true)
	var wide := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, s).x
	var at := p - Vector2(wide * 0.5, 0)
	if plate > 0.0: Look.plate(self, Rect2(at + Vector2(-14, -s * 0.72 - 11), Vector2(wide + 28, s * 0.72 + 22)), plate * c.a)
	draw_string(f, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, s, c)


## Тонкая полоска сил под именем раненого.
func _wound(p: Vector2, b: Beast, s: Array) -> void:
	var a := clampf(s[1], 0.0, 1.0)
	var wide := 64.0
	var r := Rect2(p + Vector2(-wide * 0.5, 26), Vector2(wide, 5))
	Look.bar(self, r.grow(3.0), Color(Look.NIGHT, Look.PLATE * a))
	if s[0] > 2.0: Look.bar(self, Rect2(r.position, Vector2(maxf(wide * s[0] / 100.0, 4.0), 4)), Color(RED if s[0] < 40.0 else Look.OCHRE, 0.95 * a))


## Куда вести детёныша: стрелка вверху экрана и сколько осталось.
func _guide() -> void:
	if life.led < 0: return
	var cam := get_viewport().get_camera_3d()
	var to: Vector3 = life.led_to - life.main.walk.position
	to.y = 0.0
	var ahead := -cam.global_basis.z
	var turn := Vector2(ahead.x, ahead.z).angle_to(Vector2(to.x, to.z))
	var c := Vector2(size.x * 0.5, 162.0)
	var fore := Vector2(sin(turn), -cos(turn))
	var side := fore.orthogonal()
	draw_circle(c, 36.0, Color(Look.NIGHT, Look.PLATE), true, -1.0, true)
	draw_arc(c, 35.0, 0.0, TAU, 48, Color(Look.PAPER, 0.35), 2.0, true)
	draw_colored_polygon(PackedVector2Array([c + fore * 22.0, c - fore * 13.0 + side * 13.0, c - fore * 6.0, c - fore * 13.0 - side * 13.0]), Look.OCHRE)
	_text(c + Vector2(0, 80), "домой %d м" % roundi(to.length()), BOLD, Look.PAPER)


## Рычит на меня: ещё можно отойти.
func _warn(p: Vector2) -> void:
	_text(p - Vector2(0, 74), "не подходи", BOLD, Color(1.0, 0.58, 0.44, 0.88 + 0.12 * sin(Time.get_ticks_msec() * 0.009)))


## Показал знак и ждёт такого же: клавиша, слово и сколько ещё ждёт.
func _ask(p: Vector2, ask: Dictionary) -> void:
	var a := minf(minf(ask.left * 2.0, (5.0 - ask.left) * 5.0), 1.0)
	var s: Array = SIGNS[ask.sign]
	var f := Look.font(true)
	var word: float = f.get_string_size(s[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 28).x
	var all := 40.0 + 12.0 + word
	var o := p + Vector2(-all * 0.5, -124)
	Look.bar(self, Rect2(o - Vector2(9, 7), Vector2(all + 24, 56)), Color(Look.NIGHT, Look.PLATE * a))
	var cap := StyleBoxFlat.new()
	cap.bg_color = Color(Look.PAPER, 0.95 * a)
	cap.set_corner_radius_all(9)
	draw_style_box(cap, Rect2(o, Vector2(40, 40)))
	var w := f.get_string_size(s[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 28).x
	draw_string(f, o + Vector2(20.0 - w * 0.5, 30), s[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 28, Color(Look.NIGHT, a))
	draw_string(f, o + Vector2(52, 30), s[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 28, Color(Look.PAPER, a))
	Look.bar(self, Rect2(o + Vector2(4, 44), Vector2(maxf((all - 2.0) * ask.left / 5.0, 3.0), 2.5)), Color(Look.OCHRE, 0.9 * a))


## Имя и доверие над зверем: пять точек, а у друга сердце.
func _name(b: Beast, a: float) -> void:
	var over: Variant = _over(b)
	if over == null: return
	var p: Vector2 = over
	var kin: Vector2i = b.get_meta("kin")
	var text: String = life.kinds[kin.x].name
	if kin.y: text += ", детёныш"
	elif life.is_friend(b): text = life.name_of(b)
	var rare := Beast.rare(b.get_meta("own", Vector2i(0, 99)).y)
	if rare and not life.is_friend(b): text = "%s %s" % [Life.COATS[rare], text]
	var wide := maxf(Look.font(true).get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, BOLD).x, 72.0)
	Look.plate(self, Rect2(p + Vector2(-wide * 0.5 - 16, -54), Vector2(wide + 32, 74)), a)
	_text(p - Vector2(0, 19), text, BOLD, Color(Look.PAPER, a), 0.0)
	var trust := life.trust(b)
	# доверие изменилось: точки на миг вырастают
	var beat: float = life.pulses.get(life.id_of(b), 0.0)
	var big := 1.0 + 0.55 * absf(sin(beat * PI / 0.8)) * minf(beat, 1.0)
	if trust >= Life.FRIEND:
		Look.icon(self, "heart", p, 22 * big, Color(Look.OCHRE, a))
		return
	for i in 5:
		var c := p + Vector2((i - 2) * 14.0 * (0.6 + 0.4 * big), 0)
		var full := clampf(trust / 3.0 - i, 0.0, 1.0)
		draw_circle(c, 4.2 * big, Color(Look.PAPER, 0.34 * a), true, -1.0, true)
		if full > 0.0: draw_circle(c, (1.8 + 2.4 * full) * big, Color(Look.OCHRE, a), true, -1.0, true)
