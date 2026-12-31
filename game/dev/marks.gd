extends Node
# Приметы: зверь проходит под рёбрами и под аркой, взбирается по столбам, упирается в иглу и не проваливается.
#   tools/robot.sh marks=check [who=1]
var main: Node3D
var args := {}
var bad := 0
var top := 0.0 # докуда поднялся за последний проход


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	main.mine.body.preset(int(args.get("who", "1")))
	await get_parent().settle(main.mine)
	main.go(true)
	await get_tree().process_frame
	# вдоль скелета: x поперёк, y вперёд, к черепу
	var bone := func(x: float, z: float) -> Vector2: return Vector2(15.5, 49.0) + Vector2(-0.932, -0.362) * z + Vector2(-0.362, 0.932) * x
	var way: Array[Vector2] = [bone.call(-3.4, -3.9), bone.call(0, -3.7), bone.call(0, 0), bone.call(0, 3.0), bone.call(0.0, 5.4)]
	expect(await _walk(way, false, 12.0) < 0.9, "проходит сквозь рёбра")
	expect(await _walk([Vector2(-49, -76), Vector2(-48.2, -92.5)], false, 25.0) < 1.5, "проплывает под аркой")
	var climb: Array[Vector2] = [Vector2(-24.5, -91.5), Vector2(-29, -93), Vector2(-34.5, -96)]
	var left := await _walk(climb, true, 40.0)
	expect(top > 6.0, "взбирается по столбам: до %.1f м, до верха осталось %.1f" % [top, left])
	left = await _walk([Vector2(232, -42), Vector2(223, -42)], false, 8.0)
	expect(left > 2.0 and left < 5.5, "упирается в иглу в %.1f м от её середины" % left)
	left = await _walk([Vector2(9.8, 47.5), Vector2(5.4, 45.3)], false, 6.0)
	expect(left > 0.7 and left < 3.2, "упирается в череп в %.1f м" % left)
	left = await _walk([Vector2(210, 76), Vector2(217, 75.2)], false, 8.0)
	expect(left < 1.0, "заходит в горячую лужу")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Ведёт зверя по точкам. Отдаёт, сколько осталось до последней.
func _walk(way: Array, hop: bool, limit: float) -> float:
	var w: Walk = main.walk
	var from: Vector2 = way[0]
	main.shore.arrive(Vector3(from.x, 0, from.y))
	w.start(Vector3(from.x, Land.height(from.x, from.y) + 0.05, from.y), 0.0)
	for i in 4: await get_tree().physics_frame
	var i := 1
	var t := 0.0
	var gap := INF
	top = 0.0
	while t < limit:
		var here := Vector2(w.position.x, w.position.z)
		gap = here.distance_to(way[i])
		if gap < 0.7:
			if i == way.size() - 1: break
			i += 1
		var d: Vector2 = way[i] - here
		# на лестнице ищет, где ступень пониже
		var off: float = w.camera.yaw + PI - atan2(d.x, d.y) + (0.9 * sin(t * 1.1) if hop else 0.0)
		w.puppet = Vector4(sin(off), cos(off), 0, float(hop and fmod(t, 0.9) < 0.1))
		await get_tree().process_frame
		if "trace" in args and fmod(t, 0.5) < 0.02: print(">>  %.1f %s скорость %.1f застрял %.2f" % [t, w.position.snappedf(0.1), w.speed, w._jam])
		top = maxf(top, w.position.y)
		t += get_process_delta_time()
		if w.position.y < Land.height(w.position.x, w.position.z) - 0.1: expect(false, "провалился у %s" % here)
	w.puppet = Vector4.ZERO
	if gap > 1.5:
		# что его держит
		var ask := PhysicsShapeQueryParameters3D.new()
		var ball := SphereShape3D.new()
		ball.radius = 1.0
		ask.shape = ball
		ask.transform.origin = w.position + Vector3(0, 0.9, 0)
		ask.collision_mask = 31
		for h in w.get_world_3d().direct_space_state.intersect_shape(ask, 8):
			var n: Node3D = h.collider.shape_owner_get_owner(h.collider.shape_find_owner(h.shape))
			print(">>   рядом: слой ", h.collider.collision_layer, " ", n.shape.get_class() if n is CollisionShape3D else "", " ", (n.global_position - w.position).snappedf(0.01), " ", n.shape.height if n is CollisionShape3D and n.shape is CapsuleShape3D else 0.0)
	print(">> стоит у %s, точка %d из %d, прошло %.1f с, рост %s" % [w.position.snappedf(0.1), i, way.size() - 1, t, w.view.body.frame().snappedf(0.01)])
	return gap
