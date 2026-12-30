"""Uploads: to servers of this file on this computer, never to a real one. The services with a fixed address, sites for AI and
stickers made online are played by `World`, a proxy that has no way to any other server.

Most checks are those of Windows. Here one certificate for all these names is only told to the programs of this run, FTP
gets its usual port for a while, and SFTP a server with a user of its own. All that is only right on a machine that is
thrown away afterwards. A browser is only a program that writes down what it should open.
"""
import base64
import contextlib
import difflib
import hashlib
import importlib.util
import socket
import ssl
import tempfile
import threading
from unittest import mock
from urllib.parse import urlsplit

import base
from base import *

# Its helpers, without its checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("own_more_history", HERE / "part_more_history.py")
H = importlib.util.module_from_spec(_about)
_about.loader.exec_module(H)
del CHECKS[_count:]
S = H.private("more_settings")
past, change, told_rows = H.past, H.change, H.rows_now
begin, open_page, card, shot, do, png = past.begin, past.open_page, past.card, past.shot, past.do, past.png

# Where those checks look for files of the test.
os.environ.setdefault("TEMP", tempfile.gettempdir())
PREVIEW, WITH_WORDS = "Toast preview image", "Toast preview image with words"


# Messages, which are read from the screen here

def is_in(text, seen):
    """1 when it is there, letters that were read wrong aside. 0.5 when the message ends within it, as long ones do."""
    text, seen = bare(text), bare(seen)
    if text in seen:
        return 1
    pieces = range(max(1, len(seen) - len(text) + 1))
    if len(text) >= 8 and max(difflib.SequenceMatcher(None, text, seen[n:n + len(text)], autojunk=False).ratio() for n in pieces) > 0.87:
        return 1
    return 0.5 if any(seen.endswith(text[:n]) for n in range(len(text) - 1, 8, -1)) else 0


def tells(found, title, texts):
    """`found`: the words of a message. It has a title and five rows, and what comes after them is cut."""
    seen = " ".join(word for word, _ in found)
    if not is_in(title, seen):
        return False
    rows = 0
    last = -100
    for top in sorted(area[1] for _, area in found):
        rows, last = (rows + 1, top) if top - last > 9 else (rows, last)
    for n, text in enumerate(texts):
        there = is_in(text, seen)
        if there == 1:
            continue
        # Never the first one: then nothing would be known of what it says.
        return there == 0.5 or n > 0 and rows >= 6
    return True


def says(t, title, *texts, seconds=12):
    """A message with this title has all these texts."""
    seen = []

    def look():
        seen[:] = [t.app.said(window) for window in t.app.corner()]
        return any(tells(found, title, texts) for found in seen)

    try:
        wait(title, look, seconds)
    except Fail:
        raise Fail(f"no message {title!r} with {texts}, but {[' '.join(word for word, _ in found) for found in seen]}") from None


def preview_now(t, with_words):
    """The preview of a capture in the corner. Messages are lower, or have many words."""
    for window in t.app.corner():
        if window.size[1] >= 100 and (sum(len(bare(word)) for word, _ in t.app.said(window)) > 20) == with_words:
            return window
    return None


def with_previews(one):
    """Those of Windows look for the picture of a preview among the parts of windows. Here it is only on the screen."""
    act = one.act

    def seen(t):
        own = t.app.find
        t.app.find = lambda *names, **how: preview_now(t, names[0] == WITH_WORDS) if names[0] in (PREVIEW, WITH_WORDS) else own(*names, **how)
        try:
            act(t)
        finally:
            del t.app.find

    one.act = seen


# The settings, read with GTK

def open_uploads(t, page="Uploads"):
    t.pane = S.Pane(t, page)
    return t.pane.window


def page_tab(t, name):
    t.pane.go(name)


def into_view(t, name, kind=None):
    """What can be used and has this name, not the title of its row."""
    tests = {"button": [S.BUTTON], "combo box": [S.LIST], None: [S.EDIT, S.SWITCH, S.LIST, S.BUTTON, S.ANY]}[kind]
    found = t.pane.look(lambda: next((test for test in tests if t.pane.visible(name, test)), None))
    return t.pane.see(name, found or tests[-1])


def fill_in(t, name, text):
    into_view(t, name).click()
    keys("ctrl+a", "delete")
    S.write(text)
    keys("tab")
    time.sleep(0.7)


