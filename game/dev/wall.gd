extends Node
# Набросок «Полки в скале»: все детали настоящие, стоят слева на светлых уступах под солнцем игры.
#   tools/robot.sh wall=папка [take=22 hover=11] [turn=0..1 name=кадр]

const D := 1.2 # до стены от камеры, м
const PX := 2.0 * 0.30573 * D / 1080.0 # метров в точке экрана у стены
const LIP := 30.0
const GROUPS := ["Глаза", "Рты", "Уши", "Рога", "Ноги", "Руки", "Стопы", "Спина", "Хвост"]
## Полки сверху вниз: высота и что на них стоит.
const ROWS := [
	[96.0, [0, 1, 2, 3, 4, 5, 6]],
	[116.0, [7, 8, 9, 10]],
	[116.0, [11, 12, 13, 14]],
	[122.0, [15, 16, 17, 18, 19]],
	[126.0, [20, 21, 22, 23, 24, 46]],
	[158.0, [25, 26, 27, 28, 29, 30]],
	[118.0, [34, 35, 36, 37, 38, 39]],
	[106.0, [31, 32, 33, 43, 44, 45]],
	[104.0, [40, 41, 42]],
]
const RIGHT := 636.0

var main: Node3D
var args := {}
var c: Orbit
var hold := Node3D.new()
var things := {}
var _tag: Label3D
var noise := FastNoiseLite.new()


func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	c = main.camera
	c.set_process(false)
	RenderingServer.render_loop_enabled = false
	var mine: CreatureView = main.mine
	mine.body.preset(int(args.get("who", "0")))
	while not mine.body.settled(): await get_tree().process_frame
	mine.calm = true
	var yaw := -0.22
	mine.rotation.y = yaw - 1.25
	var box: AABB = mine.box()
	c.yaw = yaw; c.pitch = 0.03
	c.dist = float(args.get("dist", "3.75"))
	c.target = mine.position + Vector3(0, box.get_center().y * float(args.get("high", "0.98")), 0)
	c.snap()
	c.h_offset = -float(args.get("aside", "0.44"))
	c.attributes.dof_blur_near_enabled = false
	c.force_update_transform()
	var sun: DirectionalLight3D = main.shore._sun
	sun.directional_shadow_split_1 = 0.03
	sun.directional_shadow_split_2 = 0.12
	sun.directional_shadow_split_3 = 0.40
	sun.shadow_normal_bias = 0.6
	main.shore._env.ssao_radius = 0.16
	main.shore._env.ssao_intensity = 2.4
	main.shore._motes.visible = false
	main.add_child(hold)
	hold.global_transform = c.global_transform.translated_local(Vector3(c.h_offset, c.v_offset, 0))
	_wall()
	await _things()
	var sum := 0
	for look: int in things: sum += things[look].v.body.part_weight()
	print("кадр: треугольников в деталях на полках ", sum, " на ", things.size(), " деталей")
	for shot: String in args.get("poses", "rest,carry").split(","):
		await _shot(shot)
	get_tree().quit()


## Точка на стене по точке экрана 1920 на 1080. `out`: насколько ближе к камере.
func _at(x: float, y: float, out := 0.0) -> Vector3:
	# чем ближе, тем меньше метров в точке
	var k := (D - out) / D
	return Vector3((x - 960.0) * PX * k, (540.0 - y) * PX * k, -(D - out))


