"""Плавность по сети: разбор записи кадров клиента (CHUSHPANY_TRACE=1, строки `TRACE …` в логе).

    python3 tools/jerk.py c0.log [c1.log …]

Считает, что видно глазом у своего чушпана и у первого чужого:
* назад — свой сдвинулся против нажатой стрелки;
* без нажатия ехал — ничего не нажато, а он едет (бывает и законно: лёд, толчок);
* стоял при нажатии — стрелка зажата, а он стоит (стена, оглушение, заставка);
* посреди хода — стрелка та же семь кадров подряд и за них он проехал не меньше пикселя игры;
  там: замирал — в этом кадре стоит (кадр-повтор: на 240 Гц без сглаживания три из четырёх),
  рывок — сдвиг за кадр вдвое больше среднего за семь кадров и не меньше полупикселя игры;
* чужой прыгал — чужой за кадр сдвинулся больше, чем на два шага бега;
* дрожь — туда-обратно-туда за три кадра: так законное движение не ходит, это дёрганье.
"""
import sys

for path in sys.argv[1:]:
    rows = []
    for line in open(path, errors="ignore"):
        i = line.find("TRACE ")
        if i < 0:
            continue
        p = line[i + 6:].split()
        # время мс, такт, нажатие x y, показан x y, разворот, настоящее x y, чужой x y
        rows.append((float(p[0]), float(p[2]), float(p[4]), int(p[6]), float(p[9]), float(p[10])))
    if len(rows) < 10:
        print(path, "нет записи (CHUSHPANY_TRACE=1?)")
        continue
    pairs = [(a, b) for a, b in zip(rows, rows[1:]) if b[0] - a[0] <= 100]  # дальше — загрузка сцены
    back = after = flips = stall = held = 0
    steps = []  # (сдвиг, стрелка) по кадрам подряд
    for a, b in pairs:
        d, dir = b[2] - a[2], b[1]
        if abs(d) > 12:
            continue  # смена сцены
        back += dir != 0 and d * dir < -0.5
        after += dir == 0 and a[1] == 0 and abs(d) >= 0.5
        flips += b[3] != a[3] and not (dir != 0 and (dir < 0) == bool(b[3]))
        if dir != 0 and a[1] == dir:
            held += 1
            stall += abs(d) < 0.05
        steps.append((abs(d), dir if a[1] == dir else 0))
    freeze = burst = mid_n = 0
    for i in range(3, len(steps) - 3):
        d, dir = steps[i]
        win = steps[i - 3:i + 4]
        way = sum(s[0] for s in win)
        if dir == 0 or way < 1 or any(s[1] != dir or s[0] > 12 for s in win):
            continue
        mid_n += 1
        freeze += d < 0.05
        burst += d >= 2 * way / 7 and d - way / 7 >= 0.5
    hz = (len(rows) - 1) / max(rows[-1][0] - rows[0][0], 1) * 1000
    jumps = sum(1 for a, b in pairs if 2.5 < ((b[4] - a[4]) ** 2 + (b[5] - a[5]) ** 2) ** 0.5 < 12)

    def wobble(col):
        ds = [b[col] - a[col] for a, b in pairs]
        return sum(1 for x, y, z in zip(ds, ds[1:], ds[2:]) if 0.5 <= min(abs(x), abs(y), abs(z)) and max(abs(x), abs(y), abs(z)) < 12 and x * y < 0 and y * z < 0)

    pc = lambda n, of: f"{n} ({100 * n / max(of, 1):.1f}%)"
    print(f"{path}: кадров {len(rows)} (~{hz:.0f} Гц) | назад {back} | без нажатия ехал {after} | развороты не по нажатию {flips} | "
          f"стоял при нажатии {stall} | посреди хода {mid_n}: замирал {pc(freeze, mid_n)}, рывков {pc(burst, mid_n)} | "
          f"чужой прыгал {jumps} | дрожь своего {wobble(2)}, чужого {wobble(4)}")
