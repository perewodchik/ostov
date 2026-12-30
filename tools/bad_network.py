#!/usr/bin/env python3
"""Плохая домашняя сеть: пересылает UDP с задержкой и потерями.
   bad_network.py ПОРТ_СЛУШАТЬ ПОРТ_ИГРЫ [задержка_мс] [потери_%]"""
import heapq, random, select, socket, sys, time

listen, game = int(sys.argv[1]), int(sys.argv[2])
delay = float(sys.argv[3]) / 1000 if len(sys.argv) > 3 else 0.1
loss = float(sys.argv[4]) / 100 if len(sys.argv) > 4 else 0.05
front = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
front.bind(("127.0.0.1", listen))
back, queue, n = {}, [], 0
random.seed(1)
while True:
    now = time.time()
    while queue and queue[0][0] <= now:
        _, _, sock, data, to = heapq.heappop(queue)
        sock.sendto(data, to)
    wait = max(0.0, queue[0][0] - now) if queue else 0.5
    for s in select.select([front, *(b for b, _ in back.values())], [], [], wait)[0]:
        try:
            data, src = s.recvfrom(65536)
        except ConnectionError:
            continue
        n += 1
        if s is front:
            if src not in back:
                b = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                b.bind(("127.0.0.1", 0))
                back[src] = (b, src)
            out, to = back[src][0], ("127.0.0.1", game)
        else:
            out, to = front, next(c for b, c in back.values() if b is s)
        if random.random() >= loss:
            heapq.heappush(queue, (time.time() + delay * random.uniform(0.5, 1.0), n, out, data, to))
