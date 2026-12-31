class_name Beast
extends CreatureView
# Дикий зверь. Таких на виду до полусотни, а тел всего шестнадцать, поэтому сетки и краски у стаи общие
# (`Breed`), а своё у каждого только кости, глаза, оттенок и место. Ведёт его тот, кто знает, куда он идёт:
# раз в кадр зовёт `drive`. Вблизи он живёт как зверь игрока, подальше сетка проще и земля из карты высот,
# вдали кости двигаются реже, а за спиной камеры стоит, где стоит, и просыпается уже на ходу.

enum { NEAR, MID, FAR, GONE }

## До скольких метров зверь среднего размера виден подробно и до скольких средне: на простой, средней и полной картинке.
const NEAR_TO := [9.0, 11.5, 14.0]
const MID_TO := [26.0, 34.0, 42.0]
const GONE_AT := 160.0
## Сколько зверей разом бывают подробными: остальные ждут, пока кто-нибудь отойдёт.
const CLOSE := [5, 8, 12]
const SHADE_TO := [28.0, 42.0, 60.0]
const TUFTS := [0.45, 0.7, 1.0]
const FLUFF := 0.38 # на сколько своей длины мех поднимает край зверя
const EYES := 70.0 # дальше глаз не видно
const FADE := 0.35 # за сколько секунд одна сетка сменяет другую
const PAD := 0.015 # мех под седоком
const AHEAD := 0.06 # место седока впереди середины, в длинах тела
const LAZY := 0.045 # вдали кости двигаются не чаще, чем раз в столько секунд


## Одно тело на всю стаю: сетки трёх подробностей, пучки меха и краски.
class Breed:
	var proto := Sculptor.new()
	var meshes: Array[ArrayMesh] = [ArrayMesh.new(), ArrayMesh.new(), ArrayMesh.new()]
	var fur: Array[ArrayMesh] = []
	var mats := {}
	var box := AABB()
	var furry := false
	var ready := false ## можно показывать
	var done := false ## приехало всё, и мех тоже
	var _begun := false

	## Краски приходят вместе с телом.
	func _paint() -> void:
		var h := proto.hide()
		furry = h.cover == 2
		for part: String in ["pelt" if furry else "skin", "hard", "fur", "eye"]:
			var m := ShaderMaterial.new()
			m.shader = load("res://shaders/%s.gdshader" % part)
			for key: String in h: m.set_shader_parameter(key, h[key])
			mats["skin" if part == "pelt" else part] = m

	## Забирает один готовый кусок. Правда, если зверя с этого мига можно показать.
	func take(id: int) -> bool:
		if not _begun:
			_begun = true
			proto.breed(Beast._preset(id))
		var d := proto.litter()
		if not d: return false
		if mats.is_empty(): _paint()
		box = d.box
		done = d.last
		var kind: int = d.kind
		var m := ArrayMesh.new() if kind == FUR else meshes[d.level]
		d.surface.material = ([mats.skin, mats.hard, mats.fur][kind] as Material).get_rid()
		RenderingServer.mesh_add_surface(m.get_rid(), d.surface)
		m.custom_aabb = box
		if kind == FUR: fur.append(m)
		# мех приезжает последним, а перед ним уже есть всё остальное
		var was := ready
		ready = ready or done or kind == FUR
		return ready and not was


static var grade := 2
static var _breeds := {} # номер тела -> Breed
static var _queue: Array[int] = []
static var _waiting: Array[Beast] = []
static var _frame := -1
static var _eye := Vector3.ZERO
static var _planes: Array[Plane] = []
static var _dists := PackedFloat32Array()
static var _close := 99.0 # дальше этого подробных уже хватает
static var _shade_mat: ShaderMaterial
static var _ball: SphereMesh
static var _shaders: Array[Shader] = [] # чтобы не читать их с диска посреди бега