def service(t, number):
    """Chooses a service with the keys."""
    now = lambda: t.app.settings().get("ImageUploadDestination", 0)
    if now() == number:
        return
    into_view(t, "Upload service", "combo box").click()
    time.sleep(0.5)
    keys("home", *["down"] * [one[0] for one in up.SERVICES].index(number), "enter", pause=0.04)
    wait(f"service {number} is saved", lambda: now() == number, 4)
    time.sleep(0.4)


# The servers

_context = None


def certificate():
    """One for all names. Programs that start after this trust it, and nothing else on this computer does."""
    global _context
    if _context:
        return _context
    if not os.environ.get("CI"):
        raise Fail("a certificate is only trusted on a machine of GitHub")
    key, file, both = WORK / "own.key", WORK / "own.crt", WORK / "trusted.crt"
    names = ",".join(f"DNS:{name}" for name in dict.fromkeys(["localhost", *more.WHERE.values(), *more.SITES, *more.OTHERS]))
    made = subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=OddSnap check", "-addext", f"subjectAltName={names}",
                           "-addext", "extendedKeyUsage=serverAuth", "-keyout", str(key), "-out", str(file)], capture_output=True, text=True)
    same(f"a certificate: {made.stderr[-300:]}", made.returncode, 0)
    both.write_text(Path("/etc/ssl/certs/ca-certificates.crt").read_text() + "\n" + file.read_text())
    os.environ["SSL_CERT_FILE"] = str(both)
    _context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    # Otherwise a server writes once more when the other side can be gone already.
    _context.num_tickets = 0
    _context.load_cert_chain(file, key)
    return _context


def link_of(t, file, seconds=15):
    try:
        found = wait("history knows the link", lambda: (row := up.row_of(t, file)) and (row["upload_url"] or row["upload_error"]), seconds)
    except Fail as why:
        server = up.web_now()
        raise Fail(f"{why}; asked: {[(one.method, one.path) for one in server.asked] if server else []}; {t.new_log()[-600:]}") from None
    true(f"it went well: {found}", str(found).startswith(("https:", "ftp:", "sftp:")))
    return found


class Hole:
    """A file with nothing in it, as `win32file` makes them."""

    def __init__(self, path):
        self.file = open(path, "wb")

    def Close(self):
        self.file.close()


FILES = SimpleNamespace(
    GENERIC_WRITE=0, CREATE_ALWAYS=0, FILE_BEGIN=0, CreateFile=lambda path, *_: Hole(path), DeviceIoControl=lambda *_: None,
    SetFilePointer=lambda one, at, _: one.file.seek(at), SetEndOfFile=lambda one: one.file.truncate(),
)
WINDOWS = SimpleNamespace(**vars(WIN32GUI) | {"ShowWindow": lambda handle, _: to_front(handle)})
HERE_TOO = dict(says=says, open_uploads=open_uploads, page_tab=page_tab, into_view=into_view, fill_in=fill_in, service=service, write=S.write, certificate=certificate, link_of=link_of, win32file=FILES)

_first = len(CHECKS)
up = H.lend("uploads", [
    "a capture goes to the own server", "answers of other shapes", "headers that would break the request", "addresses without https are refused", "what a server says is wrong", "the own words of a server",
    "an answer that is far too long", "a server that is not there", "a certificate that nobody trusts", "nothing is chosen", "AI as host leaves usual captures alone", "recordings stay here by default",
    "recordings upload when that is on", "a host that is not set up", "a capture that is deleted while it uploads", "quitting while an upload waits for its answer", "several captures while the first still uploads",
    "WebDAV", "a large file asks first", "S3 and those like it", "Immich", "Azure Blob", "FTP", "files over the limit", "an upload from history that fails", "no host for an upload from history",
    "what is missing", "the second thing that is missing", "the test", "the window is closed during a test",
], behind={"part_history": past}, **HERE_TOO)
IMGUR, WEBDAV, CUSTOM, FTP, AUTO, QUIET = up.IMGUR, up.WEBDAV, up.CUSTOM, up.FTP, up.AUTO, up.QUIET
web, ready, to_custom, link, take, row_of, error_of, copies, Slow, Asked = up.web, up.ready, up.to_custom, up.link, up.take, up.row_of, up.error_of, up.copies, up.Slow, up.Asked


