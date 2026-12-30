extends Node
# Набросок редактора без плашек: берег уходит в размытие, зверь и детали висят в студийном свете.
#   tools/robot.sh studio=папка plate=1                          снять берег без зверя
#   tools/robot.sh studio=папка look=dark|light poses=rest,carry,paint

const W := 1920.0
const H := 1080.0
const YAW := 0.05

var main: Node3D
var args := {}
var dark := true
var ink := Color.WHITE
var soft := Color.WHITE
var hue := Color(1.0, 0.56, 0.22)
var icons := {}
var font_big: FontVariation
var font_small: FontVariation
var page: Control
var beast: CreatureView
var stage: SubViewport
var shelf: SubViewport
## Та деталь, что под мышью или в руке, лежит отдельным слоем: остальные рядом с ней чуть гаснут.
var near: SubViewport
var tint := {}


func _ready() -> void:
	get_tree().root.content_scale_size = Vector2i(int(W), int(H))
	RenderingServer.render_loop_enabled = false
	if "plate" in args:
		await _plate()
		get_tree().quit()
		return
	dark = args.get("look", "dark") == "dark"
	ink = Color(0.965, 0.955, 0.93) if dark else Color(0.10, 0.12, 0.14)
	soft = Color(ink, 0.74)
	hue = Color(1.0, 0.60, 0.27) if dark else Color(0.86, 0.32, 0.06)
	icons = JSON.parse_string(FileAccess.get_file_as_string("/tmp/ui/icons.json"))
	font_big = _font(620)
	font_small = _font(500)
	main.set_process(false)
	main.hud.visible = false
	main.shore.visible = false
	main.mine.visible = false
	get_tree().root.disable_3d = true
	for pose: String in args.get("poses", "rest").split(","):
		await _pose(pose)
	get_tree().quit()


func _font(weight: int) -> FontVariation:
	var f := FontFile.new()
	f.load_dynamic_font("/mnt/project-files/ostov/ui-fonts/Onest.ttf")
	var v := FontVariation.new()
	v.base_font = f
	v.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): weight}
	return v


## Камера студии и берега одна: зверь стоит на том же песке.
func _aim(c: Camera3D, at: Vector3) -> void:
	c.fov = 24
	c.near = 0.05
	c.far = 1200
	var b := Basis(Vector3.UP, YAW) * Basis(Vector3.RIGHT, -0.045)
	c.global_transform = Transform3D(b, at + Vector3(0, 0.76, 0) + b.z * float(args.get("dist", "5.5")))
	c.h_offset = float(args.get("aside", "-0.40"))
	c.v_offset = float(args.get("down", "0.0"))


func _plate() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.mine.visible = false
	main.camera.set_process(false)
	main.camera.attributes = null
	main.shore._motes.visible = false
	_aim(main.camera, main.mine.position)
	RenderingServer.render_loop_enabled = true
	for i in 10: await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(args.studio + "/plate.png")
	print("кадр берег")


func _env(ambient: float) -> WorldEnvironment:
	var e := Environment.new()
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0, 0, 0, 0)
	e.sky = main.shore._env.sky
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color(0.70, 0.80, 0.95) if dark else Color(0.92, 0.94, 1.0)
	e.ambient_light_energy = ambient
	e.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	e.tonemap_mode = Environment.TONE_MAPPER_ACES
	e.tonemap_white = 6.0
	e.tonemap_exposure = 1.0
	e.ssao_enabled = true
	e.ssao_radius = 0.25
	e.ssao_intensity = 1.6
	var w := WorldEnvironment.new()
	w.environment = e
	return w


func _light(dir: Vector3, color: Color, energy: float, wide: float, shadow := false) -> DirectionalLight3D:
	var l := DirectionalLight3D.new()
	l.look_at_from_position(dir, Vector3.ZERO)
	l.light_color = color
	l.light_energy = energy
	l.light_angular_distance = wide
	l.shadow_enabled = shadow
	l.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	l.directional_shadow_max_distance = 14.0
	l.shadow_bias = 0.03
	l.shadow_normal_bias = 0.8
	return l


