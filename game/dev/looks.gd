extends Node
# Подложки для набросков интерфейса: настоящий берег и зверь, без кнопок.
#   tools/robot.sh looks=папка [which=shelf,case,cord]
# Виды для сравнения «было и стало»: одна камера, один зверь, одно место.
#   tools/robot.sh looks=папка shore=wide,edge,ground,scales [tag=a] [grade=2]
#   ... sky=6.3/0,18.9/0,23.5/2   те же виды в другой час и погоду: час/погода (0 ясно, 1 туман, 2 дождь)
#   ... price=contact  то же, но туда-сюда ходят контактные тени (rich: мелочи полного качества)
#   ... price=папка  сколько видеокарта тратит на вид с шейдерами из этой папки и с нынешними, по очереди

var main: Node3D
var args := {}


# имя: [зверь, где он стоит, куда повёрнут, откуда смотрит камера, куда, угол объектива]
const SHORE := {
	wide = [1, Vector2(-5.2, 1.5), -2.2, Vector3(-1.6, 1.7, 6.6), Vector3(-7.6, 0.25, -3.0), 50.0],
	edge = [1, Vector2(-7.9, 0.7), -1.9, Vector3(-4.6, 1.15, 1.9), Vector3(-8.6, 0.1, -0.2), 50.0],
	stones = [7, Vector2(0.0, 0.0), 0.0, Vector3(-6.3, 1.5, 1.3), Vector3(-9.3, -0.3, -2.0), 50.0],
	ground = [7, Vector2(0.0, 0.0), 0.0, Vector3(-3.2, 1.35, 3.4), Vector3(-4.4, -0.2, 0.2), 50.0],
	meadow = [0, Vector2(2.0, 2.0), 2.5, Vector3(-1.4, 1.35, -1.4), Vector3(4.0, 0.35, 4.6), 50.0],
	back = [7, Vector2(-1.5, 3.0), 2.7, Vector3(-3.4, 1.6, 7.0), Vector3(-0.8, 0.5, 0.0), 50.0],
	scales = [1, Vector2(0.0, 0.0), 0.0, Vector3(2.6, 1.15, 1.9), Vector3(0.0, 0.72, 0.25), 30.0],
	skin = [2, Vector2(0.0, 0.0), 0.0, Vector3(2.6, 1.15, 1.9), Vector3(0.0, 0.72, 0.25), 30.0],
	fur = [0, Vector2(0.0, 0.0), 0.0, Vector3(2.6, 1.25, 1.9), Vector3(0.0, 0.85, 0.25), 30.0],
	toad = [7, Vector2(0.0, 0.0), 0.0, Vector3(2.3, 1.05, 1.9), Vector3(0.0, 0.45, 0.2), 30.0],
	bulk = [5, Vector2(0.0, 0.0), 0.0, Vector3(3.6, 1.35, 2.9), Vector3(0.0, 0.95, 0.2), 30.0],
}


func _shore() -> void:
	var c: Orbit = main.camera
	var b: Sculptor = main.mine.body
	main.hud.visible = false
	main.set_process(false)
	main.walk.set_process(false)
	c.set_process(false)
	c.attributes.dof_blur_far_distance = 60.0
	c.attributes.dof_blur_far_transition = 200.0
	seed(5)
	main.shore.grade(int(args.get("grade", "2")))
	var now := -1
	for name_: String in args.shore.split(","):
		var s: Array = SHORE[name_]
		if s[0] != now:
			now = s[0]
			b.preset(now)
			while not b.settled(): await get_tree().process_frame
		var at: Vector2 = s[1]
		main.mine.home = Vector3(at.x, 0, at.y)
		main.mine.calm = true
		main.mine._blink_in = 1000.0
		main.mine.at_home()
		for i in 60: main.mine.stride(0.03, Vector3(at.x, Land.height(at.x, at.y), at.y), s[2], Vector3.ZERO, false)
		main.mine.gaze = Vector3(1.5, 1.0, 4.0)
		main.shore.trample([main.mine.footing()] as Array[PackedVector4Array])
		main.mine.set_process(false)
		c.h_offset = 0.0
		c.v_offset = 0.0
		c.fov = s[5]
		var from: Vector3 = s[3]
		from.y += Land.height(from.x, from.z) if s[5] > 40.0 else 0.0
		c.look_at_from_position(from, s[4])
		for i in 24: await get_tree().process_frame
		if "price" in args:
			await _price(name_)
			main.mine.set_process(true)
			continue
		for sky: String in args.get("sky", "").split(","):
			if sky:
				main.weather.set_now(float(sky.get_slice("/", 0)), int(sky.get_slice("/", 1)))
				for i in 24: await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png("%s/%s_%s%s.png" % [args.looks, name_, args.get("tag", "a"), sky.replace("/", "_")])
		print("кадр ", name_)
		main.mine.set_process(true)
	get_tree().quit()


