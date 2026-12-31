extends Node
# Долгие позы и жесты на берегу, лентой кадров.
#   SIZE=640x360 tools/robot.sh poses=папка [who=p0,p2] [pose=lie,limp,gesture0] [at=0.3,0.7,2.5] [side=1.2] [far=1] [plain=1] [spot=x,z]
# pose: stoop, bush, lie, sleep, limp, crouch, bristle, gesture0..gesture5. at: через сколько секунд снимать.
# side: откуда смотреть, рад от носа. poses=check без картинки: глаза и функции моста.

var main: Node3D
var args := {}
var bot: Node
var bad := 0


func _ready() -> void:
	bot = get_parent()
	if args.poses == "check": await _check()
	else: await _film()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


## Просит позу. Пустая строка: встань как был.
func ask(b: Sculptor, pose: String) -> void:
	var on := func(name_: String) -> float: return float(pose == name_)
	b.set_pose(maxf(on.call("stoop"), on.call("bush")), 0.7 * on.call("bush"), maxf(on.call("lie"), on.call("sleep")), on.call("limp"), on.call("crouch"), on.call("bristle"))
	b.set_chew(on.call("stoop"))
	b.set_sleep(on.call("sleep"))
	if pose.begins_with("gesture"): b.gesture(int(pose.substr(7)))


func _live(v: CreatureView, at: Vector3, yaw: float, secs: float) -> void:
	for i in int(round(secs * 60.0)):
		v.stride(1.0 / 60.0, at, yaw, Vector3.ZERO, false)
		v._live(1.0 / 60.0)


func _set_up() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.walk.set_process(false)
	main.camera.set_process(false)
	main._studio(false)


func _film() -> void:
	_set_up()
	DirAccess.make_dir_recursive_absolute(args.poses)
	var c: Orbit = main.camera
	c.h_offset = 0.0
	c.v_offset = 0.0
	c.fov = 32.0
	c.attributes.dof_blur_far_enabled = false
	main.shore.grade(int(args.get("grade", "1")))
	if "plain" in args:
		get_viewport().use_taa = false
	var spot: PackedFloat64Array = args.get("spot", "0,0").split_floats(",")
	var at := Vector3(spot[0], Land.height(spot[0], spot[1]), spot[1])
	var yaw := float(args.get("yaw", "0"))
	var v: CreatureView = main.mine
	var times: PackedFloat64Array = args.get("at", "0.3,0.7,2.5").split_floats(",")
	RenderingServer.render_loop_enabled = false
	for who: String in args.get("who", "p0").split(","):
		v.set_process(true)
		if who.begins_with("s"): v.body.surprise(int(who.substr(1)))
		else: v.body.preset(int(who.substr(1)))
		await bot.settle(v)
		v.set_process(false)
		v.gaze = Vector3(1.0, 1.0, 5.0)
		var box := v.box()
		var mid := box.get_center()
		var r := maxf(box.size.length() * 0.5, 0.5)
		for pose: String in args.get("pose", "lie").split(","):
			ask(v.body, "")
			_live(v, at, yaw, 3.0)
			ask(v.body, pose)
			var t := 0.0
			var side := yaw + float(args.get("side", "1.2"))
			var to := at + Basis(Vector3.UP, yaw) * Vector3(0, mid.y * 0.8, mid.z)
			var from := to + Vector3(sin(side), 0.24, cos(side)) * r * 3.9 * float(args.get("far", "1"))
			from.y = maxf(from.y, Land.height(from.x, from.z) + 0.35)
			c.look_at_from_position(from, to)
			for k in times.size():
				_live(v, at, yaw, times[k] - t)
				t = times[k]
				main.shore.trample([v.footing()] as Array[PackedVector4Array])
				RenderingServer.render_loop_enabled = true
				for i in int(args.get("frames", "3")): await get_tree().process_frame
				await RenderingServer.frame_post_draw
				get_viewport().get_texture().get_image().save_jpg("%s/%s_%s_%d.jpg" % [args.poses, who, pose, k], 0.92)
				RenderingServer.render_loop_enabled = false
			print("кадр ", who, " ", pose)


func _check() -> void:
	_set_up()
	var v: CreatureView = main.mine
	for who in 13:
		v.set_process(true)
		v.body.preset(who)
		await bot.settle(v)
		v.set_process(false)
		var at := Vector3(0, Land.height(0, 0), 0)
		var lid := func() -> float: return v._mats.eye.get_shader_parameter("blink")
		v._blink_in = 1000.0
		_live(v, at, 0.0, 1.0)
		var up: float = v.body.nodes()[v.body.nodes().size() / 2].y
		var good: bool = lid.call() < 0.01
		ask(v.body, "sleep")
		_live(v, at, 0.0, 2.5)
		good = good and lid.call() > 0.98 and v.body.drowse() > 0.98
		var low: float = v.body.nodes()[v.body.nodes().size() / 2].y
		ask(v.body, "limp")
		_live(v, at, 0.0, 2.0)
		good = good and lid.call() > 0.98
		ask(v.body, "gesture2")
		good = good and v.body.gesturing()
		_live(v, at, 0.0, 3.0)
		good = good and not v.body.gesturing() and lid.call() < 0.01
		var back: float = v.body.nodes()[v.body.nodes().size() / 2].y
		expect(good and low <= up + 0.02 and absf(back - up) < 0.03, "зверь %d уснул, упал, встал и подпрыгнул: спина %.2f, %.2f, %.2f" % [who, up, low, back])