class Ftp(up.Ftp):
    def __init__(self, tls=True):
        self.tls, self.files, self.folders, self.said, self.open = tls, {}, {"/"}, [], []
        self.context = certificate()
        # Ports as low as this one are only for the system, until it is told otherwise.
        subprocess.run(["sudo", "sysctl", "-w", "net.ipv4.ip_unprivileged_port_start=21"], check=True, capture_output=True, timeout=20)
        for family, address in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
            listening = socket.socket(family)
            listening.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                listening.bind((address, 21))
            except OSError:
                listening.close()
                if family == socket.AF_INET:
                    raise
                continue
            listening.listen()
            self.open.append(listening)
            threading.Thread(target=self.wait_for, args=(listening,), daemon=True).start()

    def __exit__(self, *_):
        for one in self.open:
            # Closing alone does not end the waiting for a visitor, and that keeps the port.
            with contextlib.suppress(OSError):
                one.shutdown(socket.SHUT_RDWR)
            one.close()


up.Ftp = Ftp

if not IS_HERE:
    # That file draws a sticker as soon as it is read, also where the checks are only counted.
    base.Image = mock.MagicMock()
def row_soon(t, file, seconds=4):
    """What history has of it. That can come after the file."""
    end = time.time() + seconds
    while not (row := row_of(t, file)) and time.time() < end:
        time.sleep(0.1)
    return row


more = H.lend("more_uploads", [
    *(f"a capture goes to {name}" for name in ("Litterbox", "tmpfiles.org", "Uguu", "Gofile", "Catbox", "file.io")), "files over the limit of hosts without setup", "files over the limit of hosts for pictures",
    "files over the limit of accounts", "a file that is too large for every other host goes to Gofile", "the free hosts one after another", "no free host works", "free hosts that never answer", "Imgur",
    "ImgBB, imgpile and Gyazo", "Dropbox", "Google Drive", "a large file to Google Drive", "OneDrive", "GitHub", "large files with an old key", "SFTP that is not set up", "transfer.sh is gone",
    "the result of an upload takes the place of the preview", "only copied is never uploaded", "a capture is opened in ChatGPT", "a capture is opened in Claude", "a capture is opened in Gemini", "AI as host",
    "AI captures skip the editor and the backdrop", "a capture is opened in Google Lens", "Google Lens tries other hosts", "a capture that is gone is not opened in a site", "the test for an AI tool",
    "the test for Google Lens", "no shortcut for AI at first", "a sticker from Remove.bg", "a sticker from Photoroom", "stickers without a key", "a sticker that fails", "stickers upload like screenshots",
    "a sticker without a preview", "removing a sticker model", "removing all sticker models", "a sticker model that cannot be downloaded", "shadow and outline of stickers are saved",
], behind={"part_history": past, "part_uploads": up}, row_of=row_soon, OF_REMBG=HOME / ".u2net", win32gui=WINDOWS, win32con=SimpleNamespace(**vars(WIN32CON) | {"SW_RESTORE": 9}), **HERE_TOO)
if not IS_HERE:
    del base.Image
CLAUDE, LENS, LITTERBOX, WHERE, SITES, ORDER, LINK, ai, for_ai = more.CLAUDE, more.LENS, more.LITTERBOX, more.WHERE, more.SITES, more.ORDER, more.LINK, more.ai, more.for_ai


class World(more.World):
    """What OddSnap opens is given to a program here, which writes it down. That is as good as a browser that asks for it."""

    def open_sites(self):
        self.ends = threading.Event()
        threading.Thread(target=self.follow, args=(len(self.t.opened()),), daemon=True).start()

    def follow(self, known):
        while not self.ends.wait(0.05):
            lines = self.t.opened()
            for line in lines[known:]:
                parts = urlsplit(line)
                path = (parts.path or "/") + (f"?{parts.query}" if parts.query else "")
                self.asked.append(Asked(host=parts.hostname, method="GET", path=path, headers={"User-Agent": "Mozilla"}, body=None, size=0, at=time.time()))
            known = len(lines)

    def close_sites(self):
        self.ends.set()

    def close_browser(self):
        # So that nothing of the last page is written down later.
        time.sleep(0.3)


more.World, more.names = World, certificate
for _name in ("ChatGPT", "Claude", "Gemini"):
    change(f"a capture is opened in {_name}", {PREVIEW: WITH_WORDS})