func _port() -> SubViewport:
	var v := SubViewport.new()
	v.size = Vector2i(Vector2(W, H) * float(args.get("ss", "1")))
	v.own_world_3d = true
	v.transparent_bg = true
	v.msaa_3d = Viewport.MSAA_4X
	v.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(v)
	return v


## Одна студия на всё: мягкий ключевой слева сверху, холодная заливка, яркая кромка сзади.
func _lit(v: SubViewport, turn: float) -> void:
	v.add_child(_env(0.50 if dark else 0.72))
	var b := Basis(Vector3.UP, turn)
	v.add_child(_light(b * Vector3(-0.62, 0.62, 0.75), Color(1.0, 0.95, 0.88), 2.1 if dark else 2.3, 3.0, true))
	v.add_child(_light(b * Vector3(0.75, 0.40, -0.85), Color(1.0, 0.86, 0.68) if dark else Color(1, 1, 1), 2.0 if dark else 1.0, 0.0))
	v.add_child(_light(b * Vector3(-0.85, 0.25, -0.70), Color(0.62, 0.80, 1.0), 1.5 if dark else 0.6, 0.0))


func _pose(pose: String) -> void:
	page = Control.new()
	page.size = Vector2(W, H)
	add_child(page)
	_back()
	stage = _port()
	_lit(stage, YAW)
	var c := Camera3D.new()
	stage.add_child(c)
	c.current = true
	_aim(c, Vector3.ZERO)
	beast = CreatureView.new()
	beast.body.preset(int(args.get("who", "0")))
	beast.calm = true
	beast.gaze = Vector3(1.4, 1.1, 5)
	stage.add_child(beast)
	beast.rotation.y = YAW - 1.12
	while not beast.body.settled(): await get_tree().process_frame
	beast._blink_in = 1000.0
	_floor()
	_shade(c)
	_picture(stage)
	shelf = _port()
	near = _port()
	for v: SubViewport in [shelf, near]:
		_lit(v, 0.0)
		var o := Camera3D.new()
		o.projection = Camera3D.PROJECTION_ORTHOGONAL
		o.size = H / 100.0
		o.position = Vector3(0, 0, 40)
		v.add_child(o)
		o.current = true
	_picture(shelf, 1.0 if pose == "paint" else 0.80)
	_picture(near)
	var ui := Control.new()
	ui.size = page.size
	page.add_child(ui)
	_rail(ui, pose)
	_frame(ui, pose)
	if pose == "paint": await _paint(ui)
	else: await _parts(ui, pose)
	for v: CreatureView in shelf.find_children("*", "CreatureView", false, false): pass
	RenderingServer.render_loop_enabled = true
	for i in int(args.get("frames", "4")): await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/%s_%s.png" % [args.studio, "dark" if dark else "light", pose])
	RenderingServer.render_loop_enabled = false
	print("кадр ", pose)
	page.queue_free(); stage.queue_free(); shelf.queue_free(); near.queue_free()
	await get_tree().process_frame


func _picture(v: SubViewport, much := 1.0) -> void:
	var t := TextureRect.new()
	t.texture = v.get_texture()
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.size = page.size
	t.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	var m := CanvasItemMaterial.new()
	m.blend_mode = CanvasItemMaterial.BLEND_MODE_PREMULT_ALPHA
	t.material = m
	t.modulate = Color(much, much, much, much)
	page.add_child(t)


