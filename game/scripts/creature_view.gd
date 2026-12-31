class_name CreatureView
extends Node3D
# Один зверь: кожа, шерсть, рога с когтями и глаза из рабочего потока, всё на одном скелете.
# Он живой и на столе: дышит, водит хвостом, моргает и смотрит туда, где интересно.

signal changed
## Лапа встала на землю: место в мире, поворот, радиус, вид отпечатка, сила, куда бежит.
## Махнул крыльями вниз.
signal flapped(at: Vector3, power: float)
signal stepped(at: Vector3, yaw: float, r: float, kind: int, force: float, way: Vector3)
## Лапа оторвалась от земли: место, радиус, сила, куда бежит.
signal lifted(at: Vector3, r: float, force: float, way: Vector3)
## Приземлился: место, скорость падения, толщина тела, куда бежит.
signal fell(at: Vector3, speed: float, r: float, way: Vector3)

enum { SKIN, HARD, FUR }

## Слой показа: свой скелет и куски сетки. Первый это зверь целиком, второй части, которые сейчас меняют.
class Layer:
	var node := Node3D.new()
	var bones := RenderingServer.skeleton_create()
	var parts: Array[MeshInstance3D] = []
	var coming: Array[Array] = [] # вид, сетка
	var box := AABB()

var body := Sculptor.new()
## Куда смотрит, в осях зверя. Пока пусто, глядит по сторонам сам.
var gaze: Variant = null
## Его трогают руками: не вертеться.
var calm := false
var hot := -1
## Злость, страх и побои от 0 до 1: ведёт Mood, а здесь это видно на лице.
var anger := 0.0
var fear := 0.0
var hurt := 0.0

## Место, где он стоит на столе редактора.
var home := Vector3.ZERO
## Деталь в руке: туловище держится на одной высоте.
var pinned := false
var _pin := NAN
var _sag := 0.0

var _walks := false
var _flaps := 0
var _shades: Array[Decal] = []
var _up := PackedByteArray() # какие лапы сейчас в воздухе
var _way := Vector3.ZERO
var _brisk := 0.0
var _fall := 0.0
var _layers: Array[Layer] = []
var _skeletons: Array[RID] = []
var _furry := false
var _eyes := MultiMeshInstance3D.new()
var _mats := {}
var _look := Vector3(0, 1, 6)
var _wander := Vector3(0, 1, 6)
var _wander_in := 1.0
var _blink_in := 2.0
var _blink := 0.0
var _pop := 9.0
var _much := 0.0


func _init() -> void:
	_make()


## Своё тело: два слоя, краски и глаза. У дикого зверя (`Beast`) всё это общее на вид.
func _make() -> void:
	_layers = [Layer.new(), Layer.new()]
	for l in _layers:
		RenderingServer.skeleton_allocate_data(l.bones, Sculptor.bone_count())
		add_child(l.node)
		_skeletons.append(l.bones)
	for part: String in ["skin", "hard", "fur", "eye"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % part)
		_mats[part] = m
	var ball := SphereMesh.new()
	ball.radius = 1.0
	ball.height = 2.0
	ball.radial_segments = 48
	ball.rings = 24
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.use_custom_data = true
	many.mesh = ball
	_eyes.multimesh = many
	_eyes.material_override = _mats.eye
	_eyes.layers = 2
	add_child(_eyes)


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for s in _skeletons:
			RenderingServer.free_rid(s)


func _process(dt: float) -> void:
	feed(dt)
	_live(dt)


## Один кусок новой сетки за кадр. Пока не пришли все, видно прежнюю.
func feed(dt: float) -> void:
	body.tick(dt)
	var d := body.next_piece()
	if d:
		var l := _layers[d.layer]
		if d.first:
			l.coming.clear()
		if "surface" in d:
			var m := ArrayMesh.new()
			RenderingServer.mesh_add_surface(m.get_rid(), d.surface)
			m.custom_aabb = d.box
			l.coming.append([d.kind, m])
		if d.last:
			l.box = d.box
			_wear(l)
			body.worn(d.layer)
			changed.emit()
	if body.repainted():
		_paint()
	_layers[1].node.visible = body.apart()


