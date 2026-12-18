"""Exporte les cartes du jeu HTML (repo velocite) en assets pour Bevy.

Usage : python3 tools/export_maps.py CHEMIN/velocite assets/maps [id ...]

Pour chaque carte : <id>.glb (décor fusionné, tel que three.js le construit)
et <id>.json (collisions et réglages : blocs, rampes, terrain, trampolines,
tyroliennes, eau, apparitions, cibles, thème).
"""
import functools, http.server, json, os, sys, threading
from playwright.sync_api import sync_playwright

src, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
only = sys.argv[3:]
os.makedirs(out, exist_ok=True)
EXPORTER = os.path.join(os.path.dirname(__file__), 'GLTFExporter.js')

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass
handler = functools.partial(Quiet, directory=src)
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
base = f'http://127.0.0.1:{srv.server_port}/'

HOOK = """window.__X = { buildMap, mapRoot, BOXES, RAMPS, PADS, ZIPS, WATER, MAPS, groundMesh, S,
  get TERRAIN() { return TERRAIN }, get MAP_LIM() { return MAP_LIM }, get MAP_GRAV() { return MAP_GRAV }, GROUND_OF };
requestAnimationFrame(frame);
})();"""

DUMP = """async (id) => {
  const X = window.__X; X.buildMap(id);
  const v = p => [p.x, p.y, p.z], m = X.MAPS[id], T = X.TERRAIN;
  const terr = t => ({ x0: t.x0, z0: t.z0, cell: t.cell, n: t.n, h: Array.from(t.h, x => Math.round(x * 1000) / 1000) });
  const data = {
    id, lim: X.MAP_LIM, grav: X.MAP_GRAV, water: !!m.water, noGround: !!m.noGround, ground: X.GROUND_OF[id] || 'sand',
    theme: m.theme, spawns: m.spawns || [], dummies: m.dummies || [],
    boxes: X.BOXES.filter(b => !b.ground).map(b => [...v(b.min), ...v(b.max)]),
    ramps: X.RAMPS.map(r => ({ x0: r.x0, x1: r.x1, z0: r.z0, z1: r.z1, axis: r.axis, hi: r.hi, hLow: r.hLow, hHigh: r.hHigh })),
    pads: X.PADS.map(p => p.pos ? v(p.pos) : [p.x, p.y, p.z]),
    zips: X.ZIPS.map(z => [...v(z.a), ...v(z.b)]),
    waterVol: X.WATER.map(w => w.min ? [...v(w.min), ...v(w.max)] : w),
    terrain: T ? (T.list ? T.list.map(terr) : [terr(T)]) : [],
  };
  // le sol de base (grand plan texturé) fait partie du décor exporté
  // clone() recopie userData par JSON : on le vide avant (cycles sur certaines cartes)
  X.mapRoot.traverse(o => { o.userData = {}; });
  const root = new THREE.Group();
  root.add(X.mapRoot.clone(true));
  if (X.groundMesh.visible) root.add(X.groundMesh.clone());
  root.traverse(o => {
    if (o.isSprite || o.isPoints) o.visible = false;
    o.userData = {}; // peut contenir des cycles : l'exporteur les sérialise
    if (o.geometry) o.geometry.userData = {};
    // Lambert/Phong : l'exporteur les rendrait à moitié métalliques ; on les convertit en mat non métallique
    if (o.material && !Array.isArray(o.material) && (o.material.isMeshLambertMaterial || o.material.isMeshPhongMaterial)) {
      const m = o.material;
      o.material = new THREE.MeshStandardMaterial({ color: m.color, map: m.map, vertexColors: m.vertexColors, transparent: m.transparent, opacity: m.opacity, side: m.side, emissive: m.emissive, emissiveMap: m.emissiveMap, alphaTest: m.alphaTest, roughness: 1, metalness: 0 });
    }
    for (const m of [].concat(o.material || [])) { m.userData = {}; for (const k in m) if (m[k] && m[k].isTexture) m[k].userData = {}; }
  });
  const glb = await new Promise(res => new THREE.GLTFExporter().parse(root, res, { binary: true, onlyVisible: true, maxTextureSize: 1024 }));
  let s = ''; const u = new Uint8Array(glb);
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode.apply(null, u.subarray(i, i + 0x8000));
  return { data, glb: btoa(s) };
}"""

with sync_playwright() as p:
    b = p.chromium.launch(args=['--use-gl=swiftshader', '--enable-webgl', '--ignore-gpu-blocklist'])
    pg = b.new_page(viewport={'width': 640, 'height': 360})
    pg.add_init_script("try{localStorage.setItem('velocite_seenVer','\"9999\"');localStorage.setItem('velocite_intro','\"off\"')}catch(e){}")

    def patch(route):
        r = route.fetch(); body = r.text()
        assert body.count('requestAnimationFrame(frame);\n})();') == 1
        route.fulfill(response=r, body=body.replace('requestAnimationFrame(frame);\n})();', HOOK))
    pg.route(base + 'index.html', patch)
    pg.goto(base + 'index.html')
    pg.wait_for_function('() => window.__X', timeout=60000)
    pg.add_script_tag(path=EXPORTER)
    ids = only or [k for k in pg.evaluate('() => Object.keys(window.__X.MAPS)') if not os.path.exists(f'{out}/{k}.json')]
    for mid in ids:
        r = pg.evaluate(DUMP, mid)
        import base64
        open(f'{out}/{mid}.glb', 'wb').write(base64.b64decode(r['glb']))
        json.dump(r['data'], open(f'{out}/{mid}.json', 'w'), separators=(',', ':'))
        d = r['data']
        print(mid, f"glb {os.path.getsize(f'{out}/{mid}.glb') // 1024} Ko", len(d['boxes']), 'blocs', len(d['ramps']), 'rampes', len(d['terrain']), 'terrain', flush=True)
    b.close()
