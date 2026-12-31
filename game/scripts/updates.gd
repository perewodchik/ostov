class_name Updates
extends Node
# Обновления: спрашивает, вышла ли новая версия, качает только изменившиеся файлы и сверяет их.
# Подменяет файлы запускалка (crates/launcher), когда игра закрыта. Как всё устроено: docs/11-updates.md.

signal changed

enum {OFF, IDLE, ASKING, LOADING, READY, TROUBLE}
const EVERY := 1800.0 # как часто спрашивать, с
const ALIVE := 4.0 # столько секунд игра должна прожить, чтобы версию считать рабочей
const MOST := 512 << 20 # больше этого файл не бывает

var state := OFF
var version := "" # что стоит
var next := "" # что вышло
var news := "" # что в нём нового
var why := "" # почему не вышло
var part := 0.0 # сколько скачано, от 0 до 1
var _build := 0
var _source := ""
var _root := ""
var _wait := 0.0
var _age := 0.0
var _busy := false


func _ready() -> void:
	# в разработке рядом с игрой нет version.json, и обновлять нечего
	var home := OS.get_executable_path().get_base_dir()
	var mine: Variant = JSON.parse_string(FileAccess.get_file_as_string(home.path_join("version.json"))) if FileAccess.file_exists(home.path_join("version.json")) else null
	if not mine is Dictionary:
		set_process(false)
		return
	version = str(mine.get("version", ""))
	_build = int(mine.get("build", 0))
	_source = str(mine.get("source", "")).trim_suffix("/")
	_root = home.get_base_dir()
	# адрес раздачи: только с защитой, а без неё лишь свой компьютер, для проверок
	if _source.begins_with("https://") or _source.begins_with("http://127.0.0.1:"):
		state = IDLE


func _process(dt: float) -> void:
	if _age < ALIVE:
		_age += minf(dt, 0.1)
		if _age >= ALIVE: _settle()
		return
	if state == OFF: return
	_wait -= dt
	if _wait <= 0.0 and not _busy and state != READY:
		check()


## Версия открылась и работает: прежние файлы больше не нужны.
func _settle() -> void:
	var old := _root.path_join("old")
	if DirAccess.dir_exists_absolute(old):
		DirAccess.remove_absolute(old.path_join("list")) # журнал первым: без него запускалка не откатывает
		_wipe(old)


static func _wipe(dir: String) -> void:
	for d in DirAccess.get_directories_at(dir):
		_wipe(dir.path_join(d))
	for f in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(f))
	DirAccess.remove_absolute(dir)


func _turn(to: int, reason := "") -> void:
	state = to
	why = reason
	changed.emit()


## Спросить сейчас. Само спрашивает при запуске и раз в полчаса.
func check() -> void:
	if state == OFF or _busy: return
	_busy = true
	_wait = EVERY
	_turn(ASKING)
	var trouble: String = await _go()
	_busy = false
	if trouble:
		_wait = 120.0
		_turn(TROUBLE, trouble)


func _go() -> String:
	var got := await _fetch(_source + "/latest/download/latest.json", "", 1 << 20)
	if got.is_empty():
		return "Нет связи с раздачей обновлений"
	var m: Variant = JSON.parse_string(got.get_string_from_utf8())
	var files := _files(m)
	if files.is_empty():
		return "Раздача ответила непонятное"
	var build := int(m.build)
	var bad := FileAccess.get_file_as_string(_root.path_join("bad")).to_int() if FileAccess.file_exists(_root.path_join("bad")) else 0
	if build <= _build or build == bad:
		_turn(IDLE)
		return ""
	next = str(m.version)
	news = str(m.get("news", "")).left(600)
	var up := _root.path_join("update")
	if FileAccess.file_exists(up.path_join("ready")):
		if FileAccess.get_file_as_string(up.path_join("ready")).get_slice("\n", 0).to_int() == build:
			_turn(READY)
			return ""
		DirAccess.remove_absolute(up.path_join("ready"))
	part = 0.0
	_turn(LOADING)
	# что уже стоит или скачано в прошлый раз, второй раз не качаем
	var need := []
	await _aside(func() -> void:
		for f: Dictionary in files:
			if _sum(_root.path_join(f.path)) != f.sum:
				need.append(f))
	var all := 0
	var done := 0
	for f: Dictionary in need: all += f.pack
	for f: Dictionary in need:
		var to := up.path_join("new").path_join(f.path)
		var had := [false]
		await _aside(func() -> void: had[0] = _sum(to) == f.sum)
		if not had[0]:
			if DirAccess.make_dir_recursive_absolute(to.get_base_dir()) != OK:
				return "Не могу писать в папку с игрой. Перенеси её в «Документы»"
			var zip := up.path_join("part.gz")
			var before := done
			await _fetch("%s/download/%s/%s" % [_source, m.tag, f.name], zip, f.pack, func(n: int) -> void:
				part = float(before + n) / maxi(all, 1))
			var fine := [false]
			await _aside(func() -> void: fine[0] = _unpack(zip, to, f))
			DirAccess.remove_absolute(zip)
			if not fine[0]:
				return "Скачалось не до конца, попробую ещё раз"
		done += f.pack
	if need.is_empty():
		_turn(IDLE)
		return ""
	# список пишется последним и разом: пока его нет, запускалка скачанное не трогает
	var list := str(build)
	for f: Dictionary in need: list += "\n%d\t%s" % [f.size, f.path]
	var w := FileAccess.open(up.path_join("ready.new"), FileAccess.WRITE)
	if w == null or not w.store_string(list):
		return "Не могу писать в папку с игрой"
	w.close()
	if DirAccess.rename_absolute(up.path_join("ready.new"), up.path_join("ready")) != OK:
		return "Не могу писать в папку с игрой"
	part = 1.0
	_turn(READY)
	return ""


