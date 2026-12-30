class_name Stage
extends Node3D
# Студия, где лепят: размытый берег вокруг, мягкий свет слева сверху, тёплая и холодная кромки сзади.
# Настоящий берег в это время не рисуется, поэтому в редакторе видеокарте гораздо легче, чем на бегу.

const COOL := Color(0.70, 0.80, 0.95)

var env := Environment.new()
var sky: ShaderMaterial
var _lights := Node3D.new()
var _floors: Array[MeshInstance3D] = []


func _init() -> void:
	sky = new_sky()
	var s := Sky.new()
	s.sky_material = sky
	s.process_mode = Sky.PROCESS_MODE_QUALITY
	s.radiance_size = Sky.RADIANCE_SIZE_128
	studio(env, s)
	env.background_mode = Environment.BG_SKY
	lit(_lights, 2)
	add_child(_lights)
	visible = false


static func new_sky() -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/stage_sky.gdshader")
	m.set_shader_parameter("shore", load("res://stage/shore.png"))
	return m


## Воздух студии: общий для зверя и для деталей на полке.
static func studio(e: Environment, s: Sky) -> void:
	e.sky = s
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = COOL
	e.ambient_light_energy = 0.50
	e.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	e.tonemap_mode = Environment.TONE_MAPPER_ACES
	e.tonemap_white = 6.0
	e.ssao_enabled = true
	e.ssao_radius = 0.25
	e.ssao_intensity = 1.6


## Три источника. `only`: слой, который освещают кромочные, чтобы они не забеливали пол.
static func lit(on: Node, only := 0xfffff) -> void:
	on.add_child(_light(Vector3(-0.62, 0.62, 0.75), Color(1.0, 0.95, 0.88), 2.1, 3.0, true, 0xfffff))
	on.add_child(_light(Vector3(0.75, 0.40, -0.85), Color(1.0, 0.86, 0.68), 2.0, 0.0, false, only))
	on.add_child(_light(Vector3(-0.85, 0.25, -0.70), Color(0.62, 0.80, 1.0), 1.5, 0.0, false, only))


static func _light(dir: Vector3, color: Color, energy: float, wide: float, shadow: bool, only: int) -> DirectionalLight3D:
	var l := DirectionalLight3D.new()
	l.look_at_from_position(dir, Vector3.ZERO)
	l.light_color = color
	l.light_energy = energy
	l.light_angular_distance = wide
	l.light_cull_mask = only
	l.shadow_enabled = shadow
	l.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	l.directional_shadow_max_distance = 18.0
	l.shadow_bias = 0.03
	l.shadow_normal_bias = 0.8
	return l


## Каждый кадр: свет поворачивается вслед за взглядом, под каждым, кто лепит рядом, своё пятно пола.
func follow(yaw: float, who: Array[CreatureView]) -> void:
	_lights.rotation.y = yaw
	while _floors.size() < who.size():
		var f := MeshInstance3D.new()
		var p := PlaneMesh.new()
		p.size = Vector2(16, 16)
		f.mesh = p
		f.material_override = ShaderMaterial.new()
		f.material_override.shader = load("res://shaders/stage_floor.gdshader")
		add_child(f)
		_floors.append(f)
	for i in _floors.size():
		_floors[i].visible = i < who.size()
		if _floors[i].visible:
			_floors[i].position = who[i].position
			_floors[i].material_override.set_shader_parameter("wide", clampf(who[i].box().size.length() * 0.40, 0.5, 3.0))
