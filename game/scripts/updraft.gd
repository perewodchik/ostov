class_name Updraft
extends MultiMeshInstance3D
# Восходящие потоки: над нагретым песком тёплый воздух идёт вверх и поднимает того, кто парит на крыльях.
# Видно их по листьям и пыльце, которые кружат столбом. Места у всех игроков одни и те же. Ночью и в дождь потоков нет.

const COUNT := 4
const REACH := 5.0 # радиус столба, м
const HIGH := 27.0
const EACH := 110

var weather: Weather
var spots: Array[Vector3] = []


func _ready() -> void:
	_find()
	var q := QuadMesh.new()
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/updraft.gdshader")
	m.set_shader_parameter("high", HIGH)
	m.set_shader_parameter("reach", REACH)
	q.material = m
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = q
	multimesh.instance_count = COUNT * EACH
	var rng := RandomNumberGenerator.new()
	rng.seed = 3
	for i in multimesh.instance_count:
		multimesh.set_instance_transform(i, Transform3D(Basis.IDENTITY, spots[i / EACH]))
		multimesh.set_instance_custom_data(i, Color(rng.randf(), rng.randf(), rng.randf(), rng.randf()))
	custom_aabb = AABB(Vector3(-70, -5, -70), Vector3(140, 45, 140))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


## Голый песок греется сильнее травы: столбы встают над ним, подальше друг от друга.
func _find() -> void:
	var all := []
	for x in range(-44, 45, 4):
		for z in range(-48, 41, 4):
			var h := Land.height(x, z)
			if h > Land.water() + 0.35 and Vector2(x + 1, z + 4).length() < 46.0 and range(4).all(func(k: int) -> bool: return Land.place(k).distance_to(Vector3(x, h, z)) > 14.0):
				all.append([Land.grass(x, z) + 0.25 * absf(sin(x * 12.9 + z * 78.2)), Vector3(x, h, z)])
	all.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])
	var gap := 26.0
	while spots.size() < COUNT:
		for a: Array in all:
			if spots.size() < COUNT and spots.all(func(s: Vector3) -> bool: return s.distance_to(a[1]) > gap):
				spots.append(a[1])
		gap *= 0.8


func power() -> float:
	return weather.warmth() if weather else 1.0


## Насколько быстро воздух несёт вверх в этом месте, м/с.
func lift(at: Vector3) -> float:
	var best := 0.0
	for s in spots:
		var far := Vector2(at.x - s.x, at.z - s.z).length()
		var up := at.y - s.y
		best = maxf(best, 4.2 * smoothstep(REACH, REACH * 0.45, far) * smoothstep(HIGH, HIGH * 0.75, up))
	return best * power()


func _process(_dt: float) -> void:
	var p := power()
	visible = p > 0.02
	(multimesh.mesh.surface_get_material(0) as ShaderMaterial).set_shader_parameter("power", p)
