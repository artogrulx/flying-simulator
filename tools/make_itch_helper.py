#!/usr/bin/env python3
"""Makes one web page with a Copy button next to every piece of text you paste into the itch.io form (itch/output/itch-page-helper.html).

    python3 tools/make_itch_helper.py

The text comes from itch/PAGE.md, so there is one place to change it. The page is a single file with the cover image and the screenshots inside it
(each with a Download button), needs no internet, and sends nothing anywhere. Open it in your browser next to the itch.io form.
"""
import base64, html, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))
import package_itch  # noqa: E402  (for the version number and the file names)

PAGE = os.path.join(ROOT, "itch", "PAGE.md")
OUT = os.path.join(ROOT, "itch", "output", "itch-page-helper.html")


def sections(md):
    """{heading text: body text} for every '## ' section of PAGE.md"""
    out, name, body = {}, None, []
    for line in md.split("\n"):
        if line.startswith("## "):
            if name is not None:
                out[name] = "\n".join(body).strip("\n")
            name, body = line[3:].strip(), []
        elif name is not None:
            body.append(line)
    if name is not None:
        out[name] = "\n".join(body).strip("\n")
    return out


def section(secs, prefix):
    for k, v in secs.items():
        if k.startswith(prefix):
            return v
    raise KeyError(prefix)


def inline(text):
    t = html.escape(text, quote=False)
    t = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", t)
    t = re.sub(r"`([^`]+)`", r"<code>\1</code>", t)
    t = re.sub(r"\[([^\]]+)\]\((https?://[^)\s]+)\)", r'<a href="\2">\1</a>', t)
    return t


def table_html(rows):
    """a pipe table: first row the header, second row the dashes, then the body"""
    cells = [[c.strip() for c in r.strip().strip("|").split("|")] for r in rows]
    head, body = cells[0], cells[2:]
    th = "".join(f"<th>{inline(c)}</th>" for c in head)
    tr = "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>" for r in body)
    return f"<table><thead><tr>{th}</tr></thead><tbody>{tr}</tbody></table>"


def md_to_html(md):
    """the small part of Markdown used on the page: paragraphs, ### headings, bullet lists, pipe tables, ---, bold, code, links"""
    out, para, items, table = [], [], [], []

    def flush():
        nonlocal para, items, table
        if para:
            out.append("<p>" + "<br>".join(inline(x) for x in para) + "</p>")
        if items:
            out.append("<ul>" + "".join(f"<li>{inline(x)}</li>" for x in items) + "</ul>")
        if table:
            out.append(table_html(table))
        para, items, table = [], [], []

    for line in md.split("\n"):
        if not line.strip():
            flush()
        elif line.startswith("|"):
            if para or items:
                flush()
            table.append(line)
        elif line.startswith("### "):
            flush()
            out.append(f"<h3>{inline(line[4:])}</h3>")
        elif line.strip() == "---":
            flush()
            out.append("<hr>")
        elif line.startswith("- "):
            if table:
                flush()
            if para and not items:
                out.append("<p>" + "<br>".join(inline(x) for x in para) + "</p>")
                para = []
            items.append(line[2:])
        else:
            if items or table:
                flush()
            para.append(line)
    flush()
    return "\n".join(out)


def data_uri(path):
    return "data:image/png;base64," + base64.b64encode(open(path, "rb").read()).decode()


def copy_box(label, text, note="", big=False, button="Copy"):
    cls = "box big" if big else "box"
    n = f'<div class="note">{note}</div>' if note else ""
    return (f'<div class="card" data-id="{html.escape(label)}"><label class="done"><input type="checkbox"> done</label><h3>{html.escape(label)}</h3>{n}'
            f'<div class="{cls}">{html.escape(text)}</div>'
            f'<button class="copy" data-copy="{html.escape(text, quote=True)}">{button}</button></div>')


