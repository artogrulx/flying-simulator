'use strict';
// Keeps the game's own files (the page and its libraries) up to date without a new installer.
// The program ships with a copy in resources (game/). When it starts it asks the game's site for content.json,
// downloads only the files whose checksum changed into the user's data folder, and uses them from the next start.
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { app, net } = require('electron');

const MAX_FILE = 64 * 1024 * 1024;
const safeName = n => /^[A-Za-z0-9._\-/]+$/.test(n) && !n.split('/').some(part => part === '' || part === '.' || part === '..');
const sha256 = data => crypto.createHash('sha256').update(data).digest('hex');
const readJSON = file => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } };

// 1.2.3 against 1.10.0
function compareVersions(a, b) {
  const x = String(a).split('.').map(n => parseInt(n, 10) || 0), y = String(b).split('.').map(n => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(x.length, y.length); i++) { const d = (x[i] || 0) - (y[i] || 0); if (d) return d < 0 ? -1 : 1; }
  return 0;
}

class Content {
  constructor(site) {
    this.site = site;
    this.bundled = path.join(__dirname, 'game');
    this.base = path.join(app.getPath('userData'), 'content');
    this.dir = null;
    const bundledList = readJSON(path.join(this.bundled, 'content.json'));
    this.id = bundledList ? bundledList.content : '';
    // downloaded files only count for the program version that downloaded them
    const cur = readJSON(path.join(this.base, 'current.json'));
    if (cur && cur.shell === app.getVersion() && safeName(String(cur.id)) && fs.existsSync(path.join(this.base, cur.id, '.complete'))) {
      this.dir = path.join(this.base, cur.id);
      this.id = cur.id;
    }
  }

  // folders to look in, newest first
  roots() { return this.dir ? [this.dir, this.bundled] : [this.bundled]; }

  async fetchBytes(url, limit) {
    const res = await net.fetch(url, { cache: 'no-store', signal: AbortSignal.timeout(45000) });
    if (!res.ok) throw new Error(`${res.status} for ${url}`);
    const data = Buffer.from(await res.arrayBuffer());
    if (data.length > limit) throw new Error('file too large');
    return data;
  }

  // 'none' (up to date), 'ready' (new files are saved for the next start) or 'needs-program' (this game needs a newer program)
  async check(onProgress) {
    const list = JSON.parse((await this.fetchBytes(this.site + '/content.json', 1024 * 1024)).toString('utf8'));
    if (!list || typeof list.content !== 'string' || !list.files || !safeName(list.content)) throw new Error('bad content list');
    if (list.content === this.id) return 'none';
    if (compareVersions(list.minShell || '0', app.getVersion()) > 0) return 'needs-program';
    const names = Object.keys(list.files);
    if (!names.length || !names.every(safeName) || !names.includes('index.html')) throw new Error('bad content list');

    const tmp = path.join(this.base, 'tmp-' + list.content), done = path.join(this.base, list.content);
    fs.rmSync(tmp, { recursive: true, force: true });
    let n = 0;
    for (const name of names) {
      const want = list.files[name], dest = path.join(tmp, name);
      if (!/^[0-9a-f]{64}$/.test(want.sha256)) throw new Error('bad checksum for ' + name);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      let have = false;
      for (const root of this.roots()) { // a file that did not change is copied, not downloaded
        const f = path.join(root, name);
        try { if (fs.existsSync(f) && sha256(fs.readFileSync(f)) === want.sha256) { fs.copyFileSync(f, dest); have = true; break; } } catch { /* download it */ }
      }
      if (!have) {
        const data = await this.fetchBytes(this.site + '/' + name, Math.min(MAX_FILE, (want.size || MAX_FILE) + 1024));
        if (sha256(data) !== want.sha256) throw new Error('checksum mismatch for ' + name);
        fs.writeFileSync(dest, data);
      }
      onProgress(Math.round(100 * ++n / names.length));
    }
    fs.writeFileSync(path.join(tmp, 'content.json'), JSON.stringify(list));
    fs.writeFileSync(path.join(tmp, '.complete'), '1');
    fs.rmSync(done, { recursive: true, force: true });
    fs.renameSync(tmp, done);
    const pointer = path.join(this.base, 'current.json');
    fs.writeFileSync(pointer + '.new', JSON.stringify({ id: list.content, shell: app.getVersion() }));
    fs.renameSync(pointer + '.new', pointer);
    // keep this one and the one in use, drop the rest
    for (const entry of fs.readdirSync(this.base)) {
      if (entry !== list.content && entry !== path.basename(this.dir || '') && entry !== 'current.json') fs.rmSync(path.join(this.base, entry), { recursive: true, force: true });
    }
    return 'ready';
  }
}

module.exports = { Content, compareVersions };
