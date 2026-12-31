class_name Shelf
extends Control
# Полка с живыми деталями: каждая это настоящая часть зверя в его же красках и в студийном свете.
# Рисуется только когда что-то поменялось: открыли ящик, навели мышь, перекрасили зверя.

const UNIT := 100.0 # столько точек экрана в метре полки
## Как сидит каждая группа, чтобы все смотрели на три четверти, к зверю.
## Где ровно отрезать деталь от тела, в долях её длины: стебель, клювы, хобот, висячее ухо.
const HEAD := {4: 0.26, 12: 0.05, 13: 0.05, 14: 0.12, 18: 0.44, 45: 0.32, 61: 0.40, 62: 0.17}
const WAY := {0: Vector3(0.95, 0.10, 0.42), 1: Vector3(0.80, 0.12, 0.62), 2: Vector3(0.70, 0.35, 0.75), 3: Vector3(0.75, 0.30, 0.75),
	4: Vector3(1.0, 0.12, 0.45), 5: Vector3(0.8, 0.2, 0.8), 6: Vector3(0.9, 0.35, 0.75), 7: Vector3(1.0, 0.30, 0.35), 8: Vector3(1.0, 0.3, -0.35), 9: Vector3(1.0, 0.30, 0.35)}
## Образцы красок лежат на той же полке: 100 + узор, 110 + покров, 120 + набор красок.
const PATTERN := 100
const COVER := 110
const SET := 120

## Закрытые детали стоят тенью: та же живая деталь, залитая ночью, с тонким светлым краем.
const VEIL := "shader_type canvas_item;
render_mode blend_premul_alpha;
uniform vec4 shut[4];
uniform int many = 0;
varying vec2 at;
void vertex() { at = VERTEX; }
void fragment() {
	for (int i = 0; i < many; i++) {
		vec2 d = abs(at - shut[i].xy) - shut[i].zw;
		if (max(d.x, d.y) < 0.0) {
			float a = COLOR.a;
			float least = a;
			for (int k = 0; k < 8; k++) {
				float w = float(k) * 0.7854;
				least = min(least, texture(TEXTURE, UV + vec2(cos(w), sin(w)) * TEXTURE_PIXEL_SIZE * 2.2).a);
			}
			COLOR.rgb = mix(vec3(0.030, 0.042, 0.050), vec3(0.42, 0.44, 0.44), clamp(a - least, 0.0, 1.0)) * a;
		}
	}
}"

class Item:
	var id := 0
	var view: CreatureView
	var ready := false
	var axes := Basis()
	var mid := Vector3.ZERO
	var wide := 1.0
	var lift := 0.0 # наведена
	var come := 0.0 # выехала
	var tile: Tile
	var box := 146.0

var body: Sculptor
## Кого сейчас строить можно: пока лепят, полка не отбирает процессор.
var busy := false
var _items := {}
var _shown: Array[Item] = []
var _queue: Array[int] = []
var _port := SubViewport.new()
var _eye := Camera3D.new()
var _hand := SubViewport.new()
var _hand_eye := Camera3D.new()
var _held: Item
var _held_px := 100.0
var _hide := {}
var _dirty := 3
var _dim := 0.0
var _shut: Array[Vector4] = []
var _hot: Item


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE
	for v: SubViewport in [_port, _hand]:
		v.transparent_bg = true
		# обрез деталей делает шейдер, и сглаживание краёв его не видит: рисуем вдвое крупнее
		v.msaa_3d = Viewport.MSAA_2X
		v.scaling_3d_scale = 2.0
		v.render_target_update_mode = SubViewport.UPDATE_DISABLED
		add_child(v)
	_port.world_3d = World3D.new()
	_hand.world_3d = _port.world_3d
	var e := Environment.new()
	var s := Sky.new()
	s.sky_material = Stage.new_sky()
	s.radiance_size = Sky.RADIANCE_SIZE_64
	Stage.studio(e, s)
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0, 0, 0, 0)
	e.ambient_light_energy = 0.85
	var w := WorldEnvironment.new()
	w.environment = e
	_port.add_child(w)
	Stage.lit(_port)
	for c: Camera3D in [_eye, _hand_eye]:
		c.projection = Camera3D.PROJECTION_ORTHOGONAL
		c.near = 1.0
		c.far = 90.0
	_eye.position.z = 40.0
	_port.add_child(_eye)
	_hand_eye.position = Vector3(0, 200, 40)
	_hand.add_child(_hand_eye)
	_eye.current = true
	_hand_eye.current = true
	_hand.size = Vector2i(8, 8)
	var veil := Shader.new()
	veil.code = VEIL
	material = ShaderMaterial.new()
	material.shader = veil
	resized.connect(_fit)
	_fit()


