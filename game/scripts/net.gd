class_name Net
extends Node
# Домашняя сеть. Хозяин держит игру и пересылает тела остальным.
# Гость сам спрашивает сеть «есть тут кто?», хозяин отвечает только ему:
# так брандмауэр спрашивает разрешение лишь у хозяина.

signal games_changed
signal joined(slot: int)
signal left(reason: String)
signal body_came(slot: int, bytes: PackedByteArray)
signal step_came(slot: int, step: Dictionary)
## Хозяин сказал, который час и какая погода.
signal sky_came(hour: float, kind: int, runs: bool)
signal cry_came(slot: int, what: int)
## У соседа что-то в лапах: 0 пусто, 1 рыба, 2 и дальше игрок, 6 сам вырвался.
signal hold_came(slot: int, what: int)
## Чужой удар: `kind` это blow, bite или hit.
signal strike_came(slot: int, m: Dictionary)
## Сосед появился на берегу: m.rise говорит как, см. Birth.
signal rise_came(slot: int, m: Dictionary)
## Снимок зверей от хозяина: часы и числа, см. `flat` в crates/bridge/src/life.rs.
signal herd_came(ms: int, seen: PackedFloat32Array)
signal larder_came(rev: int, foods: Array)
signal deed_came(d: Dictionary)
## Гость просит хозяина: съесть, угостить, ударил зверя.
signal plea_came(slot: int, p: Dictionary)
## Мяч: от гостя «я толкнул», от хозяина «он вот где». Игра: во что играем все вместе. Забег: кто-то пробежал.
signal ball_came(slot: int, m: Dictionary)
signal play_came(m: Dictionary)
signal ran_came(slot: int, run: int, time: float)
## Хозяину: вошёл гость, ему нужно рассказать, что уже есть в мире.
signal arrived(slot: int)
signal player_gone(slot: int)
signal players_changed

const PORT := 47810
const FIND := 47811
const SEND_EVERY := 0.05

enum { ALONE, HOST, JOINING, GUEST }
## Бегает сам: по земле, в прыжке, летит. 0 и 4 это лепит: ещё в яйце или спит, где оставили.
const ASHORE := [1, 2, 3]

var state := ALONE
var slot := 0
## Найденные игры: адрес -> {name, players, seen}
var games := {}
## Адреса, где отвечает другая версия игры.
var strangers := {}
var port := PORT

var _peer: ENetMultiplayerPeer
var _finder := PacketPeerUDP.new()
var _door: PacketPeerUDP
var _slots := {} # номер соединения -> камень
var _bodies := {} # камень -> {rev, body}
var _rev := 0
var _dirty := false
var _mine := PackedByteArray()
var _since_send := 0.0
var _since_seek := 9.0
var _join_time := 0.0
var _step := [] # где я сейчас
var _step_in := 0.0
var _where := {} # камень -> последнее место, чтобы не верить удару через весь берег
var _pleas := {} # камень -> [с какого мига считаем, сколько просьб]
var _blows := {} # камень -> когда бил и сколько раз с тех пор попал


func _ready() -> void:
	_finder.set_broadcast_enabled(true)
	_finder.bind(0)


func players() -> int:
	return 1 if state == ALONE else _bodies.size() + 1 if state == GUEST else _slots.size() + 1


## Своё тело изменилось. Уйдёт не чаще 20 раз в секунду, последнее уйдёт всегда.
func offer(body: PackedByteArray) -> void:
	if body != _mine:
		_mine = body
		_rev += 1
		_dirty = true


## Где я и куда бегу. Уходит 20 раз в секунду, а пока леплю на месте, раз в полсекунды:
## пропавшая посылка не страшна, следующая придёт сразу за ней.
func walk(at: Vector3, yaw: float, vel: Vector3, how: int) -> void:
	if _step and _step[3] != how:
		_step_in = 0.0
	_step = [at, yaw, vel, how]


## Ударил. Уходит надёжно: пропавший удар сосед бы не увидел совсем.
func blow(n: int, aim: Vector2) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.blow(slot, Time.get_ticks_msec(), n, aim))


## Укусил или клюнул.
func bite(n: int, aim: Vector2) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.bite(slot, Time.get_ticks_msec(), n, aim))


## Попал в игрока на камне `whom`.
func hit(whom: int, at: Vector3, push: Vector3, power: float) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.hit(slot, Time.get_ticks_msec(), whom, at, push, power))


## Зверь подал голос: соседу об этом надо узнать наверняка.
func cry(what: int) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.cry(slot, what))


