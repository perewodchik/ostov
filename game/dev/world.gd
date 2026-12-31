extends Node
# Кадры мира с любой точки, без зверя или со зверем.
#   tools/robot.sh world=папка at=x,z,выше земли,куда x,куда z,куда выше земли,угол[;ещё] [sky=час/погода,...] [grade=2] [who=0]
var main: Node3D
var args := {}


func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(args.world)
	main.hud.visible = false
	main.set_process(false)
	main.walk.set_process(false)
	var c: Orbit = main.camera
	c.set_process(false)
	c.attributes.dof_blur_far_enabled = false
	c.h_offset = 0.0
	c.v_offset = 0.0
	main.shore.grade(int(args.get("grade", "2")))
	main._studio(false)
	if "who" in args: main.mine.body.preset(int(args.who))
	while not main.mine.body.settled(): await get_tree().process_frame
	var shot := 0
	for spot: String in args.at.split(";"):
		var n := spot.split_floats(",")
		var from := Vector3(n[0], maxf(Land.height(n[0], n[1]), Land.water()) + n[2], n[1])
		var to := Vector3(n[3], maxf(Land.height(n[3], n[4]), Land.water()) + n[5], n[4])
		c.fov = n[6] if n.size() > 6 else 55.0
		c.look_at_from_position(from, to)
		if main.shore.has_method("arrive"): main.shore.arrive(from)
		for i in int(args.get("frames", "16")): await get_tree().process_frame
		for sky: String in args.get("sky", "").split(","):
			if sky:
				main.weather.set_now(float(sky.get_slice("/", 0)), int(sky.get_slice("/", 1)))
				for i in 16: await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s%02d%s.jpg" % [args.world, args.get("tag", ""), shot, "_" + sky.replace("/", "_") if sky else ""], 0.92)
			print("кадр ", shot, " ", sky)
		shot += 1
	get_tree().quit()