func _wear(l: Layer) -> void:
	while l.parts.size() < l.coming.size():
		var n := MeshInstance3D.new()
		n.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		n.layers = 2 # тени под лапами ложатся на землю, а не на него самого
		n.extra_cull_margin = 1.0
		l.node.add_child(n)
		l.parts.append(n)
	var first := true
	for i in l.parts.size():
		var n := l.parts[i]
		if i >= l.coming.size():
			n.mesh = null
			n.set_meta("kind", -1)
			continue
		var kind: int = l.coming[i][0]
		n.mesh = l.coming[i][1]
		RenderingServer.instance_attach_skeleton(n.get_instance(), l.bones)
		n.set_meta("kind", kind)
		n.visible = true
		n.material_override = [_mats.skin, _mats.hard, _mats.fur][kind]
		# тень от части пучков такая же, как от всех
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if kind != FUR or first else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		if kind == FUR:
			first = false
	l.coming.clear()


## Водит взглядом: куда велели, а без дела по сторонам.
func _glance(dt: float) -> void:
	_wander_in -= dt
	if _wander_in <= 0.0:
		_wander_in = randf_range(1.5, 4.0)
		_wander = Vector3(randf_range(-3, 3), randf_range(0.3, 1.8), 4.0)
	var to: Vector3 = gaze if gaze != null else _wander
	_look = _look.lerp(to, 1.0 - exp(-dt * (4.0 if _walks else 12.0)))
	body.look_at(_look)
	body.feel(anger, fear)


func _live(dt: float) -> void:
	_glance(dt)
	_mats.eye.set_shader_parameter("mood", body.mood())
	_mats.hard.set_shader_parameter("bare", body.mood().x)
	if not _walks:
		body.idle(dt, calm, _skeletons)
		_stay(dt)
		_shade(false)

	_blink_in -= dt
	if _blink_in <= 0.0:
		_blink_in = randf_range(2.0, 6.0)
		_blink = 1.0
	_blink = move_toward(_blink, 0.0, dt * 5.5)
	_mats.eye.set_shader_parameter("blink", maxf(sin(_blink * PI), body.drowse()))
	if not _walks:
		_see()

	_pop += dt
	_much = move_toward(_much, 1.0 if hot >= 0 else 0.0, dt * 7.0)
	for part: String in ["skin", "hard", "fur"]:
		_mats[part].set_shader_parameter("pop_age", _pop)
		_mats[part].set_shader_parameter("hot_much", _much)
		if hot >= 0:
			_mats[part].set_shader_parameter("hot", float(body.tag_of(hot)))


## Пока деталь в руке, туловище не уходит из-под мыши. Первая нога подняла бы лежачее тело на всю свою длину,
## мышь оказалась бы мимо, нога отлипла бы, тело упало бы обратно, и так каждый кадр.
## Поэтому тело стоит на месте, пол под ним опускается, а отпустил, и зверь плавно встаёт.
func _stay(dt: float) -> void:
	if not pinned: _pin = NAN
	if not pinned and _sag == 0.0:
		return
	var n := body.nodes()
	var mid: float = n[n.size() / 2].y
	if pinned:
		if is_nan(_pin): _pin = mid + _sag
		_sag = _pin - mid
	else:
		_sag *= exp(-dt * 7.0)
		if absf(_sag) < 0.001: _sag = 0.0
	position.y = home.y + _sag


## Глаза встают на череп. Только после того, как поставлены кости: иначе на рывке они отстают на кадр и висят в воздухе.
func _see() -> void:
	var e := body.eyes(_look)
	if _eyes.multimesh.instance_count != e.size() / 16:
		_eyes.multimesh.instance_count = e.size() / 16
	if e:
		_eyes.multimesh.buffer = e


## Бежит: место, поворот и скорость решает тот, кто его ведёт, а лапы сами находят землю.
func stride(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool) -> void:
	_walks = true
	_sag = 0.0
	position = at
	rotation = Vector3(0, yaw, 0)
	_step(dt, at, yaw, vel, air)
	var flaps := body.flaps()
	if flaps != _flaps:
		_flaps = flaps
		flapped.emit(at + Vector3.UP * body.frame().z * 0.7, clampf(body.measures().z / 260.0, 0.0, 1.0))
	_see()
	_way = Vector3(vel.x, 0, vel.z)
	_brisk = clampf(_way.length() / maxf(body.paces().z, 0.1), 0.0, 1.0)
	_fall = maxf(_fall * 0.9, -vel.y) if air else _fall
	_shade(air)
	if not air:
		if _fall > 1.5:
			fell.emit(at, _fall, body.frame().x, _way)
		_fall = 0.0