for _one in CHECKS[_first:]:
    with_previews(_one)


# Captures

@check("what uploads by itself at first", "Auto-upload screenshots: on or off, default on", "Auto-upload GIFs: on or off, default off", "Auto-upload videos: on or off, default off", "Upload service: default None", "Test upload is hidden while the service is None",
       "The test is hidden when no host is chosen")
def _(t):
    t.app.quit()
    file = DATA / "settings.json"
    now = json.loads(file.read_text(encoding="utf-8-sig"))
    for key in ("AutoUploadScreenshots", "AutoUploadGifs", "AutoUploadVideos", "ImageUploadDestination", "ImageUploadSettings"):
        now.pop(key, None)
    file.write_text(json.dumps(now), encoding="utf-8")
    # The next check starts it with its own again.
    t.app.wanted = None
    t.app.launch()
    open_uploads(t)
    box = into_view(t, "Upload service", "combo box")
    t.pane.shows(box, "None")
    there = lambda: t.pane.look(lambda: t.pane.visible("Test upload", S.BUTTON), 1.5)
    true("no test without a service", not there())
    service(t, CUSTOM)
    true("a test with one", there())
    for name, key, on in (("Auto-upload screenshots", "AutoUploadScreenshots", True), ("Auto-upload GIFs", "AutoUploadGifs", False), ("Auto-upload videos", "AutoUploadVideos", False)):
        switch = into_view(t, name)
        same(f"{name} is on", switch.has("on"), on)
        switch.click()
        wait(f"{name} is saved", lambda: t.app.settings().get(key, on) is not on)


