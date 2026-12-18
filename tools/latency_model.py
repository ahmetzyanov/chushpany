"""Модель задержки «нажал → своя моделька сдвинулась» для сетевой схемы Чушпанов.

Запуск: python3 tools/latency_model.py. Копирует логику src/net/mod.rs::drive_update (очередь кадров, acc, BUFFER, budget)
и сервер server/src/main.rs (такт 60 Гц, ввод берётся на ближайшем такте).
Сеть — TCP: кадры приходят по порядку (потерянный задерживает все следующие).
"""
import random
import statistics as st

STEP = 1000 / 60  # мс


def net_delay(rng, base, prof):
    d = base + rng.expovariate(1 / prof["jit"])
    if rng.random() < prof["spike_p"]:
        d += rng.uniform(*prof["spike"])
    return d


def run(prof, rtt=70, fps=60, buffer=3, predict=False, seconds=120, seed=1):
    rng = random.Random(seed)
    phase = rng.uniform(0, 1000 / fps)  # кадры клиента и такты сервера не совпадают по фазе
    one_way = rtt / 2
    frame = 1000 / fps
    n_ticks = int(seconds * 60)
    # кадры сервера: такт k рассылается в k*STEP, приходят по порядку (TCP)
    arrive, last = [], 0.0
    for k in range(n_ticks):
        a = max(last, k * STEP + net_delay(rng, one_way, prof))
        arrive.append(a)
        last = a
    # клиент: кадр экрана каждые `frame` мс; логика drive_update
    applied = [None] * n_ticks  # в какой кадр экрана сыгран такт k
    q, nxt, acc = [], 0, 0.0
    per_frame = []
    t = phase
    while t < seconds * 1000 - 2000:
        t += frame
        while nxt < n_ticks and arrive[nxt] <= t:
            q.append(nxt)
            nxt += 1
        acc += frame / 1000
        budget = 600 if len(q) > 2 * buffer else 3
        ran = 0
        while budget > 0:
            if not q:
                acc = min(acc, 1 / 60)
                break
            if acc < 1 / 60 and len(q) <= buffer:
                break
            acc = max(acc - 1 / 60, 0.0)
            k = q.pop(0)
            applied[k] = t
            budget -= 1
            ran += 1
        per_frame.append(ran)
    # нажатия в случайные моменты: снимаем ввод в следующем кадре, шлём, сервер кладёт в такт
    lat = []
    for _ in range(4000):
        press = rng.uniform(5000, seconds * 1000 - 5000)
        sample = ((press - phase) // frame + 1) * frame + phase  # PreUpdate следующего кадра
        if predict:
            lat.append(sample - press)
            continue
        at_srv = sample + net_delay(rng, one_way, prof)
        k = int(at_srv // STEP) + 1  # ближайший такт сервера после прихода
        if k < n_ticks and applied[k] is not None:
            lat.append(applied[k] - press)
    lat.sort()
    p = lambda x: lat[int(len(lat) * x)]
    hist = {n: per_frame.count(n) / len(per_frame) for n in sorted(set(per_frame))}
    return st.mean(lat), p(0.5), p(0.95), hist


PROFILES = {
    "кабель": {"jit": 1.5, "spike_p": 0.002, "spike": (10, 30)},
    "wifi": {"jit": 4.0, "spike_p": 0.02, "spike": (20, 80)},
}

if __name__ == "__main__":
    def avg(**kw):
        rs = [run(seed=s, **kw) for s in range(1, 9)]
        return tuple(sum(r[i] for r in rs) / len(rs) for i in range(3)) + (rs[0][3],)
    offline = avg(prof=PROFILES["кабель"], predict=True)
    print(f"без сети (ожидание кадра): avg {offline[0]:.0f} мс")
    for name, prof in PROFILES.items():
        for buf in (3, 2, 1):
            m, p50, p95, hist = avg(prof=prof, buffer=buf)
            print(f"{name:7s} RTT70 BUFFER={buf}: avg {m:5.1f}  p50 {p50:5.1f}  p95 {p95:5.1f} мс   тактов/кадр {hist}")
        for fps in (144,):
            m, p50, p95, hist = avg(prof=prof, fps=fps)
            print(f"{name:7s} RTT70 BUFFER=3 {fps}Гц: avg {m:5.1f} p95 {p95:5.1f}  тактов/кадр { {k: round(v, 2) for k, v in hist.items()} }")
    for rtt in (30, 70, 120):
        m, p50, p95, _ = avg(prof=PROFILES["кабель"], rtt=rtt)
        print(f"кабель RTT{rtt} BUFFER=3: avg {m:.0f} p95 {p95:.0f}")
    # самопроверка: без джиттера и с BUFFER=0 задержка ≈ RTT + полтакта + полкадра
    m, *_ = run({"jit": 0.001, "spike_p": 0, "spike": (0, 0)}, buffer=0)
    assert 70 + 8 < m < 70 + 8 + 2 * STEP, m
