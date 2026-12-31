class_name Things
extends RefCounted
# Еда, кости и гнёзда на берегу. Сетки считает Rust (Props) в стороне от игры, а в видеопамять они ложатся
# по одной за кадр. Узел можно поставить сразу: он пустой, пока его сетка не приехала.

enum { BERRY, FRUIT, SHELL, MEAT, BONE }
## Сколько порций должно остаться, чтобы гроздь ещё висела: полный куст это четыре порции на шесть гроздей.
const HANGS := [0, 2, 1, 3, 1, 2]
## До скольких метров вещь подробная и докуда видна.
const NEAR := {BERRY: 15.0, FRUIT: 7.0, SHELL: 6.0, MEAT: 17.0, BONE: 14.0}
const FAR := {BERRY: 90.0, FRUIT: 50.0, SHELL: 45.0, MEAT: 90.0, BONE: 60.0}
const NEST_NEAR := 13.0
const NEST_FAR := 90.0
const BUSHES := 3

static var _meshes := {} # имя -> [подробная, простая]
static var _order: Array[ArrayMesh] = [] # какую сетку ждём под каким номером
static var _shop: Props
static var _stuff: ShaderMaterial
static var _leafy: ShaderMaterial
## Краска земли: её отдаёт берег, и подстилка гнезда не отличается от песка вокруг.
static var soil: Material


## Краска кустов: её раскачивает ветер и берег (`Shore.bend_too`).
static func leafy() -> ShaderMaterial:
	if _leafy == null:
		_leafy = ShaderMaterial.new()
		_leafy.shader = load("res://shaders/bush.gdshader")
		_leafy.set_shader_parameter("sway", 0.045)
	return _leafy


static func stuff() -> ShaderMaterial:
	if _stuff == null:
		_stuff = ShaderMaterial.new()
		_stuff.shader = load("res://shaders/thing.gdshader")
		_stuff.set_shader_parameter("water", Land.water())
	return _stuff


## Начинает считать всё, что может понадобиться. Сначала то, что видно с первого шага.
static func prepare() -> void:
	if not _meshes.is_empty(): return
	var jobs := []
	var want := func(name_: String, what: String, a := 0, b := 0) -> void:
		_meshes[name_] = [ArrayMesh.new(), ArrayMesh.new()]
		for rough in 2:
			jobs.append([_order.size(), what, a, b, rough == 1])
			_order.append(_meshes[name_][rough])
	for slot in 4: want.call("home%d" % slot, "home", slot)
	for s in BUSHES:
		want.call("bush%d" % s, "bush", s)
		for k in Props.clusters(): want.call("bush%d-%d" % [s, k], "berries", s, k)
	for v in 2:
		want.call("fruit%d" % v, "fruit", v)
		want.call("shell%d" % v, "shell", v)
	for i in Fauna.nests().size(): want.call("nest%d" % i, "nest", i)
	for k in 8: want.call("bone%d" % k, "bone", k)
	want.call("morsel", "morsel")
	want.call("sprig", "sprig")
	for k in 8:
		want.call("meat%d" % k, "carcass", k)
		for i in Props.portions(k): want.call("meat%d-%d" % [k, i], "flesh", k, i)
	_shop = Props.begin(jobs)


## Раз в кадр: кладёт готовое в видеопамять, понемногу. `budget`: сколько мкс на это можно потратить.
static func tend(budget := 700) -> void:
	if _shop == null: return
	var till := Time.get_ticks_usec() + budget
	while Time.get_ticks_usec() < till:
		var got := _shop.take()
		if got.is_empty(): break
		for part: Array in got.slice(1): _order[got[0]].add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, part)
	if _shop.left() == 0:
		_shop = null
		_order.clear()


static func ready() -> bool:
	return _shop == null and not _meshes.is_empty()