## Сидит верхом: место даёт чужая спина, а сам лежит на ней, как на полу, и лапы никуда не шагают.
func sit(dt: float, on: Transform3D, first: bool, back: PackedFloat32Array, big: float) -> void:
	_walks = true
	_sag = 0.0
	global_transform = on
	if first:
		body.set_pose(0.0, 0.0, 1.0, 0.0, 0.0, 0.0)
		body.rouse(Vector3.ZERO, 0.0, Vector3.ZERO)
		for i in 12: body.stride(0.05, Vector3.ZERO, 0.0, Vector3.ZERO, false, _floor(back, big), _skeletons)
	body.stride(dt, Vector3.ZERO, 0.0, Vector3.ZERO, false, _floor(back, big), _skeletons)
	_see()
	for d in _shades: d.visible = false
	_fall = 0.0


## Слез: снова на своих лапах.
func stand_up(at: Vector3, yaw: float) -> void:
	body.set_saddle(-1.0, 0.0)
	body.set_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
	global_transform = Transform3D(Basis(Vector3.UP, yaw), at)
	body.rouse(at, yaw, Vector3.ZERO)


## Чужая спина вместо земли: её высота под каждой точкой тела.
func _floor(back: PackedFloat32Array, big: float) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	var n := body.nodes()
	var mid := 0.0
	for p in n: mid += p.z / n.size()
	for p in body.probes(Vector3.ZERO, 0.0, Vector3.ZERO):
		var k := clampf((p.z - mid) / big * 10.0 + 16.0, 0.0, 31.99)
		out.append(lerpf(back[int(k)], back[int(k) + 1], k - int(k)) * big)
	return out


## Сам шаг: земля под лапами и кости.
func _step(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool) -> void:
	var ground := PackedFloat32Array()
	for p in body.probes(at, yaw, vel):
		ground.append(_ground(p, at.y))
	body.stride(dt, at, yaw, vel, air, ground, _skeletons)


func at_home() -> void:
	_sag = 0.0
	if _walks or position != home:
		_walks = false
		position = home
		rotation = Vector3.ZERO


## Высота земли или камня под точкой. Лапа шагает на полметра, а высокий зверь и выше: на всё, что проходит под брюхом.
func _ground(p: Vector3, near: float) -> float:
	var land := Land.height(p.x, p.z)
	var step := maxf(0.5, body.clear() + 0.1)
	# на склоне далёкая лапа стоит намного выше или ниже середины: это не ступенька
	var far := Vector2(p.x - position.x, p.z - position.z).length()
	var top := maxf(near + step, minf(land + 0.05, near + step + far))
	var q := PhysicsRayQueryParameters3D.create(Vector3(p.x, top, p.z), Vector3(p.x, minf(land, near) - 0.05, p.z), 1 | 4)
	var hit := get_world_3d().direct_space_state.intersect_ray(q)
	return maxf(hit.position.y, land) if hit else clampf(land, near - 0.6 - far, top)


## Что трава должна знать о звере: x, y, z в мире и радиус. Сперва он весь, потом восемь стоп и десять мест туловища.
func footing() -> PackedVector4Array:
	var out := PackedVector4Array()
	out.resize(19)
	var big := maxf(scale.x, 0.01)
	var reach := 0.5
	var s := body.soles()
	for i in mini(s.size() / 7, 8):
		var r := (s[i * 7 + 4] * 1.5 + 0.05) * big
		var at := global_transform * (Vector3(s[i * 7], s[i * 7 + 1] + s[i * 7 + 5], s[i * 7 + 2]) + Basis(Vector3.UP, s[i * 7 + 3]) * Vector3(0, 0, s[i * 7 + 4] * 0.45))
		out[1 + i] = Vector4(at.x, at.y, at.z, r)
		reach = maxf(reach, Vector2(at.x - global_position.x, at.z - global_position.z).length() + r)
	var n := body.nodes()
	var w := body.sections()
	var fluff := 0.04 if _furry else 0.015
	for i in 10:
		var u := i * (n.size() - 1) / 9.0
		var k := mini(int(u), n.size() - 2)
		var p := n[k].lerp(n[k + 1], u - k)
		var q := w[k].lerp(w[k + 1], u - k)
		var at := global_transform * Vector3(p.x, p.y + q.z - q.y - fluff, p.z)
		var r := (q.x + fluff) * 1.12 * big
		out[9 + i] = Vector4(at.x, at.y, at.z, r)
		reach = maxf(reach, Vector2(at.x - global_position.x, at.z - global_position.z).length() + r)
	out[0] = Vector4(global_position.x, global_position.y, global_position.z, reach)
	return out