func _wall() -> void:
	noise.frequency = 9.0
	noise.fractal_octaves = 4
	# профиль снизу вверх: выступ полки, её верх, ниша до следующей
	var prof: Array[Vector2] = [] # y экрана, вылет
	var y := 1130.0
	var tops: Array[float] = []
	var t := 6.0
	for r: Array in ROWS:
		t += r[0]
		tops.append(t - LIP)
	for i in range(tops.size() - 1, -1, -1):
		var top := tops[i]
		_line(prof, Vector2(y, 0.012), 10.0)
		_line(prof, Vector2(top + LIP + 3.0, 0.0), 10.0)
		_line(prof, Vector2(top + LIP - 2.0, 0.046), 6.0)
		_line(prof, Vector2(top + 5.0, 0.052), 5.0)
		_line(prof, Vector2(top, 0.047), 3.0)
		_line(prof, Vector2(top - 3.0, 0.0), 1.0, 14)
		y = top - 12.0
	_line(prof, Vector2(-60.0, 0.004), 10.0)
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var W := 230
	for j in prof.size():
		for i in W + 1:
			var u := i / float(W)
			var q := prof[j]
			# правый край неровный и заворачивает назад
			var edge := RIGHT + 14.0 + noise.get_noise_2d(q.x * 0.00035, 3.0) * 60.0 + noise.get_noise_2d(q.x * 0.0011, 9.0) * 14.0
			var x := lerpf(-60.0, edge, minf(u / 0.90, 1.0))
			var back := maxf(u - 0.90, 0.0) / 0.10
			var out := q.y * (1.0 - smoothstep(0.76, 0.90, u) * 0.80) - back * back * 0.30
			x += 26.0 * sin(minf(back, 0.5) * PI)
			var p := _at(x, q.x, out)
			var n := (noise.get_noise_3dv(p * 2.2) * 0.0060 + noise.get_noise_3dv(p * 11.0 + Vector3.ONE) * 0.0012) * (1.0 - smoothstep(0.80, 0.92, u))
			# ниши тёмные, края и выступы светлые: на тёмном видно всё, на светлом читаются подписи
			var deep := (1.0 - smoothstep(0.020, 0.040, q.y)) * (1.0 - smoothstep(0.845, 0.865, u + noise.get_noise_2d(q.x * 0.0008, 5.0) * 0.012)) * smoothstep(0.0, 14.0, q.x + 40.0)
			st.set_color(Color.WHITE.lerp(Color(0.115, 0.085, 0.070), deep))
			st.add_vertex(p + Vector3(0, n * 0.35, n))
	for j in prof.size() - 1:
		for i in W:
			var a := j * (W + 1) + i
			for k in [a, a + W + 1, a + 1, a + 1, a + W + 1, a + W + 2]: st.add_index(k)
	st.generate_normals()
	var m := MeshInstance3D.new()
	m.mesh = st.commit()
	var stone: ShaderMaterial = main.shore._material("rock")
	stone.set_shader_parameter("water", -9.0)
	stone.set_shader_parameter("fine", 3.2)
	stone.set_shader_parameter("stone", Color(0.50, 0.41, 0.31))
	stone.set_shader_parameter("pale", Color(0.72, 0.64, 0.52))
	stone.set_shader_parameter("moss", Color(0.62, 0.55, 0.40))
	stone.set_shader_parameter("lichen", Color(0.80, 0.72, 0.58))
	m.material_override = stone
	hold.add_child(m)


func _line(prof: Array[Vector2], to: Vector2, step: float, least := 1) -> void:
	if prof.is_empty():
		prof.append(to)
		return
	var from := prof[-1]
	var n := maxi(ceili(absf(to.x - from.x) / step), least)
	n = maxi(n, ceili(absf(to.y - from.y) / 0.006))
	for i in n: prof.append(from.lerp(to, (i + 1.0) / n))


func _label(text: String, x: float, y: float) -> Label3D:
	var f := FontFile.new()
	f.load_dynamic_font("/mnt/project-files/ostov/ui-fonts/Commissioner.ttf")
	var v := FontVariation.new()
	v.base_font = f
	v.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): 750}
	var l := Label3D.new()
	l.text = text
	l.font = v
	l.font_size = 96
	l.outline_size = 0
	l.pixel_size = PX * 29.0 / 96.0
	l.modulate = Color(0.10, 0.055, 0.03)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	l.position = _at(x, y + LIP * 0.46, 0.060)
	l.no_depth_test = true
	hold.add_child(l)
	return l


const WAY := {0: Vector3(1.0, 0.10, 0.30), 1: Vector3(0.95, 0.16, 0.80), 2: Vector3(0.75, 0.15, 0.85), 3: Vector3(0.9, 0.12, 0.8),
	4: Vector3(1.0, 0.12, 0.45), 5: Vector3(0.8, 0.2, 0.8), 6: Vector3(0.9, 0.35, 0.75), 7: Vector3(1.0, 0.30, 0.35), 8: Vector3(1.0, 0.3, -0.35)}


func _things() -> void:
	# все строятся сразу, а расставляем по мере готовности
	for r: Array in ROWS:
		for look: int in r[1]:
			var v := CreatureView.new()
			v.gaze = Vector3(0.6, 0.6, 6)
			v.calm = true
			main.add_child(v)
			v.body.sample(look)
			for w: Array in [["back", Color(0.36, 0.84, 0.78)], ["belly", Color(0.98, 0.95, 0.86)], ["accent", Color(1.0, 0.60, 0.26)], ["mark", Color(0.10, 0.40, 0.42)]]: v.body.dye(w[0], 0, w[1])
			if Sculptor.design_group(look) == 6:
				# стопа крупно, нога при ней короткая
				v.body.thicken(0, 1, 1.5)
				v.body.thicken(0, 2, 1.9)
			things[look] = v
	var t := 6.0
	for r: Array in ROWS:
		var looks: Array = r[1]
		var top: float = t + r[0] - LIP
		var cell := (RIGHT - 50.0) / looks.size()
		var was := -1
		for i in looks.size():
			var look: int = looks[i]
			var g := Sculptor.design_group(look)
			var x := 30.0 + cell * (i + 0.5)
			if g != was and look != 11:
				_label(GROUPS[g], 30.0 + cell * i + 6.0, top)
			was = g
			await _thing(look, x, top, cell * 0.92, r[0] - LIP - 5.0)
		t += r[0]


