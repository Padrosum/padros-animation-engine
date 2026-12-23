"""tests/reference.json dosyasını orijinal Python motorundan üretir.

Kullanım: ORIJINAL/.venv/bin/python tests/reference.py ORIJINAL_KLASÖR > tests/reference.json
Her kurucu için köşe/dizin sayısı ve sıraya duyarlı ağırlıklı sütun toplamları yazılır.
"""
import json, sys
import numpy as np
sys.path.insert(0, sys.argv[1])
from engine.animation import walk, steps
from engine.camera import Shot, project, metrics
from engine.characters import pose
from engine.characters import presets
from engine.core import Mesh, V, rot, tilt, roll
from engine.effects import Air, slab
from engine.environments import bank, bell, bridge, frost, house, lantern, pine, terrain, tower

# Bilerek ayrılan tek yer: orijinalde aynı düzlemde titreyen çatı katmanları burada kademelidir.
box = Mesh.box
def stepped(self, p, size, k, c=0, R=np.eye(3)):
    if k in (45, 24) and R[0, 1] != 0:
        size = np.asarray(size, float) + V(0, 0, .03 if k == 45 else .06)
    box(self, p, size, k, c, R)
Mesh.box = stepped

def sig(a):
    a = np.asarray(a, "f4").astype(float)
    w = 1 + np.sin(np.arange(len(a)) * 0.37)
    return [float(x) for x in (a * w[:, None]).sum(0)]

def mesh(f):
    m = Mesh(); m.eye = V(2, 2.4, 6); m.air = Air()
    r = f(m)
    v, i = m.pack()
    d = dict(vertices=len(v), indices=len(i), index_sum=int(i.astype(np.int64).sum()), columns=sig(v))
    if m.contacts: d["soles"] = np.array(m.soles).ravel().tolist()
    if isinstance(r, tuple): d["head"] = [*r[0].tolist(), *r[1].ravel().tolist()]
    return d

out = {"mesh": {}, "air": {}}
g = out["mesh"]
ax = np.linspace(-20, 20, 21)
g["terrain"] = mesh(lambda m: terrain(m, ax, ax, lambda x, z: np.maximum(-z - 3, 0) * (0.15 + 0.07 * np.sin(x * 0.48 + z * 0.2))))
g["pine"] = mesh(lambda m: pine(m, V(1, 0, 2), 6, 3))
g["bank"] = mesh(lambda m: bank(m, V(1, 0, 2), (1.6, .64, 1.3)))
g["frost"] = mesh(lambda m: frost(m, V(1, 0, 2), .4))
g["lantern"] = mesh(lambda m: lantern(m, V(1, 0, 2)))
g["house"] = mesh(lambda m: (house(m, V(1, 0, 2), 9, 7, .7), None)[1])
g["shop"] = mesh(lambda m: (house(m, V(1, 0, 2), 8, 7, .3, True), None)[1])
g["bell"] = mesh(lambda m: bell(m, V(1, 0, 2), True))
g["tower"] = mesh(lambda m: tower(m, V(1, 0, 2)))
g["bridge"] = mesh(lambda m: bridge(m, V(1, 0, 2)))
g["slab"] = mesh(lambda m: [slab(m, i, V(1, i, 2), V(.4, .1, .2), rot(.3) @ tilt(.2) @ roll(.1)) for i in (0, 7, 128)] and None)
for name in "skier guest fur gunner mayor owner waiter baker driver flat bowler brim dew pip ren".split():
    s = getattr(presets, name)
    g["pose:" + name] = mesh(lambda m: pose(m, 1.37, s, V(.3, 0, -.4), yaw=.6, turn=-.5, nod=.2, lean=.05, bank=.03))
    g["walk:" + name] = mesh(lambda m: walk(m, 1.37, s, V(-3, 0, 0), 1.1, stride=.81, cadence=2.2, turn=-.3, wave=.4))
g["run:dew"] = mesh(lambda m: walk(m, 1.37, presets.dew, V(-3, 0, 0), 1.1, running=True, expression="sad"))

def air(f):
    a = Air(); f(a); p = a.pack(); return dict(rows=len(p), columns=sig(p))
out["air"]["snow"] = air(lambda a: a.snow(V(2, 2.4, 6), 1.37))
out["air"]["powder"] = air(lambda a: a.powder(V(1, 2, 3), .4, 1.28))
out["air"]["smoke"] = air(lambda a: a.smoke(V(1, 2, 3), 1.37, 1.2))
out["air"]["breath"] = air(lambda a: a.breath(V(1, 2, 3), rot(.4), 1.37))
s = Shot("x", 0, [(0, (-.7, 2.4, 6.8), (-3, 1.8, 0), 52), (2.3, (2.75, 1.94, 5.55), (.12, 1.92, 1.8), 56, -2), (4.6, (5.98, 2.45, 6.53), (3.36, 2.37, 3.54), 49, 1)], sd=.29)
out["camera"] = []
for t in np.linspace(-.2, 4.7, 12):
    eye, B, lens, vp, focus = project(s.spline(t))
    out["camera"].append(dict(t=t, eye=eye.tolist(), basis=B.ravel().tolist(), lens=float(lens), focus=float(focus), vp=vp[[0, 1, 3]].ravel().tolist()))
out["metrics"] = {k: float(v) for k, v in metrics(s, np.arange(135) / 30).items()}
out["random"] = np.random.default_rng(42).random(4).tolist()
out["random_f32"] = np.random.default_rng(42).random(5, dtype="f4").astype(float).tolist()
json.dump(out, sys.stdout, indent=1)
