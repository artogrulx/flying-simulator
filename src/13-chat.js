// ===== Group chat: talk with the game's group in the owner's messaging app =====
// Only in the copy made for the messaging app (python3 tools/build.py --chat ...), which fills in the
// chat server's address. The password goes only to that server, once, and is never saved; the game keeps
// just a sign-in token, and only if the player asks. Requests never carry the website's marker header, so the server
// treats them as the game, which is allowed to write in the group.
const Chat = (() => {
  const SERVER = /*CHAT_SERVER*/'', GROUP = 'FLYING gamer';
  const KEY = 'flysim.chat', USER_KEY = 'flysim.chatUser';
  let token = '', me = null, groupId = null, members = 0, cursor = null, state = 'out', timer = 0, backoff = 0;
  let open = false, sending = false, readSent = 0, unread = 0, gen = 0, warmed = false, lastId = 0, shareText = '';
  let statusText = 'Chat is off. Sign in to turn it on.', statusBad = false;
  const seen = new Set();

  // ---- the sign-in sheet (an overlay like the others), the chat window and the buttons ----
  const sheet = document.createElement('div');
  sheet.id = 'chat'; sheet.className = 'overlay'; sheet.hidden = true;
  sheet.innerHTML = `<div class="sheet small"><h2>💬 ${GROUP}</h2>
    <p class="fine">Chat with the "${GROUP}" group of the messaging app while you fly. Sign in with your messaging account.</p>
    <form id="chatForm" autocomplete="on"><div id="chatFields">
      <label class="field">Username <input id="chatUser" type="text" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="40"></label>
      <label class="field">Password <input id="chatPass" type="password" autocomplete="current-password" maxlength="200"></label>
      <label class="check"><input id="chatKeep" type="checkbox"> Keep me signed in on this computer</label></div>
      <div class="row"><button id="chatSignIn" type="submit" class="primary">Sign in</button><button id="chatOpenBtn" type="button" class="primary">Open chat</button><button id="chatSignOut" type="button">Sign out</button></div>
    </form>
    <p id="chatStatus" role="status"></p>
    <p class="fine">Your password goes only to the chat server, once, and is never saved. The game keeps just a sign-in token, and only if you tick the box. Everything you write in the group is stored as plain text on the server. In flight, press Enter or the CHAT button to chat.</p>
    <div class="actions"><button id="chatBack" type="button">← Back</button></div></div>`;
  document.body.append(sheet);
  OVERLAYS.push('chat');

  const win = document.createElement('div');
  win.id = 'chatWin'; win.hidden = true; win.setAttribute('role', 'dialog'); win.setAttribute('aria-label', GROUP + ' chat');
  win.innerHTML = `<div class="chead"><b>💬 ${GROUP}</b><small id="chatMeta"></small><button id="chatWinClose" type="button" aria-label="Close chat">✕</button></div>
    <div id="chatLog" aria-live="polite"></div><div id="chatErr"></div>
    <form id="chatSendForm" autocomplete="off"><input id="chatInput" type="text" maxlength="1000" placeholder="Message the group…" enterkeyhint="send"><button type="submit">Send</button></form>`;
  document.body.append(win);

  const badge = () => { const b = document.createElement('i'); b.className = 'cbadge'; b.hidden = true; return b; };
  const hudBtn = document.createElement('button');
  hudBtn.id = 'chatBtn'; hudBtn.type = 'button'; hudBtn.title = 'Group chat (Enter)'; hudBtn.textContent = 'CHAT'; hudBtn.append(badge());
  $('quick').insertBefore(hudBtn, $('quick').querySelector('[data-act="pause"]'));
  const menuBtn = document.createElement('button');
  menuBtn.id = 'mChat'; menuBtn.type = 'button'; menuBtn.textContent = '💬 Group chat'; menuBtn.append(badge());
  $('mHelp').after(menuBtn);
  const pauseBtn = document.createElement('button');
  pauseBtn.id = 'pChat'; pauseBtn.type = 'button'; pauseBtn.textContent = '💬 Group chat'; pauseBtn.append(badge());
  $('pMenu').before(pauseBtn);
  const shareBtn = document.createElement('button');
  shareBtn.id = 'resShare'; shareBtn.type = 'button'; shareBtn.hidden = true; shareBtn.textContent = '💬 Share in ' + GROUP;
  $('resMenu').before(shareBtn);
  const helpRow = document.createElement('tr');
  helpRow.innerHTML = '<td>Enter</td><td>Group chat (Esc closes it)</td>';
  document.querySelector('#help table')?.append(helpRow);

  // ---- talking to the server ----
  const saved = {
    get() { for (const s of [localStorage, sessionStorage]) { try { const v = JSON.parse(s.getItem(KEY) || 'null'); if (v && v.token) return v; } catch { } } return null; },
    clear() { for (const s of [localStorage, sessionStorage]) { try { s.removeItem(KEY); } catch { } } },
    set(v, keep) { this.clear(); try { (keep ? localStorage : sessionStorage).setItem(KEY, JSON.stringify(v)); } catch { } },
  };
  async function api(route, body, timeout = 25000) {
    const ctl = new AbortController(), t = setTimeout(() => ctl.abort(), timeout);
    try {
      const headers = { 'Content-Type': 'application/json' };
      if (token) headers.Authorization = 'Bearer ' + token;
      const res = await fetch(SERVER + route, { method: 'POST', headers, body: JSON.stringify(body || {}), signal: ctl.signal, cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' });
      let data = {}; try { data = await res.json(); } catch { }
      if (!res.ok) { const e = new Error(data.error || `The chat server had a problem (${res.status}).`); e.status = res.status; throw e; }
      return data;
    } catch (e) {
      if (e.status !== undefined) throw e;
      const x = new Error(e.name === 'AbortError' ? 'The chat server did not answer in time.' : 'Cannot reach the chat server.'); x.status = 0; throw x;
    } finally { clearTimeout(t); }
  }
  // A free server sleeps when nobody uses it: knock early so it is awake by the time the player signs in.
  function warm() { if (warmed) return; warmed = true; fetch(SERVER + '/healthz', { cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' }).catch(() => { }); }

  // ---- what the player sees ----
  function setState(s, text, bad = false) { state = s; statusText = text; statusBad = bad; paint(); }
  function paint() {
    $('chatStatus').textContent = statusText; $('chatStatus').classList.toggle('bad', statusBad);
    $('chatFields').hidden = !!token; $('chatSignIn').hidden = !!token; $('chatSignIn').disabled = state === 'signing';
    $('chatSignOut').hidden = !token; $('chatOpenBtn').hidden = state !== 'ready';
    $('chatMeta').textContent = state === 'ready' ? ` ${members} member${members === 1 ? '' : 's'}` : '';
    for (const b of [hudBtn, menuBtn, pauseBtn]) {
      const n = b.querySelector('.cbadge'); n.hidden = open || unread <= 0; n.textContent = unread > 9 ? '9+' : String(unread);
    }
    hudBtn.classList.toggle('on', open);
    shareBtn.hidden = state !== 'ready' || !shareText;
  }
  const timeText = at => { try { return new Date(at * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); } catch { return ''; } };
  // Messages made with the app's buttons start with a marker; show them as words.
  function bodyText(b) {
    b = String(b);
    if (/^https:\/\/media[0-9]*\.giphy\.com\//.test(b) || b.startsWith('gif:')) return '[GIF]';
    if (b.startsWith('reply:')) { try { return '↩ ' + JSON.parse(b.slice(6)).t; } catch { return '↩ reply'; } }
    if (b.startsWith('file:')) { const m = /^file:\d+:(.*)$/s.exec(b); return '📎 ' + (m ? m[1] : 'a file'); }
    if (b.startsWith('alert:')) return '📣 ' + b.slice(6).trim();
    for (const [mark, words] of [['img:', '[Picture]'], ['voice:', '[Voice message]'], ['call:', '[Voice call]'], ['html:', '[Shared code]'], ['widget:', '[Poll or countdown: open it in the app]']])
      if (b.startsWith(mark)) return words;
    return b;
  }
  function addMessage(m) {
    if (seen.has(m.id)) return false; seen.add(m.id);
    const log = $('chatLog'), stick = log.scrollTop + log.clientHeight >= log.scrollHeight - 40, mine = me && m.sender_id === me.id;
    const el = document.createElement('div'); el.className = 'cm' + (mine ? ' me' : '');
    const t = document.createElement('span'); t.className = 'ct'; t.textContent = timeText(m.at);
    const n = document.createElement('b'); n.textContent = m.sender_name;
    el.append(t, ' ', n, ': ', document.createTextNode(bodyText(m.body))); log.append(el);
    while (log.children.length > 200) log.firstChild.remove();
    if (stick || mine) log.scrollTop = log.scrollHeight;
    return true;
  }
  function incoming(m, live) {
    if (!addMessage(m)) return;
    lastId = Math.max(lastId, m.id);
    if (live && !open && !(me && m.sender_id === me.id)) toast('💬 ' + m.sender_name + ': ' + bodyText(m.body).slice(0, 90), '', 7000);
  }
  function markRead(id) {
    if (!open || groupId === null || !id || id <= readSent) return;
    readSent = id; api('/api/read', { conv: groupId, last_id: id }, 15000).catch(() => { });
  }

  // ---- keeping up with the group ----
  const findGroup = list => (list || []).find(c => c && c.kind === 'group' && String(c.name).toLowerCase() === GROUP.toLowerCase());
  function reset() { gen++; clearTimeout(timer); cursor = null; groupId = null; members = 0; unread = 0; readSent = 0; lastId = 0; seen.clear(); $('chatLog').textContent = ''; }
  async function becomeReady(group, g) {
    groupId = group.id; members = group.members || 0; seen.clear(); $('chatLog').textContent = ''; lastId = 0;
    const h = await api('/api/history', { conv: groupId }, 25000); if (g !== gen) return;
    for (const m of h.messages || []) incoming(m, false);
    setState('ready', `✅ Signed in as ${me ? me.display_name : 'you'}. You're in "${GROUP}". In flight, press Enter to chat.`);
  }
  async function poll(g) {
    if (g !== gen) return;
    let wait = open ? 3000 : 6000;
    try {
      const res = await api('/api/sync', cursor === null ? {} : { after: cursor }, state === 'signing' || state === 'out' ? 75000 : 25000);
      if (g !== gen) return;
      backoff = 0;
      if (res.cursor !== undefined && res.cursor !== null) cursor = res.cursor;
      if (res.me) me = res.me;
      const group = findGroup(res.conversations);
      if (!group) {
        if (groupId !== null || state !== 'nogroup') {
          groupId = null; $('chatLog').textContent = ''; seen.clear(); closeWindow();
          setState('nogroup', `Signed in as ${me ? me.display_name : 'you'}, but you're not in "${GROUP}" yet. Ask the owner to add you in the dashboard. The game checks again every 20 seconds.`);
        }
        wait = 20000;
      } else {
        if (groupId !== group.id || state !== 'ready') await becomeReady(group, g);
        if (g !== gen) return;
        members = group.members || members; unread = open ? 0 : (group.unread || 0);
        for (const m of res.messages || []) if (m.conv === groupId) incoming(m, true);
        $('chatErr').textContent = '';
        markRead(lastId); paint();
      }
    } catch (e) {
      if (g !== gen) return;
      if (e.status === 401) { signOutLocal('Your sign-in ran out. Please sign in again.', true); return; }
      backoff = Math.min(30000, (backoff || 3000) * 2); wait = backoff;
      if (state === 'ready') { $('chatErr').textContent = '⚠️ Chat is offline. Trying again…'; setState('ready', '⚠️ Chat is offline. Trying again…', true); }
      else if (state === 'signing') setState('signing', e.message + ' Trying again…', true);
    }
    timer = setTimeout(() => poll(g), wait);
  }
  function start() { reset(); const g = gen; setState('signing', 'Connecting to the chat…'); poll(g); }
  function signOutLocal(text, bad) { reset(); token = ''; me = null; saved.clear(); closeWindow(); setState('out', text, bad); }
  async function signIn(ev) {
    ev.preventDefault();
    const u = $('chatUser').value.trim().toLowerCase(), p = $('chatPass').value, keep = $('chatKeep').checked;
    if (!u || !p) { setState(state, 'Type your username and password first.', true); return; }
    warm(); setState('signing', 'Signing in… the free server can take up to a minute to wake up.');
    try {
      const res = await api('/api/login', { username: u, password: p, remember: keep }, 80000);
      $('chatPass').value = ''; token = res.token; me = res.me;
      try { localStorage.setItem(USER_KEY, u); } catch { }
      saved.set({ token, name: me && me.display_name }, keep);
      start();
    } catch (e) {
      token = ''; if (e.status !== 0) $('chatPass').value = '';
      setState('out', e.message, true);
    }
  }
  async function signOut() {
    if (token) { try { await api('/api/logout', {}, 10000); } catch { } }
    signOutLocal('Signed out. Chat is off.', false); $('chatPass').value = '';
  }

  // ---- the chat window ----
  function openWindow() {
    if (state !== 'ready') return openSheet();
    open = true; unread = 0; win.hidden = false;
    dispatchEvent(new Event('blur')); // let go of any keys held for flying
    const log = $('chatLog'); log.scrollTop = log.scrollHeight;
    $('chatInput').focus(); markRead(lastId); paint();
  }
  function closeWindow() { if (!open) return; open = false; win.hidden = true; $('chatInput').blur(); paint(); }
  function openSheet() {
    warm();
    if (!token) { try { $('chatUser').value = $('chatUser').value || localStorage.getItem(USER_KEY) || ''; } catch { } }
    openOverlay('chat'); paint();
    if (!token) ($('chatUser').value ? $('chatPass') : $('chatUser')).focus();
  }
  async function send(ev) {
    ev.preventDefault();
    const input = $('chatInput'), body = input.value.trim();
    if (!body || sending || state !== 'ready') return;
    sending = true; $('chatErr').textContent = '';
    try {
      const res = await api('/api/send', { conv: groupId, body }, 20000);
      input.value = ''; if (res.message) incoming(res.message, false);
    } catch (e) {
      if (e.status === 401) signOutLocal('Your sign-in ran out. Please sign in again.', true);
      else $('chatErr').textContent = e.message;
    } finally { sending = false; }
  }

  // ---- sharing a result ----
  function resultSummary() {
    const body = $('resBody'), parts = [];
    const big = body.querySelector('.big'); if (big) parts.push(big.textContent.trim());
    const cells = [...body.querySelectorAll('.score > *')];
    for (let i = 0; i + 1 < cells.length && parts.length < 7; i += 2) parts.push(cells[i].textContent.trim() + ' ' + cells[i + 1].textContent.trim());
    if (!parts.length) { const p = body.querySelector('p'); if (p) parts.push(p.textContent.trim()); }
    return parts.join(' · ');
  }
  const baseResult = showResult;
  showResult = (title, html, opt = {}) => {
    baseResult(title, html, opt);
    const s = Game.setup || {}, plane = PLANES.find(p => p.id === s.plane), ap = Game.ap;
    const where = ap ? ` at ${ap.name} (${ap.ident})` : '';
    const summary = resultSummary();
    shareText = `✈ ${MODE_TITLES[s.mode] || 'Flight'}${where}${plane ? ', ' + plane.name : ''}: ${title}${summary ? ' — ' + summary : ''}`.replace(/\s+/g, ' ').slice(0, 600);
    shareBtn.disabled = false; shareBtn.textContent = '💬 Share in ' + GROUP; paint();
  };
  shareBtn.onclick = async () => {
    if (!shareText || state !== 'ready') return;
    shareBtn.disabled = true; shareBtn.textContent = 'Sharing…';
    try { const res = await api('/api/send', { conv: groupId, body: shareText }, 20000); if (res.message) incoming(res.message, false); shareBtn.textContent = '✅ Shared'; }
    catch (e) { shareBtn.disabled = false; shareBtn.textContent = '💬 Share in ' + GROUP; toast(e.message, 'warn'); }
  };

  // ---- wiring ----
  hudBtn.onclick = () => { hudBtn.blur(); open ? closeWindow() : openWindow(); };
  menuBtn.onclick = pauseBtn.onclick = openSheet;
  $('chatBack').onclick = backOverlay;
  $('chatOpenBtn').onclick = () => { backOverlay(); openWindow(); };
  $('chatForm').addEventListener('submit', signIn);
  $('chatSignOut').onclick = signOut;
  $('chatSendForm').addEventListener('submit', send);
  $('chatWinClose').onclick = closeWindow;
  addEventListener('keydown', e => {
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName);
    if (e.key === 'Escape' && typing) {
      if (e.target.id === 'chatInput') closeWindow(); else if (sheet.contains(e.target)) backOverlay();
      return;
    }
    // The main Enter key only: Numpad Enter is the right rudder.
    if (!typing && e.code === 'Enter' && !e.ctrlKey && !e.metaKey && !e.altKey && Game.state === 'flying' && !topOverlay()) {
      e.preventDefault(); open ? $('chatInput').focus() : openWindow();
    }
  });
  document.addEventListener('visibilitychange', () => { if (!document.hidden && token && state !== 'out') { clearTimeout(timer); poll(gen); } });
  try { $('chatUser').value = localStorage.getItem(USER_KEY) || ''; } catch { }
  const kept = saved.get();
  if (kept) { token = kept.token; warm(); start(); } else paint();
  return { get state() { return state; }, openWindow, closeWindow, openSheet };
})();