@check("the button for an upload on a preview", "Upload uploads the file and closes the preview", settings=QUIET | {"ToastButtons": H.previews.EXTRAS})
def _(t):
    server = web()
    server.answer = slow = Slow(link(server, "/i/button.png"))
    to_custom(t, server)
    file = take(t)
    window = t.app.preview()
    time.sleep(1)
    same("requests before", server.asked, [])
    left, top, right, bottom = window.area
    across, down = H.previews.SPOT[8]
    move((left + right) // 2, (top + bottom) // 2)
    time.sleep(0.3)
    click((left + right) // 2 if across is None else left + across + 16 if across >= 0 else right + across + 16, top + down + 16 if down >= 0 else bottom + down + 16)
    try:
        wait("the preview is closed", lambda: window.handle not in [one.handle for one in t.app.corner()], 4)
        wait("the server has it", lambda: server.asked)
        same("what was sent", server.asked[0].form()["file"], (file.name, file.read_bytes()))
    finally:
        slow.go()
    says(t, "Uploaded", "Link copied")
    same("the link", link_of(t, file), server.url("/i/button.png"))
    copies(server.url("/i/button.png"))


# From the History page

@check("uploading from history", "Uploading from history uses the host chosen now", "It copies the link and says \"Uploaded, Link copied\"", "It replaces the old link and removes the old error", "While uploading it says \"Uploading...\" and can't be pressed",
       "Menu: Upload now, Re-upload or Retry upload", "Menu: with an upload it is \"Copy link\", and it copies the link", "Menu: after a failed new upload it is \"Copy previous link\"", settings=QUIET)
def _(t):
    server = web()
    new, old, bad = shot("new.png", 60), shot("old.png", 70, url="https://localhost/old", provider="Imgur", error="It failed before"), shot("bad.png", 80, provider="Imgur", error="No")
    sent = shot("sent.png", 90, url="https://localhost/sent", provider="Imgur")
    to_custom(t, server, new, old, bad, sent)
    open_page(t)

    def menu(name):
        card(t, name).click("right")
        wait("the menu", lambda: any(row.name == "Delete" for row in told_rows(t)))
        return {row.name: row for row in told_rows(t)}

    def shut():
        keys("esc")
        wait("the menu is closed", lambda: not told_rows(t))

    for name, wanted in (("new.png", ["Copy image", "Upload now"]), ("sent.png", ["Copy link", "Re-upload"]), ("bad.png", ["Copy image", "Retry upload"]), ("old.png", ["Copy previous link", "Retry upload"])):
        rows = menu(name)
        same(f"the rows for {name}", [row for row in rows if row.startswith("Copy") or "pload" in row], wanted)
        shut()
    copy()
    do(t, card(t, "sent.png"), "Copy link")
    wait("the link of the menu", lambda: copied_text() == "https://localhost/sent")
    server.answer = slow = Slow(link(server, "/i/again.png"))
    try:
        do(t, card(t, "old.png"), "Retry upload")
        says(t, "Uploading", "old.png")
        wait("the server has it", lambda: server.asked)
        rows = menu("old.png")
        true(f"it says so: {list(rows)}", "Uploading..." in rows)
        true("it can't be pressed", rows["Uploading..."].has("disabled"))
        # Not even by a program for people who do not see.
        rows["Uploading..."].ask("Action", "DoAction", GLib.Variant("(i)", (0,)))
        time.sleep(0.5)
        if told_rows(t):
            shut()
        same("requests", len(server.asked), 1)
    finally:
        slow.go()
    says(t, "Uploaded", "Link copied")
    copies(server.url("/i/again.png"))
    wait("the new link", lambda: row_of(t, old.path)["upload_url"] == server.url("/i/again.png"))
    row = row_of(t, old.path)
    same("host, error and name", (row["upload_provider"], row["upload_error"], row["file_name"]), ("Custom", None, "old.png"))
    # Another place, chosen while the page was open before.
    open_uploads(t)
    service(t, WEBDAV)
    page_tab(t, "History")
    do(t, card(t, "new.png"), "Upload now")
    true("the one chosen now is asked for", "WebDAV URL not configured" in error_of(t, new.path))


@contextlib.contextmanager
def disk():
    """What a stick looks like: a folder in /media that this user can write into."""
    place = Path("/media/oddsnap-check/stick")
    subprocess.run(["sudo", "mkdir", "-p", str(place)], check=True, timeout=20)
    subprocess.run(["sudo", "chown", "-R", str(os.getuid()), str(place.parent)], check=True, timeout=20)
    try:
        yield place
    finally:
        subprocess.run(["sudo", "rm", "-rf", str(place.parent)], timeout=20)


@check("files that can't be sent", "A missing file is marked as a failed upload", "An empty file is refused with advice", "A locked file or missing permission says so", settings=QUIET)
def _(t):
    server = web()
    server.answer = link(server)
    with disk() as stick:
        empty, secret = shot("empty.png", 60, data=b""), shot("secret.png", 80)
        # On a disk of its own, so that it stays listed when it is gone.
        away = shot("away.png", 90, path=str(stick / "away.png"))
        to_custom(t, server, empty, secret, away, before=lambda: (stick / "away.png").write_bytes(png()))
        open_page(t)
        do(t, card(t, "empty.png"), "Upload now")
        same("an empty file", error_of(t, empty.path), "The file to upload is empty. Save the capture again and retry.")
        card(t, "away.png").click("right")
        row = wait("Upload now in the menu", lambda: next((row for row in told_rows(t) if row.name == "Upload now"), None))
        shutil.rmtree(stick)
        row.act()
        says(t, "Upload failed", "The saved file is no longer on disk: away.png")
        same("a missing file", error_of(t, away.path), "File no longer exists.")
        Path(secret.path).chmod(0)
        try:
            do(t, card(t, "secret.png"), "Upload now")
            same("a file that may not be read", error_of(t, secret.path), "OddSnap does not have permission to read the file for upload.")
        finally:
            Path(secret.path).chmod(0o600)
        same("requests", server.asked, [])


# SFTP

SFTP, USER, PASSWORD = more.SFTP, "oddsnap-check", "test-password"
FOLDER = f"/home/{USER}/my shots"


@contextlib.contextmanager
def sftp_server():
    """The usual server for SSH, with a user that is only there for this. Gives its port and the fingerprint of its key."""
    if not os.environ.get("CI"):
        raise Fail("a new user is only made on a machine of GitHub")
    folder, port = WORK / "sshd", 2222
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    run = lambda *what, **how: subprocess.run(["sudo", *map(str, what)], **{"check": True, "capture_output": True, "timeout": 120} | how)
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(folder / "key")], check=True, timeout=30)
    print_of_key = hashlib.sha256(base64.b64decode((folder / "key.pub").read_text().split()[1])).hexdigest()
    (folder / "config").write_text(f"Port {port}\nListenAddress 127.0.0.1\nHostKey {folder / 'key'}\nPidFile {folder / 'pid'}\nPasswordAuthentication yes\nKbdInteractiveAuthentication no\n"
                                   f"UsePAM no\nStrictModes no\nAllowUsers {USER}\nSubsystem sftp internal-sftp\n")
    run("mkdir", "-p", "/run/sshd")
    made = run("useradd", "-m", "-s", "/bin/bash", USER, check=False)
    # 9: it is there from a time before.
    true(f"a user for SFTP: {made.stderr.decode(errors='replace')}", made.returncode in (0, 9))
    server = None
    try:
        run("chpasswd", input=f"{USER}:{PASSWORD}".encode())
        run("rm", "-rf", FOLDER)
        run("mkdir", "-p", FOLDER)
        run("chown", USER, FOLDER)
        with open(folder / "said.txt", "wb") as said:
            server = subprocess.Popen(["sudo", "/usr/sbin/sshd", "-D", "-e", "-f", str(folder / "config")], stdout=said, stderr=said)

        def answers():
            with contextlib.suppress(OSError), socket.create_connection(("127.0.0.1", port), 1):
                return True
            return server.poll() is not None

        wait("the server for SFTP", answers, 10)
        same(f"it runs: {(folder / 'said.txt').read_text(errors='replace')[-400:]}", server.poll(), None)
        yield port, print_of_key
    finally:
        if server and server.poll() is None:
            subprocess.run(["sudo", "kill", (folder / "pid").read_text().strip()], timeout=20)
            server.wait(10)
        subprocess.run(["sudo", "userdel", "-r", "-f", USER], capture_output=True, timeout=120)