## Берег: размыт, приглушён, и темнее (или светлее) там, где лежат детали.
func _back() -> void:
	var t := TextureRect.new()
	t.texture = ImageTexture.create_from_image(Image.load_from_file(args.studio + "/blur.png"))
	t.size = page.size
	var s := Shader.new()
	s.code = """shader_type canvas_item;
uniform bool dark;
void fragment() {
	vec3 c = texture(TEXTURE, UV).rgb;
	float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
	float side = smoothstep(0.62, 0.05, UV.x);
	float far = length((UV - vec2(0.66, 0.50)) * vec2(1.0, 0.85));
	if (dark) {
		c = mix(vec3(l), c, 0.46) * vec3(0.76, 0.98, 1.10);
		c = pow(c, vec3(1.15)) * 0.60;
		// круг света там, где стоит зверь: на нём видна тень, и он не висит в пустоте
		float pool = exp(-pow(length((UV - vec2(0.67, 0.88)) * vec2(1.0, 3.0)) / 0.30, 2.0));
		c += vec3(0.30, 0.28, 0.22) * pool * 0.85;
		c *= 1.0 - 0.60 * smoothstep(0.20, 0.80, far);
		c = mix(c, vec3(0.058, 0.082, 0.100), side * 0.78);
	} else {
		c = mix(vec3(l), c, 0.50);
		c = mix(c, vec3(0.93, 0.925, 0.91), 0.42);
		c = mix(c, vec3(0.955, 0.950, 0.940), side * 0.88);
		c *= 1.0 - 0.10 * smoothstep(0.35, 0.8, far);
	}
	COLOR = vec4(c, 1.0);
}"""
	var m := ShaderMaterial.new()
	m.shader = s
	m.set_shader_parameter("dark", dark)
	t.material = m
	page.add_child(t)


## Мягкие тени: одна большая под телом и по одной под каждой стопой.
func _shade(c: Camera3D) -> void:
	var k := 1.0 / float(args.get("ss", "1"))
	var spots: Array[Vector3] = [Vector3(0, 0, -0.25)]
	var s := beast.body.soles()
	for i in range(0, s.size(), 7): spots.append(Vector3(s[i], 0, s[i + 2]))
	for i in spots.size():
		var at := c.unproject_position(beast.global_transform * spots[i]) * k
		var r := Vector2(430, 62) if i == 0 else Vector2(105, 26)
		var g := GradientTexture2D.new()
		g.width = 256
		g.height = 256
		g.fill = GradientTexture2D.FILL_RADIAL
		g.fill_from = Vector2(0.5, 0.5)
		g.fill_to = Vector2(1.0, 0.5)
		var q := Gradient.new()
		q.interpolation_mode = Gradient.GRADIENT_INTERPOLATE_CUBIC
		var ink_ := Color(0.01, 0.015, 0.02) if dark else Color(0.16, 0.13, 0.12)
		q.set_color(0, Color(ink_, 0.62 if i > 0 else 0.55))
		q.set_color(1, Color(ink_, 0.0))
		g.gradient = q
		var t := TextureRect.new()
		t.texture = g
		t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		t.size = r * 2.0
		t.position = at - r
		page.add_child(t)


## Земля видна только тенью зверя.
func _floor() -> void:
	var p := PlaneMesh.new()
	p.size = Vector2(14, 14)
	var s := Shader.new()
	s.code = "shader_type spatial;\nrender_mode shadow_to_opacity, blend_mix;\nvoid fragment(){ ALBEDO = vec3(0.0); SPECULAR = 0.0; ROUGHNESS = 1.0; }"
	var m := MeshInstance3D.new()
	m.mesh = p
	m.material_override = ShaderMaterial.new()
	m.material_override.shader = s
	stage.add_child(m)


# --- линии и слова

func _icon(name_: String, at: Vector2, size: float, color: Color, on: Control) -> void:
	var svg := '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><g fill="none" stroke="#fff" stroke-width="%s" stroke-linecap="round" stroke-linejoin="round">%s</g></svg>' % [2.9 * 48.0 / size, icons[name_]]
	var i := Image.new()
	i.load_svg_from_string(svg, size / 48.0 * 2.0)
	var t := TextureRect.new()
	t.texture = ImageTexture.create_from_image(i)
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.size = Vector2.ONE * size
	t.position = at - t.size * 0.5
	t.modulate = color
	t.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	on.add_child(t)


func _word(text: String, at: Vector2, size: int, color: Color, on: Control, big := false, align := 0) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", font_big if big else font_small)
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	on.add_child(l)
	var w := l.get_minimum_size()
	l.position = at - Vector2(w.x * align * 0.5, w.y * 0.5)
	return l


func _pill(r: Rect2, color: Color, on: Control) -> void:
	var p := Panel.new()
	var s := StyleBoxFlat.new()
	s.bg_color = color
	s.set_corner_radius_all(int(r.size.y * 0.5))
	s.anti_aliasing_size = 1.0
	p.add_theme_stylebox_override("panel", s)
	p.position = r.position
	p.size = r.size
	on.add_child(p)