## Появился на берегу: сосед увидит то же самое.
func rise(kind: int) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.rise(slot, Time.get_ticks_msec(), kind))


## Схватил, выпустил или вырвался.
func hold(what: int) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.hold(slot, what))


## Небо у всех одно: его рассылает хозяин.
func sky(hour: float, kind: int, runs: bool) -> void:
	if _peer and state == HOST:
		_send(0, Wire.sky(hour, kind, runs))


## Мир зверей считает этот компьютер: он хозяин или играет один.
func rules() -> bool:
	return state in [ALONE, HOST]


## Гости по местам.
func guests() -> Array:
	return _slots.values()


## Хозяин шлёт готовое: одному гостю или всем, если `to` меньше нуля.
func tell(bytes: PackedByteArray, to := -1, sure := true) -> void:
	if _peer == null or state != HOST:
		return
	if to < 0:
		_send(0, bytes, sure)
	elif _slots.find_key(to) != null:
		_send(_slots.find_key(to), bytes, sure)


## Гость толкнул мяч: где он теперь и как летит.
func kick(at: Vector3, vel: Vector3) -> void:
	if _peer and state == GUEST:
		_send(1, Wire.ball(slot, at, vel, 0, 0, 0, 0))


## Прошёл забег: пусть остальные знают время, которое надо побить.
func ran(run: int, time: float) -> void:
	if _peer and state in [HOST, GUEST]:
		_send(0 if state == HOST else 1, Wire.ran(slot, run, time))


## Гость просит хозяина.
func plea(p: Dictionary) -> void:
	if _peer and state == GUEST:
		var b := Wire.plea(slot, p)
		if b: _send(1, b)


func host() -> String:
	leave("")
	var p := ENetMultiplayerPeer.new()
	if p.create_server(port, 3) != OK:
		return "Не вышло открыть игру: порт %d занят. Возможно, она уже открыта в другом окне." % port
	_peer = p
	_door = PacketPeerUDP.new()
	if _door.bind(FIND) != OK:
		_door = null
	state = HOST
	slot = 0
	_peer.peer_connected.connect(_guest_came)
	_peer.peer_disconnected.connect(_guest_left)
	joined.emit(0)
	players_changed.emit()
	return ""


func join(address: String) -> String:
	leave("")
	var at := port
	if address.count(":") == 1:
		at = int(address.get_slice(":", 1))
		address = address.get_slice(":", 0)
	var p := ENetMultiplayerPeer.new()
	if address.is_empty() or p.create_client(address, at) != OK:
		return "Не понимаю адрес «%s». Он выглядит так: 192.168.1.20" % address
	_peer = p
	state = JOINING
	_join_time = 0.0
	players_changed.emit()
	return ""


func leave(reason: String) -> void:
	if state == ALONE:
		return
	if _peer:
		_peer.close()
	if _door:
		_door.close()
	_peer = null
	_door = null
	var others := _bodies.keys()
	_slots.clear()
	_bodies.clear()
	_where.clear()
	_blows.clear()
	_pleas.clear()
	state = ALONE
	slot = 0
	for s: int in others:
		player_gone.emit(s)
	left.emit(reason)
	players_changed.emit()


## Адреса этого компьютера в домашней сети: их вводят руками, если игра не нашлась сама.
static func home_addresses() -> PackedStringArray:
	var out := PackedStringArray()
	for a in IP.get_local_addresses():
		if a.begins_with("192.168.") or a.begins_with("10.") or (a.begins_with("172.") and int(a.get_slice(".", 1)) in range(16, 32)):
			out.append(a)
	return out


static func computer_name() -> String:
	for key in ["COMPUTERNAME", "HOSTNAME"]:
		if OS.get_environment(key):
			return OS.get_environment(key)
	return "Компьютер рядом"


