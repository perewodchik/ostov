extends SceneTree
# Куда уходит время, пока тянешь часть: tools/time.sh [fluff|scales|long|clay|crab|bulk|bird|toad|snake]
# Считает главный поток по этапам на каждый кадр и время, за которое картинка догоняет руку.

func _initialize() -> void:
	var v := CreatureView.new()
	root.add_child(v)
	var b := v.body
	var which: String = OS.get_cmdline_user_args()[0] if OS.get_cmdline_user_args() else "fluff"
	b.preset(["fluff", "scales", "long", "clay", "crab", "bulk", "bird", "toad", "snake"].find(which))
	while not b.settled(): await process_frame
	for i in 5: await process_frame
	for job: String in ["глаз по голове", "нога по телу", "сустав", "позвонок"]:
		await _drag(v, job)
	quit()


func _drag(v: CreatureView, job: String) -> void:
	var b := v.body
	var sums := {}
	var tops := {}
	var t := func(name_: String, f: Callable) -> Variant:
		var a := Time.get_ticks_usec()
		var r: Variant = f.call()
		var took := (Time.get_ticks_usec() - a) / 1000.0
		sums[name_] = sums.get(name_, 0.0) + took
		tops[name_] = maxf(tops.get(name_, 0.0), took)
		return r
	var leg := 0
	for i in b.parts():
		if b.handles(i, false).joints: leg = i
	var at: Vector3 = b.handles(leg, false).at
	var a := Time.get_ticks_usec()
	match job:
		"глаз по голове": b.carry_new(0)
		"нога по телу": b.carry_part(leg, false)
		_: b.grab()
	print("\n", job, ": взять ", (Time.get_ticks_usec() - a) / 1000.0, " мс")
	var frames := 0
	var begin := Time.get_ticks_usec()
	var worst := 0.0
	var node: Vector3 = b.rest_nodes()[3]
	while Time.get_ticks_usec() - begin < 3000000:
		var top := Time.get_ticks_usec()
		var k := (Time.get_ticks_usec() - begin) / 3000000.0
		var s := sin(k * 12.0)
		var n: Vector3 = b.nodes()[0]
		match job:
			"глаз по голове": t.call("жест", func() -> void: b.carry_to(Vector3(4, n.y + 0.05 + 0.05 * s, n.z + 0.1 * s), Vector3(-1, 0, 0), false))
			"нога по телу": t.call("жест", func() -> void: b.carry_to(Vector3(4, at.y, at.z + 0.3 * s), Vector3(-1, 0, 0), false))
			"сустав": t.call("жест", func() -> void: b.bend(leg, false, 1, Vector3(0, 0, 0.1 * s)))
			"позвонок": t.call("жест", func() -> void: b.drag(3, node + Vector3(0, 0.1 * s, 0)))
		if job != "позвонок":
			t.call("ручки", func() -> void: b.handles(maxi(b.carried(), leg if job == "сустав" else 0), false))
		t.call("описание в сеть", func() -> void: b.bytes())
		t.call("куски сетки", func() -> void: v.feed(0.016))
		t.call("поза, глаза", func() -> void: v._live(0.016))
		frames += 1
		worst = maxf(worst, (Time.get_ticks_usec() - top) / 1000.0)
		await process_frame
		OS.delay_msec(4)
	if job in ["глаз по голове", "нога по телу"]: b.carry_end()
	else: b.release()
	for name_: String in sums:
		print("  %-18s в среднем %6.2f мс на кадр, худший %6.1f" % [name_, sums[name_] / frames, tops[name_]])
	print("  самый долгий кадр: %.1f мс нашей работы" % worst)
	a = Time.get_ticks_usec()
	while not b.settled():
		v.feed(0.016)
		await process_frame
	print("  после отпускания точное тело через ", (Time.get_ticks_usec() - a) / 1000, " мс")
