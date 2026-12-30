class_name CreatureView
extends Node3D
# Один зверь: кожа, шерсть, рога с когтями и глаза из рабочего потока, всё на одном скелете.
# Он живой и на столе: дышит, водит хвостом, моргает и смотрит туда, где интересно.

signal changed

const CUSTOM := Mesh.ARRAY_CUSTOM_RGBA_FLOAT
const FORMAT := (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM2_SHIFT)

var body := Sculptor.new()
## Куда смотрит, в осях зверя. Пока пусто, глядит по сторонам сам.
var gaze: Variant = null
## Его трогают руками: не вертеться.
var calm := false
var hot := -1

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
	_look = _look.lerp(to, 1.0 - exp(-dt * 12.0))
	body.look_at(_look)
	body.idle(dt, calm, _bones)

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