func _fit() -> void:
	var k := _sharp()
	_port.size = Vector2i((size * k).max(Vector2(8, 8)))
	_eye.size = maxf(size.y, 8.0) / UNIT
	_dirty = 3


## Сколько настоящих точек экрана в одной точке раскладки.
func _sharp() -> float:
	return clampf(get_viewport().get_screen_transform().get_scale().y, 0.5, 3.0) if is_inside_tree() else 1.0


## Раскладывает детали по местам `tiles` (id -> Tile).
func lay(tiles: Dictionary, box := 146.0) -> void:
	for it in _shown:
		if it != _held:
			it.view.visible = false
		it.tile = null
	_shown.clear()
	_hot = null
	_dim = 0.0
	_queue.clear()
	for id: int in tiles:
		var it: Item = _items.get(id)
		if it == null:
			it = _start(id)
		it.tile = tiles[id]
		it.box = box
		it.lift = 0.0
		it.come = -0.12 * _shown.size() if it.ready else 0.0
		_shown.append(it)
	_dirty = 3


## Заранее, пока руки свободны, строит то, что ещё не открывали.
func later(ids: Array) -> void:
	for id: int in ids:
		if id not in _items and id not in _queue:
			_queue.append(id)


func _start(id: int) -> Item:
	var it := Item.new()
	it.id = id
	it.view = CreatureView.new()
	it.view.set_process(false)
	it.view.calm = true
	it.view.visible = false
	it.view.gaze = Vector3(0.6, 0.6, 6)
	_port.add_child(it.view)
	it.view.body.sample(id if id < PATTERN else -1)
	_dress(it)
	_items[id] = it
	return it


## Цвета самого зверя, но поднятые: тёмное на тёмном не пропадёт.
static func lift(c: Color) -> Color:
	return c.lerp(Color(1, 1, 1), clampf(0.58 - c.get_luminance(), 0.0, 0.46) * 0.9)


func _dress(it: Item) -> void:
	var h := body.hide()
	var b := it.view.body
	b.dye("cover", 0, Color.BLACK)
	if it.id >= SET:
		var four := Sculptor.palettes().slice((it.id - SET) * 4, (it.id - SET) * 4 + 4)
		b.dye("pattern", 1, Color.BLACK)
		for i in 4:
			b.dye(["back", "belly", "accent", "mark"][i], 0, four[i])
		return
	b.dye("pattern", it.id - PATTERN if it.id in range(PATTERN, COVER) else 0, Color.BLACK)
	if it.id >= COVER:
		b.dye("cover", it.id - COVER, Color.BLACK)
	for w: String in ["back", "belly", "accent", "mark"]:
		b.dye(w, 0, lift(h[w]) if it.id < PATTERN or w != "mark" else h[w])