var kind := 0
var cub := false
var breed: Breed
## Насколько подробно он сейчас показан.
var level := GONE
var _t := 1.0 # насколько новая сетка сменила прежнюю
var _now := MeshInstance3D.new()
var _was := MeshInstance3D.new()
var _dark := MeshInstance3D.new()
var _tufts: Array[MeshInstance3D] = []
var _dye := Color.WHITE
var _coat := 0.0 # редкий окрас, см. wild.gdshaderinc
var _acc := 0.0
var _asleep := true
var _far := 0.0
var _aim: Variant = null
var _size := 1.0
var _full := 0.0
var _lean := 0.0 # наклон спины под седоком
var _crest := 0.0 # насколько верх спины выше позвоночника
var _wide := 0.2 # её полуширина под седоком
var _back := PackedFloat32Array() # верх спины через каждые 10 см против места седока


## Зверь вида `what` (номер в `life::KINDS`), взрослый или детёныш. Пока тело строится, он невидим; потом придёт `changed`.
static func make(what: int, small: bool) -> Beast:
	var b := Beast.new()
	b.kind = what
	b.cub = small
	var id := what * 2 + int(small)
	_order(id)
	b.breed = _breeds[id]
	if b.breed.ready: b._wake_up()
	else: _waiting.append(b)
	return b


## Построить тела заранее, пока идёт загрузка. Кусок за кадр, поэтому надо звать `tend`, пока зверей ещё нет.
static func prepare() -> void:
	for part: String in ["pelt", "skin", "hard", "fur", "eye", "shade"]: _shaders.append(load("res://shaders/%s.gdshader" % part))
	# сперва те, кто живёт у лагуны, где начинается игра
	for id: int in [0, 1, 6, 12, 14, 2, 13, 15, 8, 4, 10, 9, 5, 3, 7, 11]: _order(id)


## Все ли заказанные тела готовы.
static func settled() -> bool:
	return _queue.is_empty() and _breeds.values().all(func(b: Breed) -> bool: return b.done)


## Забыть все тела: при выходе и в проверках. Звери, которые ещё живы, свои сетки сохранят.
static func forget() -> void:
	_breeds.clear()
	_queue.clear()
	_waiting.clear()


## Виды лежат в `creature::species`: взрослые под номерами 20 + вид, детёныши 40 + вид.
static func _preset(id: int) -> int:
	return (40 if id % 2 else 20) + id / 2


static func _order(id: int) -> void:
	if id in _breeds: return
	_breeds[id] = Breed.new()
	_queue.append(id)


## Раз в кадр: один кусок сетки на видеокарту. `drive` зовёт сам.
static func tend() -> void:
	if _queue:
		var b: Breed = _breeds[_queue[0]]
		if b.take(_queue[0]):
			for w in _waiting.filter(func(w: Variant) -> bool: return is_instance_valid(w) and w.breed == b): w._wake_up()
			_waiting = _waiting.filter(func(w: Variant) -> bool: return is_instance_valid(w) and w.breed != b)
		if b.done: _queue.pop_front()


func _ready() -> void:
	set_process(false) # всё делается в drive


func _make() -> void:
	_skeletons.append(RenderingServer.skeleton_create())
	RenderingServer.skeleton_allocate_data(_skeletons[0], Sculptor.bone_count())
	if _ball == null:
		_ball = SphereMesh.new()
		_ball.radius = 1.0
		_ball.height = 2.0
		_ball.radial_segments = 24
		_ball.rings = 12
		_shade_mat = ShaderMaterial.new()
		_shade_mat.shader = load("res://shaders/shade.gdshader")
	for n: MeshInstance3D in [_now, _was, _dark]: _dress(n)
	_dark.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
	_dark.material_override = _shade_mat
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.use_custom_data = true
	many.mesh = _ball
	_eyes.multimesh = many
	_eyes.layers = 2
	_eyes.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_eyes)
	visible = false
	own(randi() % 256, 8 + randi() % 248)


## Кто он такой. По этим двум числам у всех игроков одно и то же: чуть темнее или светлее, теплее или холоднее соседа.
func own(a: int, b: int) -> void:
	var lum := 0.84 + 0.30 * fposmod(a * 0.618 + b * 0.37, 1.0)
	var warm := 0.16 * (fposmod(a * 0.414 + b * 0.732, 1.0) - 0.5)
	_dye = Color(lum * (1.0 + warm), lum, lum * (1.0 - warm))
	_coat = rare(b)
	_tint(_now, _t)