def on_server(name):
    """What the server has with this name, or None."""
    found = subprocess.run(["sudo", "cat", f"{FOLDER}/{name}"], capture_output=True, timeout=20)
    return found.stdout if found.returncode == 0 else None


@check("SFTP", "SFTP: refuses a server whose fingerprint does not match (SHA-256, 64 hex characters)", "SFTP: replaces a file with the same name", "SFTP: without a public address the link is an sftp:// one", settings=QUIET)
def _(t):
    one = shot("my picture.png")
    with sftp_server() as (port, own):
        def send(**fields):
            ready(t, SFTP, one, **{"SftpHost": "localhost", "SftpPort": port, "SftpUsername": USER, "SftpPassword": PASSWORD, "SftpRemotePath": FOLDER, "SftpHostKeyFingerprint": own} | fields)
            open_page(t)
            do(t, card(t, "my picture.png"), "Upload now")

        send(SftpHostKeyFingerprint="0" * 64)
        true("another server", "doesn't match the fingerprint" in error_of(t, one.path, 40))
        same("nothing is there", on_server("my picture.png"), None)
        send(SftpPassword="wrong")
        true("a wrong password", "Permission denied" in error_of(t, one.path, 40))
        # Longer than the new one, so that a rest of it would be seen.
        subprocess.run(["sudo", "-u", USER, "tee", f"{FOLDER}/my picture.png"], input=b"an older one" * 9000, check=True, stdout=subprocess.DEVNULL, timeout=20)
        send()
        same("the link", link_of(t, one.path, 40), f"sftp://localhost/home/{USER}/my%20shots/my%20picture.png")
        same("the file", on_server("my picture.png") == one.data, True)


@check("a public address for the link", "FTP, SFTP and WebDAV: an optional public address is used for the link", settings=AUTO)
def _(t):
    server = web((201, ""))
    seen = server.url("/seen")
    with Ftp() as ftp, sftp_server() as (port, own):
        for to, fields, has in (
            (FTP, {"FtpUrl": "localhost/a", "FtpUsername": "me", "FtpPassword": "p\u00e4ss", "FtpPublicUrl": seen}, lambda name: ftp.files[f"/a/{name}"][1]),
            (SFTP, {"SftpHost": "localhost", "SftpPort": port, "SftpUsername": USER, "SftpPassword": PASSWORD, "SftpRemotePath": FOLDER, "SftpHostKeyFingerprint": own, "SftpPublicUrl": f"{seen}/"}, on_server),
            (WEBDAV, {"WebDavUrl": server.url("/dav"), "WebDavUsername": "me", "WebDavPassword": "secret", "WebDavPublicUrl": seen}, lambda name: next(one.body for one in server.asked if one.path == f"/dav/{name}")),
        ):
            ready(t, to, **fields)
            file = take(t)
            same(f"the link of number {to}", link_of(t, file, 40), f"{seen}/{file.name}")
            copies(f"{seen}/{file.name}")
            same(f"the file of number {to}", has(file.name) == file.read_bytes(), True)