def build(images=True):
    md = open(PAGE, encoding="utf-8").read()
    secs = sections(md)
    v = package_itch.version()
    title = section(secs, "Title").strip()
    short = section(secs, "Short description").strip()
    kind = section(secs, "Classification and tags")
    tags = [t.strip() for t in re.search(r"- Tags: (.+)", kind).group(1).split(",")]
    desc_md = section(secs, "Description").strip("\n")
    limits_md = section(secs, "Honest limits").strip("\n")
    full_md = desc_md + "\n\n**Honest limits**\n" + limits_md
    full_html = md_to_html(desc_md) + "\n<p><strong>Honest limits</strong></p>\n" + md_to_html(limits_md)
    deb = f"flying-simulator_{v}_amd64.deb"
    site = "https://flying-simulator.onrender.com/downloads"
    files = [(package_itch.INSTALLER, "Windows", "Windows installer", f"{site}/native/{package_itch.INSTALLER}"),
             (f"Flying-Simulator-{v}-linux.tar.gz", "Linux", "Linux, any distribution (tar.gz)", f"{site}/itch/Flying-Simulator-{v}-linux.tar.gz"),
             (deb, "Linux", "Linux .deb (Debian, Ubuntu)", f"{site}/linux/{deb}"),
             (package_itch.WEB_ZIP, "This file will be played in the browser", "Play in browser", f"{site}/itch/{package_itch.WEB_ZIP}")]

    parts = []
    parts.append('<h2>1. The top of the form</h2>')
    parts.append(copy_box("Title", title))
    parts.append(copy_box("Project URL (just the end part)", "flying-simulator", "The page will be artogrulx.itch.io/flying-simulator"))
    parts.append(copy_box("Short description or tagline", short, f"{len(short)} characters"))
    parts.append('<div class="card"><h3>Pick from the lists (nothing to copy)</h3><ul class="pick">'
                 '<li>Classification: <b>Games</b></li><li>Kind of project: <b>HTML</b> (the game plays on the page, and the downloads still sit below it)</li><li>Pricing: <b>No payments</b> (you have no payment set up, and a price above 0 blocks all downloads)</li>'
                 '<li>Genre: <b>Simulation</b></li><li>Release status: <b>In development</b></li><li>Platforms: tick <b>Windows</b> and <b>Linux</b></li>'
                 '<li>Community: comments on</li><li>Visibility: <b>Draft</b> until you have tested it</li></ul></div>')
    parts.append('<h2>2. The big description</h2>')
    parts.append(
        '<div class="card" data-id="Description"><label class="done"><input type="checkbox"> done</label><h3>Description (with the honest limits at the end)</h3>'
        '<div class="note">Click <b>Copy formatted</b>, click in the big box and press Ctrl+V: the headings, bold text, lists and the two tables stay. '
        'If the box shows stars like **this** or | bars |, undo and paste again with <b>Copy Markdown</b>, which is plain text. '
        'It is a long text (about 1,700 words with the limits): scroll the preview to read it first.</div>'
        f'<div class="preview" id="preview">{full_html}</div>'
        f'<button class="copyhtml" data-for="preview" data-plain="{html.escape(full_md, quote=True)}">Copy formatted</button> '
        f'<button class="copy second" data-copy="{html.escape(full_md, quote=True)}">Copy Markdown</button></div>')
    parts.append('<div class="card" data-id="Video"><label class="done"><input type="checkbox"> done</label><h3>Video (optional, and it has to be yours)</h3>'
                 '<div class="note">itch.io only plays videos from <b>YouTube or Vimeo</b>, so I cannot make one for you from here. Record the game, put it on YouTube (Unlisted is fine), then add it in one or both of the first two places below. The third is how to record it:</div>'
                 '<ul class="pick"><li><b>Top of the page:</b> paste the video link into <b>Gameplay video or trailer</b> (the box at the top right of the edit form, above the screenshots). It shows first on the page.</li>'
                 '<li><b>Inside the description:</b> click where you want it (for example above <i>The world</i>), press the <b>video button</b> in the toolbar (the one with the play icon), and paste the link.</li>'
                 '<li><b>Recording on Windows:</b> press <b>Win+G</b> for the Xbox Game Bar and use its record button, or use a free recorder such as OBS. A 1 to 2 minute flight is plenty: take off, a turn, a landing.</li></ul></div>')
    install = section(secs, "Download and install").replace("<version>", v)
    parts.append(copy_box("Download and install instructions", install,
                          "Plain text with no marks, so it reads right in any box. Paste it where itch.io asks for download or install instructions.", big=True))
    parts.append('<h2>3. Tags</h2>')
    spare = [x.strip() for x in re.search(r"- Spare tags[^:]*: (.+)", kind).group(1).split(",")]
    chips = "".join(f'<button class="chip copy" data-copy="{html.escape(t)}">{html.escape(t)}</button>' for t in tags)
    spare_chips = "".join(f'<button class="chip copy" data-copy="{html.escape(t)}">{html.escape(t)}</button>' for t in spare)
    parts.append('<div class="card" data-id="Tags"><label class="done"><input type="checkbox"> done</label><h3>Tags</h3>'
                 '<div class="note">itch.io takes tags one at a time: click a tag to copy it, paste it in the tag box and press Enter. Or copy all of them.</div>'
                 f'<div class="chips">{chips}</div><button class="copy second" data-copy="{html.escape(", ".join(tags), quote=True)}">Copy all, separated by commas</button>'
                 f'<div class="note" style="margin-top:12px">Spare tags: swap some in only if the tag box suggests them.</div><div class="chips">{spare_chips}</div></div>')
    parts.append('<h2>4. The four files to upload</h2>')
    rows = ""
    for name, plat, disp, url in files:
        d = (f'<button class="copy small" data-copy="{html.escape(disp)}">Copy name</button> {html.escape(disp)}' if disp else '<span class="dim">leave empty</span>')
        get = (f'<a class="btn small" href="{html.escape(url)}" download="{html.escape(name)}">Download</a> '
               f'<button class="copy small second" data-copy="{html.escape(url)}">Copy link</button>')
        rows += (f'<tr><td><code>{html.escape(name)}</code><div class="get">{get}</div></td><td>tick <b>{plat}</b></td><td>{d}</td></tr>')
    parts.append('<div class="card" data-id="Files"><label class="done"><input type="checkbox"> done</label><h3>Uploads</h3>'
                 '<div class="note">Press Download on a file (or copy its link into the browser), save it, then on the itch.io form press Upload files, pick it and tick what the table says. The files come from the game\'s own site. itch.io needs the browser game as a zip (that is how it plays it), the other three are the real installers.</div>'
                 f'<table><tr><th>File</th><th>Platform</th><th>Display name</th></tr>{rows}</table>'
                 f'<div class="note">For people who install the .deb:</div><div class="box">sudo apt install ./{html.escape(deb)}</div>'
                 f'<button class="copy" data-copy="sudo apt install ./{html.escape(deb, quote=True)}">Copy install command</button></div>')
    parts.append('<div class="card"><h3>Settings for the browser game (shown after you upload its zip)</h3><ul class="pick">'
                 '<li>Tick <b>This file will be played in the browser</b> on <code>Flying-Simulator-browser.zip</code></li>'
                 '<li>Viewport size: <b>1280</b> by <b>720</b></li><li>Tick <b>Fullscreen button</b>; leave "Click to launch in fullscreen" off</li>'
                 '<li>Leave "Mobile friendly" off for now</li></ul></div>')
    parts.append('<h2>5. Cover image and screenshots</h2>')
    store = os.path.join(ROOT, "public", "store")
    if images:
        imgs = [("Cover image (630x500, the one itch.io asks for)", "cover-630x500.png", "cover-630x500.png"),
                ("Cover image, larger copy for sharp screens", "cover-1260x1000.png", "cover-1260x1000.png")]
        imgs += [(f"Screenshot {i}", f"screenshot-{i}.png", f"flying-simulator-screenshot-{i}.png") for i in range(1, 6)]
        cards = ""
        for label, src, dl in imgs:
            uri = data_uri(os.path.join(store, src))
            cards += (f'<div class="shot"><img src="{uri}" alt="{html.escape(label)}"><div>{html.escape(label)}</div>'
                      f'<a class="btn" download="{dl}" href="#">Download</a></div>')
        parts.append('<div class="card" data-id="Images"><label class="done"><input type="checkbox"> done</label><h3>Pictures</h3>'
                     '<div class="note">Download them, then use "Upload Cover Image" and "Add screenshots" on the form. Add the screenshots in order.</div>'
                     f'<div class="shots">{cards}</div></div>')
    body = "\n".join(parts)
    return TEMPLATE.replace("@@VERSION@@", html.escape(v)).replace("@@BODY@@", body)


