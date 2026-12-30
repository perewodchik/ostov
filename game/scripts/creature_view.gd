class_name CreatureView
extends Node3D
# Одно тело на подставке: сетка из рабочего потока и железные стержни, на которых оно держится.

signal changed

var body := Sculptor.new()
var _skin := MeshInstance3D.new()
var _rods: Array[MeshInstance3D] = []


func _init() -> void:
	var clay := ShaderMaterial.new()
	clay.shader = preload("res://shaders/clay.gdshader")
	_skin.material_override = clay
	_skin.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
	add_child(_skin)
	var iron := StandardMaterial3D.new()
	iron.albedo_color = Color(0.12, 0.105, 0.095)
	iron.metallic = 0.75
	iron.roughness = 0.52
	for i in 2:
		var rod := MeshInstance3D.new()
		var c := CylinderMesh.new()
		c.top_radius = 0.012
		c.bottom_radius = 0.012
		c.height = 1.0
		c.radial_segments = 14
		rod.mesh = c
		rod.material_override = iron
		add_child(rod)
		var foot := MeshInstance3D.new()
		var f := CylinderMesh.new()
		f.top_radius = 0.042
		f.bottom_radius = 0.052
		f.height = 0.022
		foot.mesh = f
		foot.material_override = iron
		foot.name = "Foot"
		rod.add_child(foot)
		foot.top_level = true
		_rods.append(rod)


func _process(_dt: float) -> void:
	var a := body.take_mesh()
	if a.is_empty():
		return
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	_skin.mesh = m
	place_rods()
	changed.emit()


## Стержни идут от живота вниз до первого твёрдого: до камня или до песка.
func place_rods() -> void:
	var tops := body.supports()
	var space := get_world_3d().direct_space_state
	for i in 2:
		var top := to_global(tops[i])
		var q := PhysicsRayQueryParameters3D.create(Vector3(top.x, global_position.y + 0.6, top.z), top + Vector3.DOWN * 12.0)
		var hit := space.intersect_ray(q) if space else {}
		var floor_y: float = hit.position.y if hit else global_position.y
		_rods[i].global_position = Vector3(top.x, (top.y + floor_y) * 0.5 - 0.02, top.z)
		_rods[i].scale = Vector3(1, maxf(top.y - floor_y + 0.04, 0.01), 1)
		var foot: Node3D = _rods[i].get_node("Foot")
		foot.global_transform = Transform3D(Basis.IDENTITY, Vector3(top.x, floor_y + 0.006, top.z))