# The page about uploads

def test_button(t):
    return t.pane.look(lambda: next((part for part in t.pane.all if part.name in ("Test upload", "Uploading...") and S.BUTTON(part) and part.is_shown), None))


@check("a test without an answer", "A test stops after 20 seconds", "Test upload gives up after 20 seconds", settings=QUIET)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    open_uploads(t)
    into_view(t, "Test upload", "button").click()
    began = time.time()
    try:
        wait("the server has it", lambda: server.asked)
        time.sleep(0.5)
        true("it can't be pressed again", true("the button", test_button(t)).has("disabled"))
        says(t, "Test upload timed out", "Custom: Timed out after 20 seconds.", seconds=30)
        true(f"it took {time.time() - began:.1f} s", 18 < time.time() - began < 27)
        same("requests", len(server.asked), 1)
        true("it can be pressed again", not test_button(t).has("disabled"))
    finally:
        slow.go()


@check("only the fields of one service", "Only the fields of the chosen host show", settings=QUIET)
def _(t):
    begin(t)
    open_uploads(t)
    for number, name, _, fields in up.SERVICES:
        if number not in (0, more.LITTERBOX, IMGUR, more.GITHUB, SFTP, CUSTOM):
            continue
        service(t, number)
        t.pane.read()
        same(f"the fields of {name}", {part.name for part in t.pane.all if S.EDIT(part) and part.is_shown and part.name in up.FIELDS}, set(fields))


@check("a key can't be read", "Passwords and keys are hidden and only replaced, not shown", settings=QUIET)
def _(t):
    ready(t, WEBDAV, WebDavUrl="https://localhost/dav", WebDavUsername="me")
    open_uploads(t)

    def looks(text):
        fill_in(t, "WebDAV password", text)
        area = into_view(t, "WebDAV password").area
        t.pane.rest()
        time.sleep(0.4)
        # As the text of the field, GTK itself gives it to screen readers while it is typed.
        true("it is in no name", not text or not any(text in part.name for part in t.app.parts(SETTINGS)))
        # Without the button at its end.
        return screen((area[0], area[1], area[2] - 40, area[3])).convert("RGB")

    empty, narrow, wide = looks(""), looks("iiiiii"), looks("WWWWWW")
    true("something is shown for it", differs(empty, narrow))
    true("thin and wide letters look the same", not differs(narrow, wide))
    copy()
    into_view(t, "WebDAV password").click()
    keys("ctrl+a", "ctrl+c")
    time.sleep(0.5)
    true(f"it can't be copied out: {copied_text()!r}", not copied_text())


@check("keys in the file of the settings", "Keys for upload services are saved encrypted", settings=QUIET)
def _(t):
    server = web((201, ""))
    ready(t, WEBDAV, WebDavUrl=server.url("/dav"), WebDavUsername="me")
    open_uploads(t)
    fill_in(t, "WebDAV password", "Plain-words-7")
    kept = lambda: t.app.settings()["ImageUploadSettings"].get("WebDavPassword")
    wait("something is saved", kept)
    text = (DATA / "settings.json").read_text(encoding="utf-8")
    true("it is not readable", "Plain-words-7" not in text and base64.b64encode(b"Plain-words-7").decode().rstrip("=") not in text)
    t.app.calm()
    t.app.restart()
    open_uploads(t)
    into_view(t, "Test upload", "button").click()
    says(t, "Upload works")
    same("it still works", base64.b64decode(server.asked[0].headers["Authorization"].removeprefix("Basic ")), b"me:Plain-words-7")


