extends SceneTree
func _initialize() -> void:
	var v := CreatureView.new()
	root.add_child(v)
	while not v.body.settled(): await process_frame
	await process_frame
	var b := v.body
	var t := func(name_: String, f: Callable) -> void:
		var a := Time.get_ticks_usec()
		for i in 5: f.call()
		print(name_, " ", (Time.get_ticks_usec() - a) / 5000.0, " мс")
	t.call("pick", func() -> void: b.pick(Vector3(4, 1.0, 0.0), Vector3(-1, 0, 0)))
	t.call("handles", func() -> void: b.handles(0, false))
	t.call("idle", func() -> void: b.idle(0.01, false, v._bones))
	t.call("eyes", func() -> void: b.eyes(Vector3(0,1,4)))
	t.call("hide", func() -> void: b.hide())
	t.call("nodes", func() -> void: b.nodes())
	t.call("live", func() -> void: v._live(0.01))
	t.call("limb_near", func() -> void: b.limb_near(Vector3(4, 1.0, 0.0), Vector3(-1, 0, 0)))
	b.carry_new(0)
	t.call("carry_to", func() -> void: b.carry_to(Vector3(4, 1.0, 0.0), Vector3(-1, 0, 0), false))
	b.carry_end()
	var a := Time.get_ticks_usec()
	while v.body.take_mesh().is_empty(): OS.delay_msec(1)
	print("черновик через ", (Time.get_ticks_usec() - a) / 1000.0)
	a = Time.get_ticks_usec()
	var d := {}
	while d.is_empty(): 
		d = v.body.take_mesh()
	print("точное через ", (Time.get_ticks_usec() - a) / 1000.0)
	t.call("меши в Godot", func() -> void:
		v._mesh(d, "skin", CreatureView.FORMAT)
		v._mesh(d, "fur", CreatureView.FORMAT & ~(7 << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT)))
	quit()