## Деталь достроилась: как её повернуть и какого она размера.
func _pose(it: Item) -> void:
	var v := it.view
	var b := v.body
	v._blink_in = 1000.0
	v._walks = false
	v._live(0.0)
	v._walks = true
	for d in v._shades: d.visible = false
	var way := Vector3(0.72, 0.38, 0.72).normalized()
	if it.id >= PATTERN:
		var side := Vector3.UP.cross(way).normalized()
		var up := way.cross(side)
		it.axes = Basis(side, up, way)
		it.wide = maxf(b.span_to(side) + b.span_to(-side), b.span_to(up) + b.span_to(-up))
		it.mid = side * (b.span_to(side) - b.span_to(-side)) * 0.5 + up * (b.span_to(up) - b.span_to(-up)) * 0.5
		# комок маленький, поэтому и рисунок на нём мельче, чем на звере
		for part: String in ["skin", "fur"]:
			v._mats[part].set_shader_parameter("scale", 0.10)
			v._mats[part].set_shader_parameter("contrast", 1.0)
		return
	var look := it.id
	var g := Sculptor.design_group(look)
	var h := b.handles(0, false)
	for part: String in ["skin", "hard", "fur"]:
		var m: ShaderMaterial = v._mats[part]
		m.set_shader_parameter("only", 1.0)
		m.set_shader_parameter("whole", g in [0, 3] and look != 4)
		m.set_shader_parameter("light", 0.55)
		m.set_shader_parameter("root", 0.13 if g == 3 else 0.0)
		m.set_shader_parameter("crop", Vector4(h.at.x, h.at.y, h.at.z, {0: h.wide * 0.50 if look != 4 else 0.0, 1: h.reach * (0.36 if look in [12, 13, 14, 62] else 0.0)}.get(g, 0.0)))
	# у лап, хвостов и стебля обрез ровный: плоскость сразу за тем местом, где они выходят из тела
	var j: PackedVector3Array = h.joints
	var trim := Vector4(0, 0, 0, -1)
	if g == 6:
		# стопа и кисть лежат на полке сами, без ноги: только щиколотка, ровно отрезанная
		var down := (j[2] - j[1]).normalized()
		trim = Vector4(down.x, down.y, down.z, (j[2] - down * h.reach * 0.75).dot(down))
	elif j:
		# режем поперёк самой лапы: кисть и большой палец заходят за плоскость плеча
		var along := (j[1] - j[0]).normalized()
		if g == 5: along = (along + (j[3] - j[0]).normalized()).normalized()
		trim = Vector4(along.x, along.y, along.z, (j[0] + along * h.wide * (1.0 if g == 5 else 0.8 if look == 64 else 1.6)).dot(along))
	elif look in [52, 55, 56, 57, 67]:
		pass # перья и волосы шейдер рисует сами, без комочка под ними
	elif g in [1, 2, 8] or look == 4:
		var root: Vector3 = h.at + h.axis * h.reach * (HEAD.get(look, {1: 0.16, 2: 0.30, 8: 0.24}.get(g, 0.2)) as float)
		trim = Vector4(h.axis.x, h.axis.y, h.axis.z, root.dot(h.axis))
	for part: String in ["skin", "hard", "fur"]:
		v._mats[part].set_shader_parameter("trim", trim)
	# срез виден торцом, а не дырой
	var cap: ShaderMaterial = v._mats.skin.next_pass
	if cap == null:
		cap = ShaderMaterial.new()
		cap.shader = preload("res://shaders/cap.gdshader")
		v._mats.skin.next_pass = cap
	for key: String in ["only", "whole", "crop"]:
		cap.set_shader_parameter(key, v._mats.skin.get_shader_parameter(key))
	cap.set_shader_parameter("trim", trim)
	cap.set_shader_parameter("back", lift(body.hide().back))
	way = (WAY[g] as Vector3).normalized()
	if look == 4: way = Vector3(0.62, 0.10, 0.80).normalized()
	if look in [55, 56, 58, 59, 60]: way = Vector3(0.45, 1.0, 0.25).normalized()
	if look == 67: way = Vector3(0.35, 0.20, 0.95).normalized()
	if look in [62, 68]: way = Vector3(0.75, 0.85, 0.55).normalized()
	if look == 43: way = Vector3(0.25, 1.0, 0.45).normalized()
	var side := Vector3.UP.cross(way).normalized()
	var up := way.cross(side)
	it.axes = Basis(side, up, way)
	var far := func(to: Vector3) -> float: return b.reach_to(to, trim)
	it.wide = maxf(far.call(side) + far.call(-side), far.call(up) + far.call(-up))
	it.mid = side * (far.call(side) - far.call(-side)) * 0.5 + up * (far.call(up) - far.call(-up)) * 0.5 + way * (far.call(way) - far.call(-way)) * 0.5
	if g == 0 and look != 4:
		# у глаза видно только шар с веками: по нему и размер
		it.mid = h.at
		it.wide = h.wide * 1.16


func _place(it: Item, at: Vector3, px: float, turn: float) -> void:
	var k := maxf(px, 0.5) / maxf(it.wide, 0.001) / UNIT
	var b := Basis(Vector3.RIGHT, 0.10) * Basis(Vector3.UP, turn) * it.axes.inverse()
	it.view.global_transform = Transform3D(b.scaled(Vector3.ONE * k), at - b * it.mid * k)


# --- в руке

## Деталь снята с полки. `px`: какого она размера на звере, в точках экрана.
func take(id: int) -> void:
	_held = _items.get(id)
	if _held:
		if _held.tile: _held.tile.gone = true
		_held_px = _held.box * 1.12
		_dirty = 3


func held() -> bool:
	return _held != null and _held.ready


## Размер детали в метрах, как она вырастает на звере сама.
func held_size() -> float:
	return _held.wide if held() else 0.2