func _thing(look: int, x: float, top: float, wide: float, high: float) -> void:
	var v: CreatureView = things[look]
	while not v.body.settled(): await get_tree().process_frame
	v._blink_in = 1000.0
	v._walks = true
	v.set_process(false)
	v._live(0.0)
	for d in v._shades: d.visible = false
	var g := Sculptor.design_group(look)
	var h := v.body.handles(0, false)
	for part: String in ["skin", "hard", "fur"]:
		v._mats[part].set_shader_parameter("only", 1.0)
		v._mats[part].set_shader_parameter("crop", Vector4(h.at.x, h.at.y, h.at.z, {0: h.wide * 0.53, 1: h.reach * (0.36 if look > 11 else 0.0), 2: 0.0, 3: h.reach * 0.14, 7: 0.0, 8: h.reach * 0.12}.get(g, 0.0)))
	v._mats["hard"].set_shader_parameter("light", 1.0)
	var way: Vector3 = (WAY[g] as Vector3).normalized()
	if look == 43: way = Vector3(0.25, 1.0, 0.45).normalized()
	var side := Vector3.UP.cross(way).normalized()
	var up := way.cross(side)
	var b := v.body
	var w := b.reach_to(side) + b.reach_to(-side)
	var tall := b.reach_to(up) + b.reach_to(-up)
	var deep := b.reach_to(way) + b.reach_to(-way)
	var k := minf(wide / w, high / tall) * PX * 0.93
	k = minf(k, 0.050 / deep * 3.4)
	var mid := side * (b.reach_to(side) - b.reach_to(-side)) * 0.5 - up * b.reach_to(-up) + way * (b.reach_to(way) - b.reach_to(-way)) * 0.5
	var foot := _at(x, top + 2.0, 0.026)
	things[look] = { v = v, axes = Basis(side, up, way), mid = mid, k = k, foot = foot, tall = tall }
	_stand(look)


## Ставит деталь на полку. `turn`: повёрнута вокруг себя, `lift`: приподнята, `grow`: ближе к глазу.
func _stand(look: int, turn := 0.0, lift := 0.0, grow := 1.0) -> void:
	var t: Dictionary = things[look]
	var b := Basis(Vector3.UP, turn) * (t.axes as Basis).inverse()
	var k: float = t.k * grow
	var foot: Vector3 = t.foot + Vector3(0, lift, lift * 1.2)
	t.v.global_transform = hold.global_transform * Transform3D(b.scaled(Vector3.ONE * k), foot - b * t.mid * k)


func _shot(which: String) -> void:
	var take := int(args.get("take", "22"))
	var hover := int(args.get("hover", "8"))
	var mine: CreatureView = main.mine
	mine.gaze = Vector3(1.0, 1.1, 5)
	if which == "rest":
		_stand(hover, 0.75, 0.008, 1.12)
		_tag = _label(Look.part_name(hover), 236.0, 6.0 + ROWS[0][0] + ROWS[1][0] - LIP)
		print("кадр навёл ", c.unproject_position(things[hover].v.global_transform * (things[hover].mid + things[hover].axes.y * things[hover].tall * 0.4)) * 1920.0 / get_viewport().get_visible_rect().size.x)
	else:
		_stand(hover)
		_tag.visible = false
		# та же вещь в руке, того размера, какой станет на голове
		var t: Dictionary = things[take]
		var head: Vector3 = mine.global_transform * (mine.body.nodes()[0] + Vector3(0, 0.25, 0.20))
		var scale_ := 0.155 / (t.tall as float)
		var b := c.global_basis * Basis(Vector3.UP, 0.2) * (t.axes as Basis).inverse()
		t.v.global_transform = Transform3D(b.scaled(Vector3.ONE * scale_), head - b * t.mid * scale_)
		print("кадр рука ", c.unproject_position(head + c.global_basis.y * 0.03) * 1920.0 / get_viewport().get_visible_rect().size.x)
		mine.gaze = mine.global_transform.affine_inverse() * head
	if DisplayServer.get_name() == "headless": return
	RenderingServer.render_loop_enabled = true
	for i in int(args.get("frames", "12")): await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/wall_%s.png" % [args.wall, which])
	print("кадр ", which)
