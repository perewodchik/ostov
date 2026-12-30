class_name CreatureView
extends Node3D
# Один зверь: кожа, шерсть, рога с когтями и глаза из рабочего потока.

signal changed

const CUSTOM := Mesh.ARRAY_CUSTOM_RGBA_FLOAT
const FORMAT := (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT) | (CUSTOM << Mesh.ARRAY_FORMAT_CUSTOM2_SHIFT)

var body := Sculptor.new()
var _skin := MeshInstance3D.new()
var _hard := MeshInstance3D.new()
var _fur := MeshInstance3D.new()
var _eyes: Array[MeshInstance3D] = []
var _mats := {}


func _init() -> void:
	for part: String in ["skin", "hard", "fur", "eye"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % part)
		_mats[part] = m
	_skin.material_override = _mats.skin
	_hard.material_override = _mats.hard
	_fur.material_override = _mats.fur
	for n: Node3D in [_skin, _hard, _fur]:
		n.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		add_child(n)
	var ball := SphereMesh.new()
	ball.radius = 1.0
	ball.height = 2.0
	ball.radial_segments = 48
	ball.rings = 24
	for i in 2:
		var e := MeshInstance3D.new()
		e.mesh = ball
		e.material_override = _mats.eye
		add_child(e)
		_eyes.append(e)


func _mesh(d: Dictionary, part: String, flags := 0) -> ArrayMesh:
	if part not in d:
		return null
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, d[part], [], {}, flags)
	return m


func _process(_dt: float) -> void:
	var d := body.take_mesh()
	if d.is_empty():
		return
	_skin.mesh = _mesh(d, "skin", FORMAT)
	_hard.mesh = _mesh(d, "hard")
	# пока тянут, шерсть не пересаживается: прежняя прячется до точной сетки
	_fur.mesh = _mesh(d, "fur", FORMAT & ~(7 << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT))
	for i in 2:
		_eyes[i].transform = d.eyes[i]
	var h := body.hide()
	for part: String in _mats:
		for key: String in h:
			_mats[part].set_shader_parameter(key, h[key])
	changed.emit()