const RAIL := [["eye", "Глаза"], ["mouth", "Рот"], ["ear", "Уши"], ["horn", "Рога"], ["leg", "Ноги"], ["hand", "Руки"], ["foot", "Стопы"], ["spike", "Шипы"], ["tail", "Хвост"]]
const DYES := [["cover", "Покров"], ["stripe", "Рисунок"], ["drop", "Цвета"], ["set", "Готовые"]]


func _rail(ui: Control, pose: String) -> void:
	var list: Array = DYES if pose == "paint" else RAIL
	var now := {"rest": int(args.get("group", "0")), "carry": int(args.get("group2", "3")), "paint": 1}[pose] as int
	var step := 84.0
	var y := H * 0.5 - step * (list.size() - 1) * 0.5
	for i in list.size():
		var at := Vector2(76, y + i * step)
		_icon(list[i][0], at, 46, hue if i == now else soft, ui)
		if i == now:
			_pill(Rect2(24, at.y - 15, 4, 30), hue, ui)


func _frame(ui: Control, pose: String) -> void:
	var list: Array = DYES if pose == "paint" else RAIL
	var now := {"rest": int(args.get("group", "0")), "carry": int(args.get("group2", "3")), "paint": 1}[pose] as int
	_word(list[now][1], Vector2(168, 84), 44, ink, ui, true)
	_icon("undo", Vector2(1628, 78), 42, soft, ui)
	_icon("redo", Vector2(1700, 78), 42, Color(ink, 0.30), ui)
	_icon("people", Vector2(1772, 78), 42, soft, ui)
	_icon("menu", Vector2(1844, 78), 42, soft, ui)
	var y := H - 84.0
	_word("Лепить", Vector2(1290, y), 28, soft if pose == "paint" else ink, ui, true, 1)
	_word("Красить", Vector2(1452, y), 28, ink if pose == "paint" else soft, ui, true, 1)
	var x := 1452.0 if pose == "paint" else 1290.0
	_pill(Rect2(x - 46, y + 27, 92, 4), hue, ui)
	_pill(Rect2(1596, y - 36, 268, 72), hue, ui)
	_word("Побегать", Vector2(1730, y - 1), 28, Color(0.09, 0.07, 0.05) if dark else Color.WHITE, ui, true, 1)


# --- детали

const SETS := {0: [0, 1, 2, 3, 4, 5, 6], 1: [7, 8, 9, 10, 11, 12, 13, 14], 2: [15, 16, 17, 18, 19], 3: [20, 21, 22, 23, 24, 46], 4: [25, 26, 27, 28, 29, 30], 5: [31, 32, 33], 6: [34, 35, 36, 37, 38, 39], 7: [40, 41, 42], 8: [43, 44, 45]}
## Как сидит каждая группа, чтобы все смотрели на три четверти, к зверю.
const WAY := {0: Vector3(0.95, 0.10, 0.42), 1: Vector3(0.80, 0.12, 0.62), 2: Vector3(0.70, 0.35, 0.75), 3: Vector3(0.75, 0.30, 0.75),
	4: Vector3(1.0, 0.12, 0.45), 5: Vector3(0.8, 0.2, 0.8), 6: Vector3(0.9, 0.35, 0.75), 7: Vector3(1.0, 0.30, 0.35), 8: Vector3(1.0, 0.3, -0.35)}


## Цвета самого зверя, но поднятые: тёмное на тёмном не пропадёт, светлое на светлом тоже.
func _lift(c: Color) -> Color:
	var v := c.get_luminance()
	if dark: return c.lerp(Color(1, 1, 1), clampf(0.42 - v, 0.0, 0.34) * 0.9)
	return c.lerp(Color(0.12, 0.10, 0.10), clampf(v - 0.62, 0.0, 0.3) * 0.7)


func _dress(v: CreatureView) -> void:
	v.body.dye("cover", 2 if "fur" in args else 0, Color.BLACK)
	for w: Array in [["back", Color8(74, 96, 128)], ["belly", Color8(242, 234, 218)], ["accent", Color8(236, 112, 40)], ["mark", Color8(22, 27, 42)]]:
		v.body.dye(w[0], 0, _lift(w[1]))