@check("from a message to the right page", "Opening upload settings from elsewhere jumps to Uploads or Stickers and scrolls to the top", settings=AUTO)
def _(t):
    # Not set up, so both say it.
    ready(t, WEBDAV, top={"StickerUploadSettings": {"Provider": 1}})
    for page, last, what, button, first in (("Uploads", more.FOLD, None, "Open Upload Settings", "Upload service"), ("Stickers", "Add white outline", "sticker", "Open Sticker Settings", "Sticker provider")):
        open_uploads(t, page)
        # Not so large, so that there is something to roll.
        ask_window(t.pane.handle, "_NET_WM_STATE", 0, atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ"))
        time.sleep(0.5)
        resize(t.pane.handle, 40, 520, 900, 420)
        time.sleep(0.5)
        at_top = into_view(t, first, "combo box").top
        into_view(t, last)
        t.pane.scroll(-30)
        # The other page fits into the smallest window here, so nothing of it can be rolled.
        true("it is rolled away", page == "Stickers" or t.pane.look(lambda: (box := t.pane.visible(first, S.LIST)) and box.top < at_top - 40))
        # Once it is this page already, and once another one.
        if what:
            t.pane.go("General")
        t.app.capture(*([what] if what else []))
        drag(300, 300, 460, 390)
        t.app.no_overlay()
        t.app.press(button, seconds=12)
        wait(f"the page {page}", lambda: t.pane.heading(True) == page, 10)
        time.sleep(0.5)
        box = t.pane.look(lambda: t.pane.visible(first, S.LIST))
        true(f"it is at the top: {box}, {at_top}", box and abs(box.top - at_top) <= 4)
        t.app.calm()


# Sites for AI

@check("a site while no program opens pages", "If no browser opens, it says so", settings=QUIET, errors=True)
def _(t):
    names = [WORK / "bin" / name for name in ("xdg-open", "gio")]
    try:
        for name in names:
            # As they end when there is nothing for a page.
            name.write_text("#!/bin/sh\nexit 3\n", encoding="utf-8")
            name.chmod(0o755)
        ai(t, CLAUDE)
        for_ai(t)
        says(t, "Open failed", "The system did not open the browser.", seconds=15)
        same("a message that it is ready", [title for title, _ in t.app.messages() if "AI Redirect Ready" in title], [])
    finally:
        names[1].unlink(missing_ok=True)
        base.helpers()


@check("Google Lens from a preview without an answer", "From the preview, Lens gives up after 25 seconds", settings=QUIET)
def _(t):
    going = threading.Event()
    hang = lambda asked: going.wait(90) and (200, LINK)
    with World(t, {host: hang for host in ORDER}, sites=SITES) as world:
        try:
            ai(t, LENS)
            file = take(t)
            window = t.app.preview()
            move((window.area[0] + window.area[2]) // 2, (window.area[1] + window.area[3]) // 2)
            time.sleep(0.4)
            click(*preview_button(window, "Open in AI"))
            wait("the first host is asked", lambda: world.asked)
            began = world.asked[0].at
            says(t, "Google Lens upload failed", f"Saved to {file.name}", seconds=35)
            took = time.time() - began
            true(f"it took {took:.1f} s", 23.5 < took < 30)
            same("who was asked", [one.host for one in world.asked], ORDER[:2])
        finally:
            going.set()


@check("Google Lens from the shortcut without an answer", "Each gets 18 seconds, all together 60", settings=QUIET)
def _(t):
    going = threading.Event()
    hang = lambda asked: going.wait(120) and (200, LINK)
    with World(t, {host: hang for host in ORDER}, sites=SITES) as world:
        try:
            ai(t, LENS)
            file = for_ai(t)
            wait("the first host is asked", lambda: world.asked)
            began = world.asked[0].at
            says(t, "Google Lens upload failed", f"Saved to {file.name}", seconds=75)
            took = time.time() - began
            times = [one.at - began for one in world.asked]
            true(f"it took {took:.1f} s, with the hosts after {[round(one, 1) for one in times]}", 58 < took < 66)
            same("who was asked", [one.host for one in world.asked], ORDER[:4])
            true(f"each had 18 seconds: {times}", all(16.5 < after - before < 20 for before, after in zip(times, times[1:])))
            same("the page", [one for one in world.asked if one.host == "lens.google.com"], [])
        finally:
            going.set()


# Stickers

@check("stickers that are only in history", "Own stickers go in a stickers folder per month", settings=QUIET)
def _(t):
    with World(t, more.ONLINE):
        more.stickers(t, more.REMOVE_BG, SaveToFile=False)
        more.cut(t)
        folder = HISTORY / "stickers" / past.month()
        file = wait("a file in that folder", lambda: next(iter(folder.glob("*.png")), None) if folder.exists() else None, 12)
        wait("it is in history", lambda: [(row["file_path"], row["kind"]) for row in t.app.history()] == [(str(file), 2)])
        more.is_cut(file)
        same("other files", t.files(), [])
