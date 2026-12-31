class_name Critters
extends Node3D
# Мелкая живность вокруг камеры: птицы, крабы с норками, лягушки, рыбёшка, бабочки, стрекозы, кузнечики, светлячки.
# Только для красоты: у каждого игрока своя, в сеть не идёт и никому не мешает. Кто что делает, решает Rust
# (crates/world/src/critters), сетки строят birds.gd, crabs.gd и bugs.gd, позы складывают шейдеры. По одной MultiMesh на вид.

const Birds := preload("res://scripts/birds.gd")
const Crabs := preload("res://scripts/crabs.gd")
const Bugs := preload("res://scripts/bugs.gd")
enum { GULL, WADER, FINCH, CRAB, BURROW, FROG, FRY, BUTTERFLY, DRAGONFLY, HOPPER, FIREFLY }
## То, что стало слышно, по порядку Say в Rust.
enum { BURST, FLUTTER, CRY, CHIRP, HERON, SCUTTLE, PLOP, HOP, FLICK, STAB }
## У кого есть тень. Насекомым она ни к чему.
const SHADED := [GULL, WADER, FINCH, CRAB, FROG]

var main: Node3D
var life := Fauna.new()
var nodes: Array[MultiMeshInstance3D] = []
## Кого ещё боится живность, кроме игроков: по два вектора на зверя, место и (рост, скорость, 0). Сюда подключаются дикие звери.
var strangers: Callable = func() -> PackedVector3Array: return PackedVector3Array()
var _was := {} # зверь -> где был
var _noise := PackedVector4Array()


func _ready() -> void:
	var meshes: Array[Mesh] = [Birds.build(Birds.GULL), Birds.build(Birds.WADER), Birds.build(Birds.FINCH), Crabs.crab(), Crabs.burrow(), Crabs.frog(), Bugs.fry(), Bugs.butterfly(), Bugs.dragonfly(), Bugs.hopper(), Bugs.spark()]
	(meshes[HOPPER].surface_get_material(0) as ShaderMaterial).set_shader_parameter("hops", 1.0)
	meshes[DRAGONFLY].surface_get_material(0).render_priority = 3 # после воды, иначе она закрасит крылья
	var to: Array[RID] = []
	var many := life.sizes()
	for i in meshes.size():
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_colors = true
		mm.use_custom_data = true
		mm.mesh = meshes[i]
		mm.instance_count = many[i]
		mm.visible_instance_count = 0
		var n := MultiMeshInstance3D.new()
		n.multimesh = mm
		n.custom_aabb = AABB(Vector3.ONE * -500.0, Vector3.ONE * 1000.0)
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if i in SHADED else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(n)
		nodes.append(n)
		to.append(mm.get_rid())
	life.feed(to)
	main.sounds.called.connect(func(what: int) -> void: _shout(main.mine, what))
	main.net.cry_came.connect(func(slot: int, what: int) -> void: _shout(main.views.get(slot), what))
	main.strikes.landed.connect(func(_v: CreatureView, at: Vector3, _way: Vector3, power: float, _what: int) -> void: alarm(at, 8.0 + 8.0 * power))
	main.walk.landed.connect(func(speed: float) -> void:
		if speed > 4.0: alarm(main.walk.position, 9.0))


## Громко рядом: всё живое на `far` метров вокруг разбегается.
func alarm(at: Vector3, far: float) -> void:
	_noise.append(Vector4(at.x, at.y, at.z, far))


func _shout(v: CreatureView, what: int) -> void:
	if v and what in [Sounds.ROAR, Sounds.SNARL, Sounds.PAIN]:
		alarm(v.global_position, 26.0 if what == Sounds.ROAR else 10.0)


## Птица, от которой сейчас слышен голос: ближайшая чайка или мелочь. INF, если рядом никого.
func singer(from: Vector3) -> Vector3:
	var best := life.singer(from, GULL)
	var other := life.singer(from, FINCH)
	return other if other.distance_to(from) < best.distance_to(from) else best


func _process(dt: float) -> void:
	visible = main.shore.visible
	if visible: tick(dt)
	else: _noise.clear()


func tick(dt: float) -> void:
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var beasts := strangers.call() as PackedVector3Array
	for v: CreatureView in main.views.values():
		if not v.visible: continue
		var at := v.global_position
		var pace := minf(at.distance_to(_was.get(v, at)) / maxf(dt, 0.001), 14.0)
		_was[v] = at
		beasts.append(at)
		beasts.append(Vector3(v.body.frame().z, pace, 0))
	if _was.size() > main.views.size(): _was.clear()
	var sky: Weather = main.weather
	life.step(dt, cam.global_position, -cam.global_basis.z, beasts, _noise, Vector3(sky.dark(), sky.rain, [0.45, 0.75, 1.0][main.shore._level]))
	_noise.clear()
	var asks := life.asks()
	if asks: _look_down(asks)
	for e in life.said(): _tell(int(e.w), Vector3(e.x, e.y, e.z), fposmod(e.w, 1.0))


## На простой картинке тени только у птиц покрупнее.
func grade(level: int) -> void:
	for i in [FINCH, CRAB, FROG]:
		nodes[i].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if level > 0 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


## Можно ли там сесть: луч сверху знает и камни, и стволы, и всё твёрдое, что поставят в долине потом.
func _look_down(asks: PackedVector4Array) -> void:
	var space := get_world_3d().direct_space_state
	for a in asks:
		var ray := PhysicsRayQueryParameters3D.create(Vector3(a.x, a.y + 5.0, a.z), Vector3(a.x, a.y - 0.3, a.z), 1 | 4 | Hull.TREE)
		var hit := space.intersect_ray(ray)
		if hit: life.answer(int(a.w), hit.position.y, hit.normal.y > 0.78)
		else: life.answer(int(a.w), a.y, true)


func _tell(what: int, at: Vector3, power: float) -> void:
	main.sounds.critter(what, at, power)
	match what:
		BURST:
			main.shore.traces.burst(at + Vector3.UP * 0.1, Vector3.UP * 0.4, 6, 0.10, Color(0.62, 0.55, 0.44, 0.22))
		PLOP:
			main.shore.traces.splash(at, 0.07, 0.35, Vector3.ZERO)
		STAB:
			main.shore.traces.splash(at, 0.05, 0.16, Vector3.ZERO)