## Файлы из описания версии. Пусто, если в нём что-то не так: чужому тексту не верим.
static func _files(m: Variant) -> Array:
	if not m is Dictionary or not m.get("files") is Array or not m.get("build") is float or not m.get("version") is String:
		return []
	var plain := RegEx.create_from_string("^[A-Za-z0-9._-]+$")
	if not plain.search(str(m.get("tag", ""))): return []
	var out := []
	for f: Variant in m.files:
		if not f is Dictionary: return []
		var e := {path = str(f.get("path", "")), name = str(f.get("name", "")), sum = str(f.get("sha256", "")), size = int(f.get("size", 0)), pack = int(f.get("pack", 0))}
		if not plain.search(e.name) or e.sum.length() != 64 or e.size <= 0 or e.size > MOST or e.pack <= 0 or e.pack > MOST: return []
		if e.path == "" or ":" in e.path or "\\" in e.path or e.path.begins_with("/"): return []
		for d: String in e.path.split("/"):
			if d in ["", ".", ".."]: return []
		out.append(e)
	return out


## Качает в память или в файл. Пусто, если не вышло.
func _fetch(url: String, to: String, most: int, tell := Callable()) -> PackedByteArray:
	var h := HTTPRequest.new()
	h.use_threads = true
	h.accept_gzip = false
	h.max_redirects = 8
	h.body_size_limit = most
	h.download_chunk_size = 1 << 18
	h.download_file = to
	if to == "": h.timeout = 20.0
	add_child(h)
	var out := []
	h.request_completed.connect(func(result: int, code: int, _head: PackedStringArray, body: PackedByteArray) -> void:
		out.append(body if result == HTTPRequest.RESULT_SUCCESS and code == 200 else PackedByteArray()))
	if h.request(url) == OK:
		var had := 0
		var still := 0.0
		while out.is_empty() and still < 30.0: # полминуты ни байта: связь пропала
			await get_tree().process_frame
			still += get_process_delta_time()
			if h.get_downloaded_bytes() != had:
				had = h.get_downloaded_bytes()
				still = 0.0
				if tell: tell.call(had)
	h.cancel_request()
	h.queue_free()
	return out[0] if out else PackedByteArray()


## Долгое в стороне от картинки.
func _aside(what: Callable) -> void:
	var id := WorkerThreadPool.add_task(what)
	while not WorkerThreadPool.is_task_completed(id):
		await get_tree().process_frame
	WorkerThreadPool.wait_for_task_completion(id)


static func _sum(path: String) -> String:
	return FileAccess.get_sha256(path) if FileAccess.file_exists(path) else ""


static func _unpack(zip: String, to: String, f: Dictionary) -> bool:
	if not FileAccess.file_exists(zip): return false
	var raw := FileAccess.get_file_as_bytes(zip)
	if raw.size() != f.pack: return false
	raw = raw.decompress(f.size, FileAccess.COMPRESSION_GZIP)
	if raw.size() != f.size: return false
	var w := FileAccess.open(to, FileAccess.WRITE)
	if w == null or not w.store_buffer(raw): return false
	w.close()
	return _sum(to) == f.sum


## Закрыть игру, подменить файлы и открыть снова. Зверя перед этим сохраняет main.
func restart() -> void:
	var start := _root.path_join("Ostov.exe" if OS.has_feature("windows") else "Ostov")
	if OS.create_process(start, ["--again"]) > 0:
		get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
		get_tree().quit()
	else:
		_turn(TROUBLE, "Закрой игру и открой Ostov.exe из её папки")


## Одной строкой для настроек.
func words() -> String:
	match state:
		OFF: return "Версия %s" % version if version else "Версия для разработки"
		ASKING: return "Версия %s. Спрашиваю, есть ли новая" % version
		LOADING: return "Качаю версию %s: %d %%" % [next, int(part * 100.0)]
		READY: return "Версия %s скачана. %s" % [next, news]
		TROUBLE: return "Версия %s. %s" % [version, why]
	return "Версия %s, самая новая" % version