func _process(dt: float) -> void:
	_answer_seekers()
	_seek(dt)
	if _peer == null:
		return
	_peer.poll()
	if state == JOINING:
		_join_time += dt
		if _join_time > 8.0:
			leave("Никто не ответил. Проверь, что игра открыта и оба компьютера в одной сети.")
			return
	if state in [JOINING, GUEST] and _peer.get_connection_status() == MultiplayerPeer.CONNECTION_DISCONNECTED:
		leave("Связь с хозяином пропала. Твоё тело осталось у тебя.")
		return
	while _peer and _peer.get_available_packet_count() > 0:
		var from := _peer.get_packet_peer()
		_take(from, _peer.get_packet())
	_since_send += dt
	if _dirty and _peer and state in [HOST, GUEST] and _since_send >= SEND_EVERY:
		_since_send = 0.0
		_dirty = false
		_send(0 if state == HOST else 1, Wire.body(slot, _rev, _mine))


	_step_in -= dt
	if _step and _peer and state in [HOST, GUEST] and _step_in <= 0.0:
		_step_in = 0.05 if _step[3] in ASHORE else 0.5
		_send(0 if state == HOST else 1, Wire.step(slot, Time.get_ticks_msec(), _step[0], _step[1], _step[2], _step[3]), false)


func _send(to: int, bytes: PackedByteArray, sure := true) -> void:
	if state == HOST and _slots.is_empty():
		return
	_peer.set_target_peer(to)
	_peer.transfer_mode = MultiplayerPeer.TRANSFER_MODE_RELIABLE if sure else MultiplayerPeer.TRANSFER_MODE_UNRELIABLE
	_peer.put_packet(bytes)


func _take(from: int, bytes: PackedByteArray) -> void:
	var m := Wire.open(bytes)
	match m.get("kind", ""):
		"welcome" when state == JOINING and from == 1:
			slot = m.you
			state = GUEST
			_dirty = true
			_since_send = 1.0
			joined.emit(slot)
			players_changed.emit()
		"body":
			# Гостю верим только про него самого: чей он, хозяин знает по соединению.
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot:
				return
			var old: Dictionary = _bodies.get(who, {})
			if old and m.rev <= old.rev:
				return
			_bodies[who] = {rev = m.rev, body = m.body}
			body_came.emit(who, m.body)
			if old.is_empty():
				players_changed.emit()
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.body(who, m.rev, m.body))
		"move":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies:
				return
			_where[who] = [m.at, m.how]
			step_came.emit(who, m)
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.step(who, m.ms, m.at, m.yaw, m.vel, m.how), false)
		"blow", "bite", "hit":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies or state == HOST and not _fair(who, m):
				return
			strike_came.emit(who, m)
			if state == HOST:
				var on := Wire.blow(who, m.ms, m.n, m.aim) if m.kind == "blow" else Wire.bite(who, m.ms, m.n, m.aim) if m.kind == "bite" else Wire.hit(who, m.ms, m.whom, m.at, m.push, m.power)
				for other: int in _slots:
					if other != from:
						_send(other, on)
		"cry":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies:
				return
			cry_came.emit(who, m.what)
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.cry(who, m.what))
		"rise":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies:
				return
			rise_came.emit(who, m)
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.rise(who, m.ms, m.rise))
		"hold":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies:
				return
			if state == HOST and m.what in range(2, 6):
				# хватают только того, кто рядом
				var there: Vector3 = _step[0] if m.what - 2 == slot else _where.get(m.what - 2, [Vector3.INF, 0])[0]
				if who not in _where or not there.is_finite() or there.distance_to(_where[who][0]) > 9.0:
					return
			hold_came.emit(who, m.what)
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.hold(who, m.what))
		"ball":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if state == HOST and (who not in _where or _where[who][1] not in ASHORE or (m.at as Vector3).distance_to(_where[who][0]) > 9.0):
				return # толкнуть можно только тот мяч, что рядом
			if state == HOST or from == 1: ball_came.emit(who, m)
		"play" when state == GUEST and from == 1:
			play_came.emit(m)
		"ran":
			var who: int = _slots.get(from, -1) if state == HOST else m.who
			if who < 0 or who == slot or who not in _bodies:
				return
			ran_came.emit(who, m.run, m.time)
			if state == HOST:
				for other: int in _slots:
					if other != from:
						_send(other, Wire.ran(who, m.run, m.time))
		"sky" when state == GUEST and from == 1:
			sky_came.emit(m.hour, m.sky, m.runs)
		"herd" when state == GUEST and from == 1:
			herd_came.emit(m.ms, m.seen)
		"larder" when state == GUEST and from == 1:
			larder_came.emit(m.rev, m.foods)
		"deed" when state == GUEST and from == 1:
			deed_came.emit(m.deed)
		"plea" when state == HOST:
			var who: int = _slots.get(from, -1)
			if who >= 0 and who in _bodies and _asks(who, m.plea):
				plea_came.emit(who, m.plea)
		"bye" when state == GUEST:
			_bodies.erase(m.who)
			player_gone.emit(m.who)
			players_changed.emit()
		"other_version":
			if state == JOINING:
				leave("На том компьютере другая версия игры. Обновите игру на обоих.")


