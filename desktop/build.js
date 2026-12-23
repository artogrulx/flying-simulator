'use strict';
// Builds the Windows installer:   cd desktop && npm install && npm run dist
// Works on Linux, macOS and Windows. The result goes to ../public/downloads/, which the game's site serves, and
// installed copies of the program look there for updates.
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const HERE = __dirname, ROOT = path.join(HERE, '..'), PUBLIC = path.join(ROOT, 'public');
const SITE = 'https://flying-simulator.onrender.com';
const pkg = require('./package.json');

// 1. the game's own files, exactly as the site serves them, go inside the program
const py = spawnSync(process.platform === 'win32' ? 'python' : 'python3', [path.join(ROOT, 'tools', 'build.py')], { stdio: 'inherit' });
if (py.status !== 0) throw new Error('tools/build.py failed');
const game = path.join(HERE, 'game');
fs.rmSync(game, { recursive: true, force: true });
fs.mkdirSync(game);
for (const f of ['index.html', 'content.json']) fs.copyFileSync(path.join(PUBLIC, f), path.join(game, f));
fs.cpSync(path.join(PUBLIC, 'vendor'), path.join(game, 'vendor'), { recursive: true });

// 2. icon and version details of the .exe. electron-builder does this with the Windows tool "rcedit", which needs Wine
//    away from Windows; this does the same in plain JavaScript.
async function editExecutable(context) {
  // dxcompiler.dll and dxil.dll are only for WebGPU, which the game does not use (it draws with WebGL): 30 MB less to download
  for (const f of ['dxcompiler.dll', 'dxil.dll']) fs.rmSync(path.join(context.appOutDir, f), { force: true });
  const ResEdit = require('resedit');
  const exe = path.join(context.appOutDir, context.packager.appInfo.productFilename + '.exe');
  const nt = ResEdit.NtExecutable.from(fs.readFileSync(exe));
  const res = ResEdit.NtExecutableResource.from(nt);
  const icons = ResEdit.Data.IconFile.from(fs.readFileSync(path.join(HERE, 'build', 'icon.ico'))).icons.map(i => i.data);
  for (const group of ResEdit.Resource.IconGroupEntry.fromEntries(res.entries)) ResEdit.Resource.IconGroupEntry.replaceIconsForResource(res.entries, group.id, group.lang, icons);
  const [version] = ResEdit.Resource.VersionInfo.fromEntries(res.entries);
  const [major, minor, patch] = pkg.version.split('.').map(Number);
  version.setFileVersion(major, minor, patch, 0, 1033);
  version.setProductVersion(major, minor, patch, 0, 1033);
  version.setStringValues({ lang: 1033, codepage: 1200 }, {
    FileDescription: 'Flying Simulator', ProductName: 'Flying Simulator', CompanyName: 'Flying Simulator', LegalCopyright: 'Flying Simulator',
    OriginalFilename: 'Flying Simulator.exe', InternalName: 'Flying Simulator', FileVersion: pkg.version, ProductVersion: pkg.version,
  });
  version.outputToResourceEntries(res.entries);
  res.outputResource(nt);
  fs.writeFileSync(exe, Buffer.from(nt.generate()));
}

// 3. the installer. electron-builder starts the installer under Wine to cut the uninstaller out of it; the same
//    result is read straight from the file here (its own code for this exists, it is only used on some Macs).
require('app-builder-lib/out/util/macosVersion').isMacOsCatalina = () => true;
const { build, Platform, Arch } = require('electron-builder');

build({
  targets: Platform.WINDOWS.createTarget('nsis', Arch.x64),
  publish: 'never',
  config: {
    appId: 'com.flyingsimulator.game',
    productName: 'Flying Simulator',
    executableName: 'Flying Simulator',
    copyright: 'Flying Simulator',
    directories: { output: 'dist', buildResources: 'build' },
    files: ['main.js', 'content.js', 'preload.js', 'splash.html', 'package.json', 'build/icon.ico', 'game/**/*'],
    electronLanguages: ['en-US'],
    compression: 'maximum',
    artifactName: 'Flying-Simulator-Setup.exe',
    publish: [{ provider: 'generic', url: SITE + '/downloads' }],
    win: { target: [{ target: 'nsis', arch: ['x64'] }], icon: 'build/icon.ico', signAndEditExecutable: false },
    nsis: {
      oneClick: false, allowToChangeInstallationDirectory: true, allowElevation: true, perMachine: false,
      createDesktopShortcut: true, createStartMenuShortcut: true, shortcutName: 'Flying Simulator',
      runAfterFinish: true, deleteAppDataOnUninstall: false, differentialPackage: true,
      installerIcon: 'build/icon.ico', uninstallerIcon: 'build/icon.ico', installerHeaderIcon: 'build/icon.ico',
      uninstallDisplayName: 'Flying Simulator', include: 'build/installer.nsh', license: 'build/license.txt',
    },
    afterPack: editExecutable,
  },
}).then(() => {
  // 4. the site serves the installer; the program checks latest.yml there
  const out = path.join(ROOT, 'public', 'downloads');
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  for (const f of ['Flying-Simulator-Setup.exe', 'Flying-Simulator-Setup.exe.blockmap', 'latest.yml']) fs.copyFileSync(path.join(HERE, 'dist', f), path.join(out, f));
  console.log('installer ready in public/downloads/');
}).catch(e => { console.error('FAILED:', e && e.message || e); process.exit(1); });