func _make(look: int, up_front := false) -> Dictionary:
	var v := CreatureView.new()
	v.gaze = Vector3(0.6, 0.6, 6)
	v.calm = true
	(near if up_front else shelf).add_child(v)
	v.body.sample(look)
	_dress(v)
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
		v._mats[part].set_shader_parameter("whole", g in [0, 3])
		v._mats[part].set_shader_parameter("light", 0.55 if dark else 0.15)
		v._mats[part].set_shader_parameter("root", 0.075 if g == 3 else 0.0)
		v._mats[part].set_shader_parameter("crop", Vector4(h.at.x, h.at.y, h.at.z, {0: h.wide * 0.50, 1: h.reach * (0.36 if look > 11 else 0.0), 3: h.wide * (0.62 if look in [24, 46] else 0.46)}.get(g, 0.0)))
	var way: Vector3 = (WAY[g] as Vector3).normalized()
	if look == 4: way = Vector3(1.0, 0.25, -0.05).normalized()
	if look == 43: way = Vector3(0.25, 1.0, 0.45).normalized()
	var side := Vector3.UP.cross(way).normalized()
	var up := way.cross(side)
	var b := v.body
	var w := b.reach_to(side) + b.reach_to(-side)
	var tall := b.reach_to(up) + b.reach_to(-up)
	var mid := side * (b.reach_to(side) - b.reach_to(-side)) * 0.5 + up * (b.reach_to(up) - b.reach_to(-up)) * 0.5 + way * (b.reach_to(way) - b.reach_to(-way)) * 0.5
	if g == 0:
		# у глаза видно только шар с веками: по нему и размер
		mid = h.at if look != 4 else h.at - side * h.wide * 0.12
		w = h.wide * 1.16
		tall = w
	return { v = v, axes = Basis(side, up, way), mid = mid, w = w, tall = tall }


func _put(t: Dictionary, at: Vector2, box: float, turn := 0.0) -> void:
	var k: float = box / maxf(t.w, t.tall) / 100.0
	var b := Basis(Vector3.RIGHT, 0.10) * Basis(Vector3.UP, turn) * (t.axes as Basis).inverse()
	var p := Vector3((at.x - W * 0.5) / 100.0, (H * 0.5 - at.y) / 100.0, 0)
	t.v.global_transform = Transform3D(b.scaled(Vector3.ONE * k), p - b * t.mid * k)


func _parts(ui: Control, pose: String) -> void:
	var g := int(args.get("group", "0")) if pose == "rest" else int(args.get("group2", "3"))
	var set_: Array = SETS[g]
	var hover := 2 if pose == "rest" else -1
	var taken := 2 if pose == "carry" else -1
	var rows := ceili(set_.size() / 2.0)
	var step := minf(206.0, 824.0 / rows)
	var y := H * 0.5 - step * (rows - 1) * 0.5 + 10.0
	for i in set_.size():
		var at := Vector2(250 + 184 * (i % 2), y + step * (i / 2))
		var t := await _make(set_[i], i == hover or i == taken)
		if i == taken:
			# та же деталь в руке: летит к голове, того размера, какой станет на ней
			var c := stage.get_camera_3d()
			var to: Vector2 = c.unproject_position(beast.global_transform * (beast.body.nodes()[4] + Vector3(0, 0.44, 0.02))) / float(args.get("ss", "1"))
			_put(t, to, float(args.get("size", "176")))
			print("кадр мышь ", to)
			_ring(ui, at, 10.0)
			_land(ui, c.unproject_position(beast.global_transform * (beast.body.nodes()[4] + Vector3(0, 0.185, 0.02))) / float(args.get("ss", "1")))
		elif i == hover:
			_put(t, at, 172, -0.30)
			# имя стоит у заголовка: под деталью оно налезало бы на соседнюю
			_word(Look.part_name(set_[i]), Vector2(168, 134), 28, soft, ui, false)
			print("кадр мышь ", at)
		else:
			_put(t, at, 146)


## Пустое место, откуда взяли.
func _ring(ui: Control, at: Vector2, r: float) -> void:
	_pill(Rect2(at - Vector2.ONE * r * 0.5, Vector2.ONE * r), Color(ink, 0.35), ui)