## Каждый кадр, пока деталь в руке и ещё не на звере.
func carry(px: float, turn: float) -> void:
	if not held():
		return
	_held_px = lerpf(_held_px, px, 1.0 - exp(-get_process_delta_time() * 9.0))
	var room := _held_px * 1.6
	var side := ceili(room * _sharp() / 32.0) * 32
	if _hand.size.x != side:
		_hand.size = Vector2i(side, side)
	_hand_eye.size = side / _sharp() / UNIT
	_place(_held, Vector3(0, 200, 0), _held_px, turn)
	_hand.render_target_update_mode = SubViewport.UPDATE_ONCE


func hand_picture() -> Texture2D:
	return _hand.get_texture()


## Сторона картинки в руке, в точках раскладки.
func hand_side() -> float:
	return _hand.size.x / _sharp()


func give_back() -> void:
	if _held:
		if _held.tile: _held.tile.gone = false
		else: _held.view.visible = false
		_held.come = 0.0
		_held = null
		_dirty = 3


# --- каждый кадр

func _process(dt: float) -> void:
	if body == null or not is_visible_in_tree():
		return
	var h := body.hide()
	h.erase("body_length")
	if h != _hide:
		_hide = h
		for it: Item in _items.values():
			_dress(it)
			if it.ready:
				it.view.feed(dt)
				if it.id >= PATTERN: _pose(it)
		_dirty = 2
	# строится по одной за раз сверх тех, что открыты
	var waits := 0
	for it: Item in _items.values():
		if not it.ready:
			waits += 1
			it.view.feed(dt)
			if it.view.body.settled():
				_pose(it)
				it.ready = true
				_dirty = 3
	if waits == 0 and _queue and not busy:
		_start(_queue.pop_front())
	_hot = null
	var shut: Array[Vector4] = []
	for it in _shown:
		if it == _held:
			continue
		if it.tile and it.tile.locked and shut.size() < 4:
			var mid := it.tile.position + it.tile.size * 0.5 + (it.tile.get_parent() as Control).position - position
			# деталь бывает шире своей клетки: наружу тени просторно, а к соседке только до середины между ними
			shut.append(Vector4(mid.x + (17.0 if mid.x > size.x * 0.5 else -17.0), mid.y, 108.0, it.tile.size.y * 0.60))
			if it.tile._shake > 0.0: _dirty = maxi(_dirty, 2)
		var over: bool = it.tile and it.tile.over and not busy and not it.tile.off
		if over:
			_hot = it
		var was := Vector2(it.lift, it.come)
		it.lift = move_toward(it.lift, 1.0 if over else 0.0, dt * 6.0)
		it.come = move_toward(it.come, 1.0 if it.ready else 0.0, dt * 6.0)
		if was != Vector2(it.lift, it.come):
			_dirty = maxi(_dirty, 1)
	if shut != _shut:
		_shut = shut
		material.set_shader_parameter("many", shut.size())
		if shut: material.set_shader_parameter("shut", shut + ([Vector4(), Vector4(), Vector4()] as Array[Vector4]).slice(0, 4 - shut.size()))
	var dim := 1.0 if _hot else 0.0
	if not is_equal_approx(_dim, dim):
		_dim = move_toward(_dim, dim, dt * 6.0)
		queue_redraw()
	if _dirty > 0:
		_dirty -= 1
		for it in _shown:
			if it == _held:
				continue
			it.view.visible = it.ready and it.come > 0.0
			if it.view.visible:
				var c := it.tile.position + it.tile.size * 0.5 + (it.tile.get_parent() as Control).position - position
				var e := ease(it.lift, 0.4)
				_place(it, Vector3(c.x + it.tile.sway() - size.x * 0.5, size.y * 0.5 - c.y, 0) / UNIT, it.box * ease(it.come, 0.35) * (1.0 + 0.18 * e), -0.30 * e)
		_port.render_target_update_mode = SubViewport.UPDATE_ONCE
		queue_redraw()


func _draw() -> void:
	var t := _port.get_texture()
	var m := 1.0 - 0.24 * _dim
	draw_texture_rect(t, Rect2(Vector2.ZERO, size), false, Color(m, m, m, m))
	if _dim > 0.0 and _hot and _hot.tile:
		# наведённая ярче остальных: её кусок картинки кладётся ещё раз поверх
		var r := Rect2(_hot.tile.position + (_hot.tile.get_parent() as Control).position - position, _hot.tile.size).grow(8)
		r = r.intersection(Rect2(Vector2.ZERO, size))
		var k := Vector2(t.get_size()) / size
		draw_texture_rect_region(t, r, Rect2(r.position * k, r.size * k), Color(_dim, _dim, _dim, _dim))