## Редкий окрас: 1 белый, 2 чёрный, 3 золотой, 0 обычный.
static func rare(b: int) -> int:
	return 1 if b < 3 else 2 if b < 5 else 3 if b < 7 else 0


func _dress(n: MeshInstance3D) -> void:
	n.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
	n.layers = 2
	n.extra_cull_margin = 1.0
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)


func _hang(n: MeshInstance3D, m: Mesh) -> void:
	n.mesh = m
	if m: RenderingServer.instance_attach_skeleton(n.get_instance(), _skeletons[0])


## Тело построено: теперь у него есть форма, походка и сетки.
func _wake_up() -> void:
	body.twin_of(breed.proto)
	body.set_easy(1.0)
	_mats = breed.mats
	_furry = breed.furry
	_eyes.material_override = _mats.eye
	_size = clampf(breed.box.size.length() / 2.2, 0.55, 1.7)
	_hang(_dark, breed.meshes[FAR])
	changed.emit()


func is_ready() -> bool:
	return body.settled() and breed.ready


## Подробный ли он сейчас: только такие мнут траву (`footing`), оставляют следы и слышно, как ступают.
func near() -> bool:
	return level == NEAR


func look_to(world: Vector3) -> void:
	_aim = world


func look_free() -> void:
	_aim = null
	gaze = null


func box() -> AABB:
	return breed.box if breed.ready else super()


func pop(_at: Vector3) -> void:
	pass


## Главное: раз в кадр, куда его поставить, как повернуть и с какой скоростью он идёт.
func drive(dt: float, at: Vector3, yaw: float, vel: Vector3, air := false) -> void:
	var f := Engine.get_process_frames()
	if f != _frame:
		_frame = f
		_begin()
	position = at
	rotation.y = yaw
	if not breed.ready: return
	_far = maxf(_eye.distance_to(at) - 0.5 * _size, 0.0) / _size
	_dists.append(_far)
	var to := _pick(_far)
	if to == GONE:
		if visible:
			visible = false
			_change(GONE)
		_asleep = true
		return
	visible = true
	if to != level: _change(to)
	_acc += dt
	var seen := _seen(at)
	if not seen and level != NEAR:
		_asleep = true
		return
	# того, кто рядом за спиной, не видно, но слышно
	if _acc < LAZY and (not seen or level == FAR and not _asleep): return
	var by := minf(_acc, 0.1)
	_acc = 0.0
	# вдали не в такт: иначе все шагнули бы в один кадр
	if level == FAR: _acc = randf() * 0.012
	if _asleep:
		_asleep = false
		body.rouse(at, yaw, vel)
	if _aim != null: gaze = to_local(_aim)
	_glance(by)
	if level == NEAR:
		stride(by, at, yaw, vel, air)
	else:
		body.stride_wild(by, at, yaw, vel, air, _skeletons)
		if _eyes.visible: _see()
	if seen: _show(by)


## Везёт `rider` верхом: шагает сам и держит его на спине. `up`: насколько седок уже забрался, от 0 до 1, `from`: откуда.
func bear(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool, rider: CreatureView, up := 1.0, from := Transform3D.IDENTITY) -> void:
	drive(dt, at, yaw, vel, air)
	if not breed.ready: return
	var to := saddle(rider, dt)
	if up < 1.0:
		var k := smoothstep(0.0, 1.0, up)
		to = Transform3D(from.basis.slerp(to.basis, k), from.origin.lerp(to.origin, k) + Vector3.UP * 0.5 * sin(PI * up))
	rider.sit(dt, to, not rider.get_meta("sits", false), _back, scale.x)
	rider.set_meta("sits", true)