TEMPLATE = r"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Flying Simulator: itch.io page helper</title>
<style>
:root{color-scheme:dark}
body{margin:0;background:#171717;color:#e9e9e9;font:16px/1.5 system-ui,-apple-system,Segoe UI,Roboto,sans-serif}
main{max-width:880px;margin:0 auto;padding:28px 18px 80px}
h1{font-size:26px;margin:0 0 4px} h2{margin:36px 0 10px;font-size:20px;color:#fa8a8a} h3{margin:0 0 6px;font-size:16px}
.sub{color:#9a9a9a;margin-bottom:18px}
.card{background:#232323;border:1px solid #333;border-radius:10px;padding:14px 16px;margin:12px 0;position:relative}
.card.finished{opacity:.55}.card.finished h3{text-decoration:line-through}
.done{position:absolute;right:14px;top:12px;font-size:13px;color:#9a9a9a;cursor:pointer}
.note{color:#a8a8a8;font-size:14px;margin:2px 0 8px}
.box{background:#161616;border:1px solid #3a3a3a;border-radius:8px;padding:10px 12px;margin:6px 0 10px;white-space:pre-wrap;word-break:break-word;font-family:ui-monospace,Menlo,Consolas,monospace;font-size:14px;user-select:all}
.preview{background:#161616;border:1px solid #3a3a3a;border-radius:8px;padding:6px 16px;margin:6px 0 12px;max-height:420px;overflow:auto;font-size:15px}
.preview ul{padding-left:22px}
.preview h3{margin:18px 0 6px;font-size:18px}
.preview table{border-collapse:collapse;margin:8px 0}
.preview th,.preview td{border:1px solid #444;padding:4px 10px;text-align:left}
.preview hr{border:0;border-top:1px solid #444}
button,.btn{background:#fa5c5c;color:#fff;border:0;border-radius:7px;padding:9px 16px;font:600 15px system-ui,sans-serif;cursor:pointer;text-decoration:none;display:inline-block}
button:hover,.btn:hover{background:#ff7676} button.second{background:#3a3a3a} button.second:hover{background:#4a4a4a}
button.small,.btn.small{padding:4px 10px;font-size:13px} .get{margin-top:6px} button.ok{background:#2f9e5b!important} button.fail{background:#b8860b!important}
.chips{margin:4px 0 12px}.chip{background:#2d2d2d;border:1px solid #444;margin:3px 4px 3px 0;padding:5px 11px;font-weight:500}
table{border-collapse:collapse;width:100%;margin:6px 0 10px}td,th{border-bottom:1px solid #333;padding:7px 8px;text-align:left;vertical-align:middle;font-size:14px}
.dim{color:#777} code{background:#161616;padding:1px 5px;border-radius:4px} .pick{margin:6px 0;padding-left:20px}
.shots{display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:12px}.shot img{width:100%;border-radius:6px;display:block;margin-bottom:6px}.shot div{font-size:13px;color:#b5b5b5;margin-bottom:6px}
</style></head><body><main>
<h1>Flying Simulator: itch.io page helper</h1>
<div class="sub">Version @@VERSION@@. Open the itch.io form next to this page. Press a red button, then paste (Ctrl+V) into the matching box. Tick "done" to keep your place.</div>
@@BODY@@
</main>
<script>
function flash(btn, ok, text){
  var old = btn.dataset.label || (btn.dataset.label = btn.textContent);
  btn.textContent = ok ? "Copied \u2713" : (text || "Could not copy: select the text and press Ctrl+C");
  btn.classList.add(ok ? "ok" : "fail");
  setTimeout(function(){ btn.textContent = old; btn.classList.remove("ok","fail"); }, ok ? 1500 : 4500);
}
function selectNode(node){ var r = document.createRange(); r.selectNodeContents(node); var s = getSelection(); s.removeAllRanges(); s.addRange(r); }
async function copyPlain(text){
  try { await navigator.clipboard.writeText(text); return true; } catch (e) {}
  var ta = document.createElement("textarea"); ta.value = text; ta.style.cssText = "position:fixed;opacity:0;top:0;left:0";
  document.body.appendChild(ta); ta.select(); var ok = false;
  try { ok = document.execCommand("copy"); } catch (e) {}
  ta.remove(); return ok;
}
document.addEventListener("click", async function(e){
  var b = e.target.closest("button"); if(!b) return;
  if (b.classList.contains("copy")) {
    var ok = await copyPlain(b.dataset.copy);
    if (!ok) { var box = b.previousElementSibling; if (box && box.classList.contains("box")) selectNode(box); }
    flash(b, ok);
  } else if (b.classList.contains("copyhtml")) {
    var node = document.getElementById(b.dataset.for), ok = false;
    try {
      await navigator.clipboard.write([new ClipboardItem({
        "text/html": new Blob([node.innerHTML], {type: "text/html"}),
        "text/plain": new Blob([b.dataset.plain], {type: "text/plain"})})]);
      ok = true;
    } catch (err) {
      selectNode(node); try { ok = document.execCommand("copy"); } catch (e2) {}
      getSelection().removeAllRanges();
    }
    if (!ok) selectNode(node);
    flash(b, ok);
  }
});
document.querySelectorAll(".shot").forEach(function(s){ s.querySelector("a").href = s.querySelector("img").src; });  // the picture is in the page once; the Download button points at it
try {
  document.querySelectorAll(".card[data-id]").forEach(function(c){
    var cb = c.querySelector(".done input"), key = "fs-itch-" + c.dataset.id;
    if (localStorage.getItem(key) === "1") { cb.checked = true; c.classList.add("finished"); }
    cb.addEventListener("change", function(){ c.classList.toggle("finished", cb.checked); localStorage.setItem(key, cb.checked ? "1" : "0"); });
  });
} catch (e) {
  document.querySelectorAll(".card[data-id] .done input").forEach(function(cb){ cb.addEventListener("change", function(){ cb.closest(".card").classList.toggle("finished", cb.checked); }); });
}
</script></body></html>
"""


def main():
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    page = build(images=os.path.isdir(os.path.join(ROOT, "public", "store")))
    open(OUT, "w", encoding="utf-8").write(page)
    print(f"  {os.path.relpath(OUT, ROOT)}  {len(page):,} bytes, {page.count('data-copy=') + page.count('data-plain=')} copy buttons")


if __name__ == "__main__":
    main()