## Подробная и простая сетка в одном узле.
static func _pair(on: Node3D, name_: String, near: float, far: float, m: Material, dust: float, box: AABB) -> Node3D:
	var hold := Node3D.new()
	for i in 2:
		var n := MeshInstance3D.new()
		n.mesh = _meshes[name_][i]
		n.material_override = m
		# граница считается от середины коробки, поэтому у всех кусков вещи она одна
		n.custom_aabb = box
		if i == 0: n.visibility_range_end = near
		else:
			n.visibility_range_begin = near
			n.visibility_range_end = far
			n.visibility_range_end_margin = 2.0
		if dust > 0.0: n.set_instance_shader_parameter("dust", dust)
		hold.add_child(n)
	on.add_child(hold)
	return hold


static func _box(wide: float, high: float) -> AABB:
	return AABB(Vector3(-wide, -0.15, -wide), Vector3(wide * 2.0, high + 0.15, wide * 2.0))


## Вещь на земле. `seed_` выбирает, какая из похожих: у всех игроков она одна.
static func make(dish: int, kind: int, seed_ := 0) -> Node3D:
	prepare()
	var root := Node3D.new()
	var near: float = NEAR[dish]
	var far: float = FAR[dish]
	var size := 1.0
	match dish:
		BERRY:
			var name_ := "bush%d" % (seed_ % BUSHES)
			var box := _box(0.8, 1.15)
			_pair(root, name_, near, far, leafy(), 0.0, box)
			for i in Props.clusters():
				_pair(root, "%s-%d" % [name_, i], near, far, leafy(), 0.0, box).set_meta("portion", HANGS[i])
			size = 0.92 + 0.05 * (seed_ / 7 % 4)
		FRUIT, SHELL:
			_pair(root, ("fruit%d" if dish == FRUIT else "shell%d") % (seed_ % 2), near, far, stuff(), 1.0, _box(0.2, 0.25)).set_meta("portion", 0)
			size = 0.86 + 0.08 * (seed_ / 7 % 4)
		MEAT:
			if kind > 7: _pair(root, "morsel", near, far, stuff(), 1.0, _box(0.4, 0.3)).scale = Vector3.ONE * 0.6
			else:
				var box := _box(Fauna.kinds()[kind].reach * 1.9 + 0.6, 1.0)
				_pair(root, "meat%d" % kind, near, far, stuff(), 1.0, box)
				for i in Props.portions(kind):
					_pair(root, "meat%d-%d" % [kind, i], near, far, stuff(), 1.0, box).set_meta("portion", i)
		_: _pair(root, "bone%d" % (kind if kind < 8 else seed_ % 8), near, far, stuff(), 1.0, _box(0.7, 0.6))
	for n: Node3D in root.get_children(): n.scale *= size
	return root


## То же, но в зубах: чистое, без песка.
static func held(dish: int) -> Node3D:
	prepare()
	var root := Node3D.new()
	_pair(root, "sprig" if dish == BERRY else "morsel" if dish >= MEAT else ("fruit0" if dish == FRUIT else "shell0"), 14.0, 40.0, leafy() if dish == BERRY else stuff(), 0.0, _box(0.35, 0.35))
	return root


## Гнездо: прутья и подстилка, которую красит шейдер земли.
static func nest(name_: String, at: Vector3, r: float) -> Node3D:
	prepare()
	var root := Node3D.new()
	root.position = at
	var hold := _pair(root, name_, NEST_NEAR + r * 2.0, NEST_FAR, null, 0.0, _box(r * 2.2 + 0.2, 1.0))
	for n: MeshInstance3D in hold.get_children():
		if n.mesh.get_surface_count(): _dress(n)
		else: n.mesh.changed.connect(_dress.bind(n))
	return root


static func _dress(n: MeshInstance3D) -> void:
	if not is_instance_valid(n) or n.mesh.get_surface_count() < 2: return
	n.set_surface_override_material(0, stuff())
	n.set_surface_override_material(1, soil)