## Куда деталь прилипнет, если отпустить.
func _land(ui: Control, at: Vector2) -> void:
	var l := Line2D.new()
	for i in 49: l.add_point(at + Vector2(cos(i * TAU / 48.0) * 34.0, sin(i * TAU / 48.0) * 13.0).rotated(0.42))
	l.width = 4.5
	l.default_color = Color(1, 0.98, 0.94)
	l.antialiased = true
	ui.add_child(l)


func _dot(at: Vector2, r: float, c: Color, on: Control) -> void:
	_pill(Rect2(at - Vector2.ONE * r, Vector2.ONE * r * 2.0), c, on)


const SWATCH := ["#3f5f8a", "#4a6080", "#2b3a55", "#2f7f86", "#4f8f5a", "#8aa04a", "#e9b23c", "#ec7028", "#c43d2f", "#8c3f5c", "#6b5646", "#d9c9a8"]


## Рисунок показан на настоящих меховых комках той же масти, цвета лежат ниже одной строкой.
func _paint(ui: Control) -> void:
	for i in 4:
		var v := CreatureView.new()
		v.body.sample(-1)
		for w: Array in [["back", Color8(74, 96, 128)], ["belly", Color8(242, 234, 218)], ["accent", Color8(74, 96, 128)], ["mark", Color8(22, 27, 42)]]: v.body.dye(w[0], 0, w[1])
		v.body.dye("cover", 0, Color.BLACK)
		v.body.dye("pattern", i, Color.BLACK)
		v.calm = true
		shelf.add_child(v)
		while not v.body.settled(): await get_tree().process_frame
		v._walks = true
		v.set_process(false)
		v._live(0.0)
		for d in v._shades: d.visible = false
		var at := Vector2(250 + 190 * (i % 2), 236 + 216 * (i / 2))
		var way := Vector3(0.72, 0.38, 0.72).normalized()
		var side := Vector3.UP.cross(way).normalized()
		var up := way.cross(side)
		var b := v.body
		var w := b.span_to(side) + b.span_to(-side)
		var tall := b.span_to(up) + b.span_to(-up)
		var mid := side * (b.span_to(side) - b.span_to(-side)) * 0.5 + up * (b.span_to(up) - b.span_to(-up)) * 0.5
		# комок маленький, поэтому и рисунок на нём мельче, чем на звере
		for part: String in ["skin", "fur"]:
			v._mats[part].set_shader_parameter("scale", 0.10)
			v._mats[part].set_shader_parameter("contrast", 1.0)
		_put({v = v, axes = Basis(side, up, way), mid = mid, w = w, tall = tall}, at, 196)
		_word(["Гладкий", "Полосы", "Пятна", "Сетка"][i], at + Vector2(0, 86), 24, ink if i == 1 else soft, ui, false, 1)
		if i == 1: _pill(Rect2(at.x - 30, at.y + 106, 60, 4), hue, ui)
	var y := 672.0
	var names := ["Спина", "Живот", "Гребень", "Метки"]
	var colors := [Color8(74, 96, 128), Color8(242, 234, 218), Color8(236, 112, 40), Color8(22, 27, 42)]
	for i in 4:
		var at := Vector2(196 + 100 * i, y)
		if i == 0:
			_dot(at, 35, hue, ui)
			_dot(at, 31, Color(0.10, 0.13, 0.16) if dark else Color(0.93, 0.92, 0.90), ui)
		_dot(at, 26, Color(ink, 0.30), ui)
		_dot(at, 24.5, colors[i], ui)
		_word(names[i], at + Vector2(0, 58), 22, ink if i == 0 else soft, ui, false, 1)
	for i in SWATCH.size():
		if i == 1: # выбранный цвет
			_dot(Vector2(184 + 62, 808), 27, ink, ui)
			_dot(Vector2(184 + 62, 808), 24, Color(0.10, 0.13, 0.16) if dark else Color(0.93, 0.92, 0.90), ui)
		_dot(Vector2(184 + 62 * (i % 6), 808 + 62 * (i / 6)), 21, Color(SWATCH[i]), ui)