## Место на спине под серединой седока: между передними и задними лапами, с наклоном самой спины.
func saddle(rider: CreatureView, dt: float) -> Transform3D:
	var n := body.nodes()
	var here := _on_back(n, body.frame().y * AHEAD)
	var fore := _on_back(n, body.frame().y * (AHEAD + 0.2))
	var back := _on_back(n, body.frame().y * (AHEAD - 0.2))
	var to := clampf(atan2(fore.y - back.y, maxf(fore.z - back.z, 0.05)), -0.22, 0.22)
	_lean = to if _back.is_empty() else lerpf(_lean, to, 1.0 - exp(-dt * 8.0))
	if _back.is_empty(): _feel_back(here)
	var r := rider.body.nodes()
	var mid := 0.0
	for p in r: mid += p.z / r.size()
	rider.body.set_saddle(_wide * scale.x, (here.y + _crest) * scale.x)
	var seat := here + Vector3.UP * _crest
	return global_transform.orthonormalized() * Transform3D(Basis(Vector3.RIGHT, -_lean), seat * scale.x + Vector3.UP * PAD) * Transform3D(Basis.IDENTITY, Vector3(0, 0, -mid))


## Ощупывает свою спину: где её верх вдоль хребта и насколько она широка. Один раз, пока стоит ровно.
func _feel_back(here: Vector3) -> void:
	var tops := PackedFloat32Array()
	var lean := tan(_lean)
	for k in 33:
		var z := here.z + (k - 16) * 0.1
		var y := here.y + 1.5
		for i in 28:
			var far: float = body.touch(Vector3(0, y, z)).w
			if far < 0.01 or y < 0.0: break
			y -= far
		tops.append(y if y > 0.0 else -INF)
	_crest = maxf(tops[16] - here.y, 0.05) if tops[16] > 0.0 else 0.2
	var x := 1.5
	for i in 24:
		var far: float = body.touch(Vector3(x, here.y, here.z)).w
		if far < 0.01 or x < 0.05: break
		x -= far
	_wide = clampf(x, 0.05, 1.0)
	# за краем спины лежать не на чем: там всё чуть свисает, а не падает
	_back.resize(33)
	_back[16] = 0.0
	for way: int in [1, -1]:
		for k in range(1, 17):
			var i := 16 + way * k
			var own := tops[i] - here.y - _crest - lean * (i - 16) * 0.1
			_back[i] = clampf(own, _back[i - way] - 0.035, _back[i - way] + 0.05)


## Точка позвоночника на таком расстоянии вперёд от середины.
func _on_back(n: PackedVector3Array, z: float) -> Vector3:
	for i in n.size() - 1:
		if n[i].z >= z and n[i + 1].z < z:
			return n[i].lerp(n[i + 1], inverse_lerp(n[i].z, n[i + 1].z, z))
	return n[n.size() / 2]


## Что общее для всех в этом кадре: где камера, что она видит и докуда хватает подробных.
func _begin() -> void:
	tend()
	var c := get_viewport().get_camera_3d() if is_inside_tree() else null
	if c:
		_eye = c.global_position
		_planes = c.get_frustum()
	_close = 99.0
	if _dists.size() > CLOSE[grade]:
		_dists.sort()
		_close = (_dists[CLOSE[grade] - 1] + _dists[CLOSE[grade]]) * 0.5
	_dists.clear()


## Уходит чуть дальше, чем приходит: на самой границе сетки не мелькают.
func _pick(far: float) -> int:
	var out := 1.06
	var near_to: float = minf(NEAR_TO[grade], _close)
	if far < near_to * (out if level == NEAR else 0.96): return NEAR
	if far < MID_TO[grade] * (out if level <= MID else 0.96): return MID
	return FAR if far * _size < GONE_AT * (1.03 if level != GONE else 1.0) else GONE


func _seen(at: Vector3) -> bool:
	var mid := at + Vector3(0, breed.box.size.y * 0.5, 0)
	var r := breed.box.size.length() * 0.6 + 2.0 # запас на тень и на то, что камера сейчас повернётся
	for p in _planes:
		if p.distance_to(mid) > r: return false
	return true