## Прежние и нынешние шейдеры сменяют друг друга в одном и том же кадре: чужая нагрузка мешает обоим поровну.
func _price(name_: String) -> void:
	var rid := get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(rid, true)
	var kinds := {}
	for n: Node in get_tree().root.find_children("*", "GeometryInstance3D", true, false):
		var m := (n as GeometryInstance3D).material_override as ShaderMaterial
		if m and m.shader.resource_path.begins_with("res://"): kinds[m.shader] = kinds.get(m.shader, []) + [m]
	var old := {}
	for sh: Shader in kinds:
		var f: String = args.price.path_join(sh.resource_path.get_file())
		if FileAccess.file_exists(f):
			var o := Shader.new()
			o.code = _whole(f)
			old[sh] = o
	var touch: bool = main.shore._sun.shadow_contact_shadows_allow or args.price == "contact"
	var took := [PackedFloat32Array(), PackedFloat32Array()]
	for turn in 9:
		for side in 2:
			# прежние шейдеры меряем без контактных теней: тогда их не было
			if args.price != "rich" and touch: main.shore._sun.shadow_contact_shadows_allow = side == 1
			if args.price == "rich": RenderingServer.global_shader_parameter_set("rich", float(side))
			for sh: Shader in old:
				for m: ShaderMaterial in kinds[sh]: m.shader = old[sh] if side == 0 else sh
			for i in (30 if turn == 0 else 8): await get_tree().process_frame
			var few := PackedFloat32Array()
			for i in 40:
				await get_tree().process_frame
				few.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
			if turn > 0: took[side].append(Meter.middle(few))
	var gap := PackedFloat32Array()
	for i in took[0].size(): gap.append(took[1][i] - took[0][i])
	print("кадр %-8s было %.2f мс, стало %.2f мс, разница %+.2f (от %+.2f до %+.2f)" % [name_, Meter.middle(took[0]), Meter.middle(took[1]), Meter.middle(gap), Array(gap).min(), Array(gap).max()])


## Шейдер вместе с общими кусками из той же папки.
func _whole(f: String) -> String:
	var out := ""
	for l in FileAccess.get_file_as_string(f).split("\n"):
		out += _whole(f.get_base_dir().path_join(l.get_slice("\"", 1))) if l.begins_with("#include") else l + "\n"
	return out


func _ready() -> void:
	if "shore" in args:
		_shore()
		return
	var b: Sculptor = main.mine.body
	main.hud.visible = false
	main.set_process(false)
	b.preset(int(args.get("who", "0")))
	var c: Orbit = main.camera
	c.set_process(false)
	while not b.settled(): await get_tree().process_frame
	main.mine.gaze = Vector3(2.4, 1.2, 4.0)
	main.mine.calm = true
	for which: String in args.get("which", "shelf,case,cord").split(","):
		var box: AABB = main.mine.box()
		var at: Vector3 = main.mine.position + box.get_center()
		match which:
			"shelf":
				c.yaw = 1.0; c.pitch = 0.07; c.dist = 6.0; c.target = at; c.snap()
				c.v_offset = -0.62
			"case":
				c.yaw = 0.95; c.pitch = 0.05; c.dist = 5.4; c.target = at; c.snap()
				c.v_offset = 0.05; c.h_offset = -1.02
			"cord":
				c.yaw = 1.2; c.pitch = 0.05; c.dist = 4.7; c.target = at; c.snap()
				c.v_offset = 0.42; c.h_offset = -0.1
		for i in 8: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/bg_%s.png" % [args.looks, which])
		# где у зверя что, в точках экрана: сюда тянутся нити и ложатся ручки
		var spots := {}
		for i in b.parts():
			var h := b.handles(i, false)
			spots["%d_%d" % [i, Sculptor.design_group(b.part_look(i))]] = c.unproject_position(main.mine.global_transform * (h.at + h.axis * h.reach * 0.5))
		var n := b.nodes()
		for i in n.size(): spots["n%d" % i] = c.unproject_position(main.mine.global_transform * n[i])
		print("кадр ", which, " ", get_viewport().get_visible_rect().size, " ", spots)
	get_tree().quit()