## Хозяин проверяет чужой удар или укус: бьёт не чаще, чем умеют руки и рот вместе, и попадает только в тех, кто рядом.
func _fair(who: int, m: Dictionary) -> bool:
	if who not in _where or _where[who][1] not in ASHORE:
		return false # со стола редактора не бьют
	var last: Array = _blows.get(who, [-9999, 0, -9999])
	if m.kind != "hit":
		# по часам бившего: на плохой связи два честных удара приходят разом
		if absi(m.ms - last[2]) < 90:
			return false
		_blows[who] = [Time.get_ticks_msec(), 0, m.ms]
		return true
	last[1] += 1
	if last[1] > 4 or Time.get_ticks_msec() - last[0] > 2500:
		return false
	var there: Vector3 = _step[0] if m.whom == slot else _where.get(m.whom, [Vector3.INF, 0])[0]
	return there.is_finite() and there.distance_to(_where[who][0]) < 9.0


## Просьбы честного гостя: он на берегу, просит не чаще, чем успевают пальцы, и бьёт того, кто рядом.
func _asks(who: int, p: Dictionary) -> bool:
	if who not in _where or _where[who][1] not in ASHORE:
		return false
	var now := Time.get_ticks_msec()
	var n: Array = _pleas.get(who, [now, 0])
	if now - n[0] > 1000:
		n = [now, 0]
	n[1] += 1
	_pleas[who] = n
	return n[1] <= 15 and (p.plea != "hit" or (p.at as Vector3).distance_to(_where[who][0]) < 9.0)


func _guest_came(id: int) -> void:
	var free := [1, 2, 3].filter(func(s: int) -> bool: return s not in _slots.values())
	if free.is_empty():
		_peer.disconnect_peer(id)
		return
	_slots[id] = free[0]
	_send(id, Wire.welcome(free[0]))
	_send(id, Wire.body(0, _rev, _mine))
	for who: int in _bodies:
		_send(id, Wire.body(who, _bodies[who].rev, _bodies[who].body))
	arrived.emit(free[0])
	players_changed.emit()


func _guest_left(id: int) -> void:
	if id not in _slots:
		return
	var who: int = _slots[id]
	_slots.erase(id)
	_bodies.erase(who)
	for other: int in _slots:
		_send(other, Wire.bye(who))
	player_gone.emit(who)
	players_changed.emit()


func _answer_seekers() -> void:
	while _door and _door.get_available_packet_count() > 0:
		var m := Wire.open(_door.get_packet())
		if m.get("kind", "") in ["seek", "other_version"]:
			_door.set_dest_address(_door.get_packet_ip(), _door.get_packet_port())
			_door.put_packet(Wire.here(computer_name(), players()))


func _seek(dt: float) -> void:
	if state != ALONE:
		return
	_since_seek += dt
	if _since_seek > 1.0:
		_since_seek = 0.0
		# Общий широковещательный адрес уходит только в одну сетевую карту, а у компьютера
		# с VPN или виртуальными машинами их несколько. Поэтому спрашиваем каждую.
		var ask := {"255.255.255.255": 1, "127.0.0.1": 1}
		for a in home_addresses():
			ask[a.get_slice(".", 0) + "." + a.get_slice(".", 1) + "." + a.get_slice(".", 2) + ".255"] = 1
		for a: String in ask:
			_finder.set_dest_address(a, FIND)
			_finder.put_packet(Wire.seek())
		for a: String in games.keys():
			if Time.get_ticks_msec() - games[a].seen > 3500:
				games.erase(a)
				games_changed.emit()
	while _finder.get_available_packet_count() > 0:
		var m := Wire.open(_finder.get_packet())
		var ip := _finder.get_packet_ip()
		if m.get("kind", "") == "here":
			# одна и та же игра отвечает с нескольких адресов: свой компьютер нужен один раз
			var twin := ""
			for a: String in games:
				if a != ip and games[a].name == m.name:
					twin = a
			if twin:
				games[twin].seen = Time.get_ticks_msec()
				continue
			var fresh: bool = ip not in games or games[ip].players != m.players
			games[ip] = {name = m.name, players = m.players, seen = Time.get_ticks_msec()}
			if fresh:
				games_changed.emit()
		elif m.get("kind", "") == "other_version" and ip not in strangers:
			strangers[ip] = m.version
			games_changed.emit()
