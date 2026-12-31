extends Node
# Кнопка «Обновить» по-настоящему: ждёт скачанную версию, снимает экран и настройки и нажимает.
#   Ostov/game/Ostov.exe --path game -- renew=/папка     рядом с этим движком должен лежать version.json
var main: Node
var args: Dictionary


func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(args.renew)
	var u: Updates = main.updates
	var saw := {}
	u.changed.connect(func() -> void: saw[u.state] = true)
	var left := 40.0
	while u.state != Updates.READY and left > 0.0:
		await get_tree().process_frame
		left -= get_process_delta_time()
	print("состояния: ", saw.keys(), " строка: ", u.words())
	await get_tree().create_timer(0.6).timeout
	await get_parent().save(args.renew.path_join("стол.png"))
	main.hud.turn_page("gear")
	await get_tree().create_timer(0.4).timeout
	await get_parent().save(args.renew.path_join("настройки.png"))
	main.hud.shut()
	await get_tree().process_frame
	var at: Vector2 = main.hud._renew.get_global_rect().get_center()
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.position = at
		e.global_position = at
		get_viewport().push_input(e, true)
		await get_tree().process_frame
	print("нажато")