## Мягкая тень там, где лапа почти касается земли: без неё зверь будто парит.
func _shade(air: bool) -> void:
	var s := body.soles()
	while _shades.size() < s.size() / 7:
		var d := Decal.new()
		d.texture_albedo = _blot()
		d.cull_mask = 1
		d.upper_fade = 0.6
		d.lower_fade = 0.6
		add_child(d)
		_shades.append(d)
	for i in _shades.size():
		var d := _shades[i]
		d.visible = i * 7 < s.size()
		if not d.visible:
			continue
		var p := Vector3(s[i * 7], s[i * 7 + 1], s[i * 7 + 2])
		var r := s[i * 7 + 4] + 0.035
		var lift := s[i * 7 + 5]
		if air:
			var w := global_transform * p
			var y := Land.height(w.x, w.z)
			lift = maxf(w.y - y, 0.0)
			p.y -= lift
		d.position = p + Basis(Vector3.UP, s[i * 7 + 3]) * Vector3(0, 0, r * 0.25)
		d.rotation.y = s[i * 7 + 3]
		if _up.size() <= i:
			_up.append(0)
		if _walks and _up[i] and not air and lift < 0.02:
			stepped.emit(global_transform * p, rotation.y + s[i * 7 + 3], s[i * 7 + 4], int(s[i * 7 + 6]), clampf(_brisk + _fall * 0.14, 0.08, 1.0), _way)
		elif _walks and not _up[i] and (air or lift > 0.03):
			lifted.emit(global_transform * p, s[i * 7 + 4], _brisk, _way)
		_up[i] = int(air or lift > 0.03 or (_up[i] and lift >= 0.02))
		var wide := r * (2.5 + lift * 5.0)
		d.size = Vector3(wide, 0.35, wide * 1.35)
		d.albedo_mix = 0.80 * exp(-lift * 9.0)


static var _spot: GradientTexture2D

static func _blot() -> GradientTexture2D:
	if _spot == null:
		_spot = GradientTexture2D.new()
		_spot.width = 64
		_spot.height = 64
		_spot.fill = GradientTexture2D.FILL_RADIAL
		_spot.fill_from = Vector2(0.5, 0.5)
		_spot.fill_to = Vector2(1.0, 0.5)
		var g := Gradient.new()
		g.offsets = PackedFloat32Array([0.0, 0.45, 1.0])
		g.colors = PackedColorArray([Color(0.02, 0.018, 0.015, 0.95), Color(0.02, 0.018, 0.015, 0.5), Color(0.02, 0.018, 0.015, 0.0)])
		_spot.gradient = g
	return _spot


## Сколько кусков такого вида сейчас показано.
func count(kind: int) -> int:
	return _layers[0].parts.filter(func(n: MeshInstance3D) -> bool: return n.get_meta("kind", -1) == kind).size()


## Зажмурился от удара.
func wince() -> void:
	_blink = 1.0
	_blink_in = randf_range(1.5, 4.0)


## Волна по коже от места, куда прилепили.
func pop(at: Vector3) -> void:
	_pop = 0.0
	for part: String in ["skin", "hard", "fur"]:
		_mats[part].set_shader_parameter("pop_at", at)


func box() -> AABB:
	return _layers[0].box if _layers and _layers[0].parts else AABB(Vector3(-0.5, 0, -1), Vector3(1, 1.5, 2))


func _paint() -> void:
	var h := body.hide()
	for part: String in _mats:
		for key: String in h:
			_mats[part].set_shader_parameter(key, h[key])
	# шерсть уходит сразу, как только её сменили на чешую или кожу
	if _furry != (h.cover == 2) or _furry:
		_furry = h.cover == 2
		for l in _layers:
			for n in l.parts:
				if n.get_meta("kind", -1) == FUR:
					n.visible = _furry
