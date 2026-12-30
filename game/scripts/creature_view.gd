class_name CreatureView
extends Node3D
# Один зверь: кожа, шерсть, рога с когтями и глаза из рабочего потока, всё на одном скелете.
# Он живой и на столе: дышит, водит хвостом, моргает и смотрит туда, где интересно.

signal changed
## Лапа встала на землю: место в мире, поворот, радиус, вид отпечатка, сила, куда бежит.
signal stepped(at: Vector3, yaw: float, r: float, kind: int, force: float, way: Vector3)

const CUSTOM := Mesh.ARRAY_CUSTOM_RGBA_FLOAT
const FORMAT := (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM2_SHIFT)

var body := Sculptor.new()
## Куда смотрит, в осях зверя. Пока пусто, глядит по сторонам сам.
var gaze: Variant = null
## Его трогают руками: не вертеться.
var calm := false
var hot := -1

## Место, где он стоит на столе редактора.
var home := Vector3.ZERO

var _walks := false
var _shades: Array[Decal] = []
var _up := PackedByteArray() # какие лапы сейчас в воздухе
var _way := Vector3.ZERO
var _brisk := 0.0
var _fall := 0.0
var _bones := Skeleton3D.new()
var _skin := MeshInstance3D.new()
var _hard := MeshInstance3D.new()
var _fur := MeshInstance3D.new()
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
	for i in Sculptor.bone_count():
		_bones.add_bone(str(i))
	add_child(_bones)
	for part: String in ["skin", "hard", "fur", "eye"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % part)
		_mats[part] = m
	_skin.material_override = _mats.skin
	_hard.material_override = _mats.hard
	_fur.material_override = _mats.fur
	for n: MeshInstance3D in [_skin, _hard, _fur]:
		n.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		n.layers = 2 # тени под лапами ложатся на землю, а не на него самого
		n.extra_cull_margin = 1.0
		_bones.add_child(n)
		n.skeleton = NodePath("..")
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


func _mesh(d: Dictionary, part: String, flags := 0) -> ArrayMesh:
	if part not in d:
		return null
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, d[part], [], {}, flags)
	return m


func _process(dt: float) -> void:
	var d := body.take_mesh()
	if not d.is_empty():
		_skin.mesh = _mesh(d, "skin", FORMAT)
		_hard.mesh = _mesh(d, "hard")
		_fur.mesh = _mesh(d, "fur", FORMAT & ~(7 << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT))
		_paint()
		changed.emit()
	elif body.repainted():
		_paint()
	_live(dt)


func _live(dt: float) -> void:
	_wander_in -= dt
	if _wander_in <= 0.0:
		_wander_in = randf_range(1.5, 4.0)
		_wander = Vector3(randf_range(-3, 3), randf_range(0.3, 1.8), 4.0)
	var to: Vector3 = gaze if gaze != null else _wander
	_look = _look.lerp(to, 1.0 - exp(-dt * (4.0 if _walks else 12.0)))
	body.look_at(_look)
	if not _walks:
		body.idle(dt, calm, _bones)
		_shade(false)

	_blink_in -= dt
	if _blink_in <= 0.0:
		_blink_in = randf_range(2.0, 6.0)
		_blink = 1.0
	_blink = move_toward(_blink, 0.0, dt * 5.5)
	_mats.eye.set_shader_parameter("blink", sin(_blink * PI))
	var e := body.eyes(_look)
	if _eyes.multimesh.instance_count != e.size() / 16:
		_eyes.multimesh.instance_count = e.size() / 16
	if e:
		_eyes.multimesh.buffer = e

	_pop += dt
	_much = move_toward(_much, 1.0 if hot >= 0 else 0.0, dt * 7.0)
	for part: String in ["skin", "hard", "fur"]:
		_mats[part].set_shader_parameter("pop_age", _pop)
		_mats[part].set_shader_parameter("hot_much", _much)
		if hot >= 0:
			_mats[part].set_shader_parameter("hot", float(hot + 1))


## Бежит: место, поворот и скорость решает тот, кто его ведёт, а лапы сами находят землю.
func stride(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool) -> void:
	_walks = true
	position = at
	rotation = Vector3(0, yaw, 0)
	var ground := PackedFloat32Array()
	for p in body.probes(at, yaw, vel):
		ground.append(_ground(p, at.y))
	body.stride(dt, at, yaw, vel, air, false, ground, _bones)
	_way = Vector3(vel.x, 0, vel.z)
	_brisk = clampf(_way.length() / maxf(body.paces().z, 0.1), 0.0, 1.0)
	_fall = maxf(_fall * 0.9, -vel.y) if air else _fall
	_shade(air)
	if not air:
		_fall = 0.0


func at_home() -> void:
	if _walks or position != home:
		_walks = false
		position = home
		rotation = Vector3.ZERO


## Высота земли или камня под точкой. Выше чем на полметра лапа не шагнёт.
func _ground(p: Vector3, near: float) -> float:
	var land := Land.height(p.x, p.z)
	var q := PhysicsRayQueryParameters3D.create(Vector3(p.x, near + 0.5, p.z), Vector3(p.x, minf(land, near) - 0.05, p.z), 1 | 4)
	var hit := get_world_3d().direct_space_state.intersect_ray(q)
	return maxf(hit.position.y, land) if hit else clampf(land, near - 0.6, near + 0.5)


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


## Волна по коже от места, куда прилепили.
func pop(at: Vector3) -> void:
	_pop = 0.0
	for part: String in ["skin", "hard", "fur"]:
		_mats[part].set_shader_parameter("pop_at", at)


func box() -> AABB:
	return _skin.mesh.get_aabb() if _skin.mesh else AABB(Vector3(-0.5, 0, -1), Vector3(1, 1.5, 2))


func _paint() -> void:
	var h := body.hide()
	for part: String in _mats:
		for key: String in h:
			_mats[part].set_shader_parameter(key, h[key])