func _change(to: int) -> void:
	var from := level
	level = to
	if from == NEAR:
		for d in _shades: d.visible = false
		_up.clear()
		_calm_tufts()
	_eyes.visible = to < GONE
	if to == GONE:
		_hang(_now, null)
		_hang(_was, null)
		_t = 1.0
		return
	var n := _was
	_was = _now
	_now = n
	_hang(_now, breed.meshes[to])
	if from == GONE: _hang(_was, null)
	_t = 0.0 if from != GONE else 1.0
	_now.set_instance_shader_parameter("mien", Vector4(0, 0.0 if to == NEAR else FLUFF, 0, _coat))
	_tint(_now, _t)


func _tint(n: MeshInstance3D, much: float) -> void:
	n.set_instance_shader_parameter("dye", Vector4(_dye.r, _dye.g, _dye.b, much))


## Всё, что меняется на вид: смена сеток, мех, веки и тень.
func _show(dt: float) -> void:
	if _t < 1.0:
		_t = minf(_t + dt / FADE, 1.0)
		_tint(_now, _t)
		if _t >= 1.0: _hang(_was, null)
		else: _tint(_was, -_t)
	_dark.visible = _far * _size < SHADE_TO[grade] + 3.0
	_eyes.visible = _far * _size < EYES
	if not _eyes.visible: return
	var m := body.mood()
	_blink_in -= dt
	if _blink_in <= 0.0:
		_blink_in = randf_range(2.0, 6.0)
		_blink = 1.0
	_blink = move_toward(_blink, 0.0, dt * 5.5)
	_eyes.set_instance_shader_parameter("lids", Vector4(maxf(sin(_blink * PI), body.drowse()), m.x, m.y, 0))
	if level == NEAR:
		if _furry: _comb()
		_now.set_instance_shader_parameter("mien", Vector4(m.x, FLUFF * (1.0 - _full), _full, _coat))


## Тает точками: 1 весь, 0 совсем пропал.
func melt(much: float) -> void:
	_calm_tufts()
	_tint(_now, clampf(much, 0.0, 0.999))
	_dark.visible = false
	_eyes.visible = false


## Чем ближе, тем больше кусков меха: каждый кусок это пучки вразброс по всему телу, и растёт он пучок за пучком.
func _comb() -> void:
	var edge: float = minf(NEAR_TO[grade], _close)
	var many: float = breed.fur.size() * TUFTS[grade] * clampf((edge - _far) / (edge * 0.55), 0.0, 1.0) * _t
	_full = many / maxf(breed.fur.size() * TUFTS[grade], 1.0)
	while _tufts.size() < breed.fur.size():
		var n := MeshInstance3D.new()
		_dress(n)
		_tufts.append(n)
	for i in _tufts.size():
		var n := _tufts[i]
		var much := clampf(many - i, 0.0, 1.0)
		if (n.mesh != null) != (much > 0.0): _hang(n, breed.fur[i] if much > 0.0 else null)
		if much > 0.0:
			_tint(n, much)
			n.set_instance_shader_parameter("mien", Vector4(0, 0, 0, _coat))


func _calm_tufts() -> void:
	_full = 0.0
	for n in _tufts: _hang(n, null)


static var _ray := PhysicsRayQueryParameters3D.create(Vector3.ZERO, Vector3.ZERO, 1 | 4)

## Лучи нужны, только там, где под лапой камень. На ровном берегу хватает карты высот, и она вдесятеро дешевле.
func _step(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool) -> void:
	var ground := body.lie(at, yaw, vel)
	var points := PackedVector3Array()
	var space: PhysicsDirectSpaceState3D
	var top := 0.0
	for i in ground.size():
		if ground[i] < 5000.0: continue
		if space == null:
			points = body.probes(at, yaw, vel)
			space = get_world_3d().direct_space_state
			top = at.y + maxf(0.5, body.clear() + 0.1)
		var land := ground[i] - 10000.0
		_ray.from = Vector3(points[i].x, maxf(top, land + 0.05), points[i].z)
		_ray.to = Vector3(points[i].x, land - 0.05, points[i].z)
		var hit := space.intersect_ray(_ray)
		ground[i] = maxf(hit.position.y, land) if hit else land
	body.stride(dt, at, yaw, vel, air, ground, _skeletons)
