// ===== Real 3D cities: Google Photorealistic 3D Tiles, with the player's own key =====
// Off unless the player turns it on in Settings and pastes their own Google Maps API key. The key stays in this
// browser (local storage) and is only sent to Google. The 3D Tiles library is loaded from this site only then.
// Google's tiles sit on the WGS84 ellipsoid and this world is a sphere, so they are fitted to it around the plane
// (same latitude and longitude, same metres), then raised or lowered until their ground meets this world's ground.
// While they are shown, the game's own photos, roads, buildings and names are hidden: Google's 3D is shown with
// Google's logo and data credits, as Google asks, and not mixed with other maps.
const Real3D = (() => {
  const LIB = './vendor/tiles3d-0.3.46.module.js', DRACO = './vendor/draco/';
  const LOGO = 'https://maps.gstatic.com/mapfiles/api-3/images/google_white5_hdpi.png';
  const A = 6378137, F = 1 / 298.257223563, E2 = F * (2 - F);
  const st = { status: 'off', msg: '', tiles: null, auth: null, key: '', offset: 0, calibrated: false, ref: null, shown: false, rootOk: false };
  const light = new THREE.Color(1, 1, 1), base = new THREE.Matrix4(), mE = new THREE.Matrix4(), mS = new THREE.Matrix4(), mG = new THREE.Matrix4();
  const wanted = () => settings.real3d === 'on' && typeof settings.gkey === 'string' && settings.gkey.trim().length > 10 && !params.has('offline');
  // the credits Google asks for: its logo and the data providers of the tiles in view
  const credit = document.createElement('div');
  credit.id = 'g3dCredit'; credit.hidden = true;
  credit.innerHTML = '<img alt="Google" referrerpolicy="no-referrer"><span></span>';
  document.body.appendChild(credit);
  const setStatus = (s, msg = '') => {
    st.status = s; st.msg = msg;
    const el = document.getElementById('real3dStatus');
    if (el) el.textContent = s === 'off' ? (settings.real3d === 'on' ? 'Paste your key to turn it on.' : '') : s === 'loading' ? 'Starting Google 3D…' : s === 'ok' ? 'Google 3D is on.' : msg;
  };

  // the ellipsoid's own east/up/south frame at a place, and how its metres map onto this sphere there
  function rebase() {
    const { lat, lon } = st.ref, p = lat * DEG, l = lon * DEG, sp = Math.sin(p), cp = Math.cos(p), w = 1 - E2 * sp * sp, N = A / Math.sqrt(w);
    const b = Geo.basis(lat, lon), P = [N * cp * Math.cos(l), N * cp * Math.sin(l), N * (1 - E2) * sp];
    mE.set(b.e[0], b.u[0], b.s[0], P[0], b.e[1], b.u[1], b.s[1], P[1], b.e[2], b.u[2], b.s[2], P[2], 0, 0, 0, 1).invert();
    mS.makeScale(R_EARTH / N, 1, R_EARTH / (A * (1 - E2) / (w * Math.sqrt(w))));
    geoMatrix(lat, lon, st.offset, 0, mG);
    base.multiplyMatrices(mG, mS).multiply(mE); // ellipsoid ECEF → this world's ECEF, near the reference place
  }

  async function start() {
    stop();
    if (!wanted()) { setStatus('off'); return; }
    const key = st.key = settings.gkey.trim();
    setStatus('loading');
    let L;
    try { globalThis.__flysimTHREE = THREE; L = await import(LIB); }
    catch { setStatus('failed', 'The 3D tiles library did not load. Check the internet connection.'); return; }
    if (st.key !== key || !wanted()) return;
    const tiles = new L.TilesRenderer();
    const auth = new L.GoogleCloudAuthPlugin({ apiToken: key, autoRefreshToken: true, logoUrl: LOGO });
    const fetchData = auth.fetchData.bind(auth);
    auth.fetchData = async (uri, opt) => { // the first request: keep Google's reason if it refuses the key
      if (st.rootOk || !/\/3dtiles\/root\.json$/.test(new URL(uri).pathname)) return fetchData(uri, opt);
      const res = await fetch(uri, opt);
      if (res.ok) st.rootOk = true;
      else {
        let why = '';
        try { why = (await res.clone().json())?.error?.message || ''; } catch { }
        setStatus('refused', `Google refused the key (${res.status}${why ? ': ' + String(why).slice(0, 180) : ''}). Check that the Map Tiles API is turned on for it and billing is set up.`);
      }
      return res;
    };
    tiles.registerPlugin(auth);
    const draco = new L.DRACOLoader(); draco.setDecoderPath(DRACO);
    tiles.registerPlugin(new L.GLTFExtensionsPlugin({ dracoLoader: draco }));
    tiles.registerPlugin(new L.UnloadTilesPlugin());
    tiles.errorTarget = settings.quality === 'low' ? 70 : settings.quality === 'high' ? 24 : 40;
    tiles.lruCache.minSize = 600; tiles.lruCache.maxSize = 1200;
    tiles.setCamera(camera); tiles.setResolutionFromRenderer(camera, renderer);
    // photos of the real world: drawn as they are (their light is in the photo), darker at night
    tiles.addEventListener('load-model', ({ scene: s }) => s.traverse(o => {
      if (!o.isMesh || !o.material) return;
      const old = o.material, m = new THREE.MeshBasicMaterial({ map: old.map || null, fog: true });
      m.color = light; o.material = m; old.dispose();
    }));
    tiles.group.matrixAutoUpdate = false; tiles.group.name = 'google 3d';
    tiles.group.visible = false;
    scene.add(tiles.group);
    Object.assign(st, { tiles, auth, draco, calibrated: false, ref: null, offset: 0 });
  }
  function stop() {
    if (st.tiles) { scene.remove(st.tiles.group); st.tiles.dispose(); st.draco?.dispose(); }
    Object.assign(st, { tiles: null, auth: null, draco: null, shown: false, calibrated: false, rootOk: false });
    credit.hidden = true;
  }

  // lining up the heights: rays straight down. Near an airport they land on its runways, which are flat and bare
  // in both worlds (the middle value of a few); elsewhere around the plane, where the low hits are the ground
  // and the high ones roofs and treetops (the second lowest of a dozen).
  const ray = new THREE.Raycaster(), o3 = new THREE.Vector3(), d3 = new THREE.Vector3(), gg = { lat: 0, lon: 0, h: 0 }, gTmp = { h: 0, water: false, z: 0 };
  const hits = [];
  let diffs = [], probeAt = 0, onRunway = false;
  ray.firstHitOnly = true;
  function nearRunway(g) {
    let best = null, bd = 6000;
    for (const a of AirportScene.active.values()) for (const r of a.rws) {
      const l = Airports.local(r.rw, g.lat, g.lon), d = Math.hypot(Math.max(0, Math.abs(l.along) - r.rw.len / 2), l.cross);
      if (d < bd) { bd = d; best = r.rw; }
    }
    return best;
  }
  function probe(at) {
    const rw = nearRunway(Frame.toGeo(at, gg));
    if (!!rw !== onRunway) { onRunway = !!rw; diffs = []; }
    let lat, lon, h;
    if (rw) {
      const along = (Math.random() - 0.5) * rw.len * 0.8, pt = Airports.pointAt(rw, along, (Math.random() - 0.5) * rw.width * 0.5);
      lat = pt.lat; lon = pt.lon; h = Airports.elevAt(rw, along) + 0.05;
    } else {
      o3.set(at.x + (Math.random() - 0.5) * 1000, at.y, at.z + (Math.random() - 0.5) * 1000);
      Frame.toGeo(o3, gg);
      const ground = Terrain.heightAt(gg.lat, gg.lon, gTmp);
      if (ground.z < 11) return; // only where this world's ground is detailed
      lat = gg.lat; lon = gg.lon; h = ground.h;
    }
    Frame.fromGeo(lat, lon, h + 2500, o3); Frame.upAt(o3, d3).negate();
    ray.set(o3, d3); ray.far = 6000;
    hits.length = 0; st.tiles.raycast(ray, hits);
    if (!hits.length) return;
    diffs.push(Frame.toGeo(hits[0].point, gg).h - h);
    if (diffs.length < (rw ? 7 : 12)) return;
    diffs.sort((a, b) => a - b);
    const d = rw ? diffs[3] : diffs[1]; st.last = { runway: !!rw, diffs: diffs.map(Math.round) }; diffs = [];
    if (!st.calibrated) { st.offset -= d; st.calibrated = true; } else st.offset -= clamp(d, -3, 3) * 0.5;
    rebase();
  }

  function update(time, at) {
    if (wanted() !== !!st.tiles && st.status !== 'loading' && st.status !== 'refused' && st.status !== 'failed') start();
    const T = st.tiles;
    if (!T) { show(false); return; }
    const g = Frame.toGeo(at, gg);
    const moved = st.ref ? Geo.dist(st.ref.lat, st.ref.lon, g.lat, g.lon) : Infinity;
    if (moved > 3000) {
      if (moved > 50e3) { st.calibrated = false; diffs = []; } // a new place: line the ground up again before showing it
      st.ref = { lat: g.lat, lon: g.lon }; rebase();
    }
    T.group.matrix.multiplyMatrices(earth.matrix, base); T.group.matrixWorldNeedsUpdate = true;
    T.group.updateMatrixWorld(); // (the tiles' own group only touches the tiles when this matrix changed)
    T.setResolutionFromRenderer(camera, renderer);
    camera.updateMatrixWorld();
    T.update();
    if (T.rootLoadingState === -1) { if (st.status !== 'refused') setStatus('refused', 'Google 3D could not start. Check the key and that the Map Tiles API is enabled for it.'); stop(); return; }
    if (T.root && st.status === 'loading') setStatus('ok');
    // a few rays a second until the ground lines up, then now and then
    if (T.root && time - probeAt > (st.calibrated ? 0.5 : 0.05)) { probeAt = time; probe(at); }
    show(st.calibrated && T.visibleTiles.size > 0);
    light.setScalar(0.1 + 0.9 * smooth(-8, 12, Env.sunEl));
  }
  let creditAt = 0, was = null, apCount = -1;
  function show(on) {
    st.shown = on;
    if (st.tiles) st.tiles.group.visible = on;
    if (on) { Terrain.scenery.visible = false; OSM.root.visible = false; }
    if (on !== was || AirportScene.active.size !== apCount) {
      was = on; apCount = AirportScene.active.size;
      Terrain.group.visible = !on;
      for (const a of AirportScene.active.values()) a.group.traverse(o => { if (o.isMesh) o.visible = !on; }); // the real runways are in the photos; their lights stay
      credit.hidden = !on;
      const own = document.getElementById('credits'); // this game's own map credits: not shown with Google's 3D
      if (own) own.style.visibility = on ? 'hidden' : '';
    }
    if (on && performance.now() - creditAt > 1000) {
      creditAt = performance.now();
      const txt = st.tiles.getAttributions([]).filter(a => a.type === 'string').map(a => a.value).join(' '), img = credit.firstChild;
      if (img.getAttribute('src') !== LOGO) img.src = LOGO;
      credit.lastChild.textContent = txt;
      credit.style.bottom = Math.max(6, innerHeight - (Game.state === 'flying' ? Panel.top : innerHeight) + 6) + 'px'; // above the instruments
    }
  }
  return {
    update, restart: () => { setStatus('off'); stop(); }, status: st,
    get shown() { return st.shown; },
  };
})();
