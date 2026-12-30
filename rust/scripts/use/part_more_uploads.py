"""Uploads to the services with a fixed address, sites for AI and stickers made online. None of them ever gets anything.

`World` is all of the internet that OddSnap sees: it asks a proxy for the way to every server, and that proxy is in this
file. It answers for the services that a check names, and there is no way to any other. A browser asks Windows instead, so
for the pages that OddSnap opens there the names lead to this computer for a moment. The certificate for all these names is
trusted while the checks run, which is only right on a machine that is thrown away afterwards.
"""
from contextlib import contextmanager
from urllib.parse import quote

from base import *
from base import _open_clipboard

# Its helpers, without its checks. It is read once more for its own when all files are counted.
_before = len(CHECKS)
from part_uploads import *
del CHECKS[_before:]
sys.modules.pop("part_uploads", None)

MB = 1024 ** 2
IMGBB, CATBOX, LITTERBOX, GYAZO, FILE_IO, UGUU, TRANSFER_SH, DROPBOX, DRIVE, ONEDRIVE, GITHUB, SFTP, FREE, TMPFILES, GOFILE, IMGPILE = 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 16, 21, 22, 23, 24
CHATGPT, CLAUDE, GEMINI, LENS = 0, 1, 3, 4
AI_KEYS = {"AiRedirectHotkeyModifiers": 7, "AiRedirectHotkeyKey": 0x39}
WHERE = {
    "Litterbox": "litterbox.catbox.moe", "tmpfiles.org": "tmpfiles.org", "Uguu": "uguu.se", "Gofile": "upload.gofile.io", "Catbox": "catbox.moe", "Imgur": "api.imgur.com", "ImgBB": "api.imgbb.com",
    "Gyazo": "upload.gyazo.com", "file.io": "file.io", "imgpile": "cdn.imgpile.com",
}
# What answers for a name of `World`, also in a browser.
SITES = ["chatgpt.com", "claude.ai", "gemini.google.com", "lens.google.com", "github.com", "ko-fi.com", "www.paypal.com", "ffmpeg.org", "www.python.org", "getoddsnap.com", "apps.microsoft.com"]
OTHERS = ["content.dropboxapi.com", "api.dropboxapi.com", "www.googleapis.com", "graph.microsoft.com", "api.github.com", "api.remove.bg", "sdk.photoroom.com", "huggingface.co", "translation.googleapis.com", "s3.us-east-1.amazonaws.com", "*.example.test"]
LINK = "https://files.example.test/a%20b.png?x=1&y=2"
OPENED = "OddSnap opened this"
HOSTS = Path("C:/Windows/System32/drivers/etc/hosts")
_names = None


def names():
    """A certificate for all of them, trusted until this program ends."""
    global _names
    if _names:
        return _names
    if not os.environ.get("CI"):
        raise Fail("a certificate is only trusted on a machine of GitHub")
    WORK.mkdir(parents=True, exist_ok=True)
    key, file = WORK / "world.key", WORK / "world.crt"
    openssl = next((one for one in ("C:/Program Files/Git/usr/bin/openssl.exe", "C:/Program Files/Git/mingw64/bin/openssl.exe") if os.path.exists(one)), "openssl")
    also = ",".join(f"DNS:{name}" for name in dict.fromkeys(["localhost", *WHERE.values(), *SITES, *OTHERS]))
    made = subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=OddSnap check", "-addext", f"subjectAltName={also}",
                           "-addext", "extendedKeyUsage=serverAuth", "-keyout", str(key), "-out", str(file)], capture_output=True, text=True)
    true(f"a certificate: {made.stderr[-300:]}", file.exists() and key.exists())
    thumb = hashlib.sha1(ssl.PEM_cert_to_DER_cert(file.read_text())).hexdigest()
    atexit.register(lambda: subprocess.run(["certutil", "-delstore", "Root", thumb], capture_output=True))
    trusted = subprocess.run(["certutil", "-addstore", "-f", "Root", str(file)], capture_output=True, text=True)
    same(f"Windows trusts it: {trusted.stdout[-300:]}", trusted.returncode, 0)
    _names = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    _names.load_cert_chain(file, key)
    return _names


class Visit(BaseHTTPRequestHandler):
    """One connection to a server of `World`. Its "server" is the world, and its address the name that was asked for."""
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def handle(self):
        try:
            super().handle()
        except (OSError, ValueError):
            pass

    def host(self):
        return self.client_address[0] or (self.headers.get("Host") or "").split(":")[0]

    def handle_expect_100(self):
        self.server.questions.append(self.host())
        refusal = self.server.refuses.get(self.host())
        if not refusal:
            return super().handle_expect_100()
        self.server.asked.append(Asked(host=self.host(), method=self.command, path=self.path, headers=self.headers, body=None, size=0, at=time.time()))
        self.close_connection = True
        self.reply(refusal, b"", {"Connection": "close"})
        return False

    def reply(self, status, body, headers):
        self.send_response(status)
        for name, value in ({"Content-Length": str(len(body)), "Cache-Control": "no-store"} | headers).items():
            self.send_header(name, value)
        self.end_headers()
        self.wfile.write(body)

    def act(self):
        size = int(self.headers.get("Content-Length") or 0)
        if size > 64 * MB:
            left, body = size, None
            while left and (piece := self.rfile.read(min(left, 4 * MB))):
                left -= len(piece)
        else:
            body = self.rfile.read(size)
        one = Asked(host=self.host(), method=self.command, path=self.path, headers=self.headers, body=body, size=size, at=time.time(), handler=self)
        self.server.asked.append(one)
        answer = self.server.answers.get(one.host, (404, ""))
        answer = answer(one) if callable(answer) else answer
        if not answer:
            return
        status, text, *more = answer
        self.reply(status, text if isinstance(text, bytes) else text.encode("utf-8"), more[0] if more else {})

    do_GET = do_PUT = do_POST = do_HEAD = act


class World:
    """`answers`: name of a server -> (status, text or bytes, more headers), or a function that gets what was asked and can
    answer itself. `sites`: those that a browser finds here too. `refuses`: what they say before a large file is sent."""
    NAMES = ("HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "NO_PROXY", "no_proxy")

    def __init__(self, t, answers=None, sites=(), refuses=None):
        self.t, self.answers, self.sites, self.refuses = t, dict(answers or {}), sites, refuses or {}
        self.asked, self.questions, self.elsewhere, self.open, self.doors = [], [], [], [], []

    def __enter__(self):
        self.context = names()
        way = socket.create_server(("127.0.0.1", 0))
        self.doors.append(way)
        self.before = {name: os.environ.pop(name, None) for name in self.NAMES}
        os.environ["HTTPS_PROXY"] = f"http://127.0.0.1:{way.getsockname()[1]}"
        threading.Thread(target=self.let_in, args=(way, self.lead), daemon=True).start()
        try:
            if self.sites:
                self.open_sites()
        except BaseException:
            self.__exit__()
            raise
        return self

    def open_sites(self):
        for name in self.sites:
            self.answers.setdefault(name, (200, f"<title>{OPENED}</title><h1>{OPENED}</h1>", {"Content-Type": "text/html"}))
        for family, address in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
            door = socket.socket(family, socket.SOCK_STREAM)
            self.doors.append(door)
            try:
                door.bind((address, 443))
            except OSError as why:
                raise Fail(f"another program has the place of web pages: {why}") from None
            door.listen(16)
            threading.Thread(target=self.let_in, args=(door, lambda one: self.talk(one, "")), daemon=True).start()
        # A browser that is still open knows where these pages really are.
        subprocess.run(["taskkill", "/F", "/IM", "msedge.exe"], capture_output=True)
        self.hosts = HOSTS.read_bytes()
        atexit.register(self.close_sites)
        HOSTS.write_bytes(self.hosts + "".join(f"\r\n127.0.0.1 {name}\r\n::1 {name}" for name in self.sites).encode() + b"\r\n")
        subprocess.run(["ipconfig", "/flushdns"], capture_output=True)

    def close_sites(self):
        if getattr(self, "hosts", None) is not None:
            HOSTS.write_bytes(self.hosts)
            self.hosts = None
            subprocess.run(["ipconfig", "/flushdns"], capture_output=True)

    def __exit__(self, *_):
        del os.environ["HTTPS_PROXY"]
        os.environ.update({name: value for name, value in self.before.items() if value is not None})
        # The next check starts it without this one.
        self.t.app.stop()
        if self.sites:
            self.close_sites()
            self.close_browser()
        for one in (*self.doors, *self.open):
            try:
                one.close()
            except OSError:
                pass

    def close_browser(self):
        time.sleep(1)
        for window in windows_of():
            if OPENED in window.title:
                win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)

    def let_in(self, door, act):
        while True:
            try:
                one = door.accept()[0]
            except OSError:
                return
            self.open.append(one)
            threading.Thread(target=act, args=(one,), daemon=True).start()

    def lead(self, one):
        try:
            head = b""
            while b"\r\n\r\n" not in head:
                part = one.recv(1)
                if not part:
                    return
                head += part
            host = head.split()[1].decode().rsplit(":", 1)[0]
            if host not in self.answers:
                self.elsewhere.append(host)
                one.sendall(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                one.close()
                return
            one.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
            self.talk(one, host)
        except (OSError, IndexError, ValueError):
            one.close()

    def talk(self, one, host):
        try:
            safe = self.context.wrap_socket(one, server_side=True)
            self.open.append(safe)
            Visit(safe, (host, 0), self)
            safe.close()
        except (OSError, ValueError):
            pass

    def hosts_asked(self):
        """In their order, each once."""
        return list(dict.fromkeys(one.host for one in self.asked))

    def visited(self, host, path=None, seconds=100):
        """The browser asks for this page. A new browser needs its time."""
        def find():
            return next((one for one in self.asked if one.host == host and "Mozilla" in (one.headers.get("User-Agent") or "") and path in (None, one.path)), None)
        try:
            return wait(f"the browser opens https://{host}{path or ''}", find, seconds)
        except Fail as why:
            raise Fail(f"{why}; asked: {[(one.host, one.path) for one in self.asked]}; windows: {[(window.title, window.kind) for window in windows_of()][-8:]}") from None


def said(**more):
    return json.dumps(more)


def token(asked):
    return asked.headers["Authorization"]


def sends(t, world, to, link, name, **fields):
    """A capture goes there by itself. Everything that shows it is right, and what was asked is given back."""
    ready(t, to, **fields)
    file = take(t)
    same("the link in history", link_of(t, file), link)
    says(t, "Uploaded", "Link copied \u00b7 " + urlsplit(link).netloc.split(":")[0])
    copies(link)
    row = row_of(t, file)
    same("the host in history", (row["upload_provider"], row["file_name"]), (name, f"{name.lower()}_{file.name}"))
    same("other servers", world.elsewhere, [])
    return file


# Hosts that need nothing

def free_host(name, host, to, path, answer, link, field, *covers, more=None):
    @check(f"a capture goes to {name}", *covers, settings=AUTO)
    def _(t):
        with World(t, {host: answer}) as world:
            file = sends(t, world, to, link, name)
            same("requests", [(one.method, one.path) for one in world.asked], [("POST", path)])
            same("the form", world.asked[0].form(), {key: (None, value) for key, value in (more or {}).items()} | {field: (file.name, file.read_bytes())})


free_host("Litterbox", WHERE["Litterbox"], LITTERBOX, "/resources/internals/api.php", (200, "https://litter.example.test/a.png\n"), "https://litter.example.test/a.png", "fileToUpload", more={"reqtype": b"fileupload", "time": b"72h"})
free_host("tmpfiles.org", "tmpfiles.org", TMPFILES, "/api/v1/upload", (200, said(status="success", data={"url": "http://tmpfiles.org/123/shot.png"})), "https://tmpfiles.org/dl/123/shot.png", "file")
free_host("Uguu", WHERE["Uguu"], UGUU, "/upload?output=text", (200, "https://a.example.test/x.png\n"), "https://a.example.test/x.png", "files[]")
free_host("Gofile", WHERE["Gofile"], GOFILE, "/uploadfile", (200, said(status="ok", data={"downloadPage": "https://page.example.test/d/abc"})), "https://page.example.test/d/abc", "file")
free_host("Catbox", WHERE["Catbox"], CATBOX, "/user/api.php", (200, "https://files.example.test/x.png"), "https://files.example.test/x.png", "fileToUpload", more={"reqtype": b"fileupload"})
free_host("file.io", "file.io", FILE_IO, "/", (200, said(success=True, link="https://once.example.test/x")), "https://once.example.test/x", "file")


def too_large(name, *covers):
    """`covers` of each host together: they say its limit, so the check that proves it has to be this one."""
    def add(rows):
        @check(name, *covers, settings=QUIET)
        def _(t):
            with World(t) as world:
                for to, what, most, file, fields in rows:
                    ending = file.rsplit(".", 1)[1]
                    kind, tab, label = {"png": (0, None, "screenshot"), "gif": (1, VIDEOS, "GIF"), "mp4": (3, VIDEOS, "video")}[ending]
                    one = shot(file, 60, kind, png() if ending == "png" else b"-")
                    ready(t, to, one, before=lambda: os.truncate(one.path, most * MB + 1), **fields)
                    open_page(t, *([tab] if tab else []))
                    do(t, card(t, file, label), "Upload now")
                    same(f"what {what} says", error_of(t, one.path), f"File too large ({most}MB). {what} limit is {most}MB.")
                    t.app.stop()
                # The settings look for a new version when they open.
                same("requests", (world.asked, set(world.elsewhere) - {"github.com"}), ([], set()))
    return add


too_large("files over the limit of hosts without setup", "Temp Hosts (\"Recommended: free, no setup\"): 100 MB, tries several hosts", "Litterbox: no setup, 1 GB, gone after 72 hours", "tmpfiles.org: no setup, 100 MB, temporary, direct link",
          "Uguu: no setup, 128 MB, temporary", "Catbox: no setup, 200 MB, stays", "file.io: no setup, 100 MB, gone after the first download")([
    (FREE, "Filter between free/no-setup hosts", 100, "huge.mp4", {}), (LITTERBOX, "Litterbox", 1024, "huge.mp4", {}), (TMPFILES, "tmpfiles.org", 100, "huge.mp4", {}), (UGUU, "Uguu", 128, "huge.mp4", {}),
    (CATBOX, "Catbox", 200, "huge.mp4", {}), (FILE_IO, "file.io", 100, "huge.mp4", {}),
])
too_large("files over the limit of hosts for pictures", "Imgur: needs a client ID; 20 MB, GIFs 200 MB", "ImgBB: needs an API key; 32 MB", "imgpile: needs a token; 100 MB; link to the original", "Gyazo: needs a token; 25 MB; link to its page")([
    (IMGUR, "Imgur", 20, "huge.png", {"ImgurClientId": "id"}), (IMGUR, "Imgur", 200, "huge.gif", {"ImgurClientId": "id"}), (IMGBB, "ImgBB", 32, "huge.png", {"ImgBBApiKey": "k"}),
    (IMGPILE, "imgpile", 100, "huge.mp4", {"ImgPileApiToken": "k"}), (GYAZO, "Gyazo", 25, "huge.png", {"GyazoAccessToken": "k"}),
])
too_large("files over the limit of accounts", "Dropbox: needs a token; 150 MB; folder \"OddSnap\" by default", "Google Drive: needs a token; 5 GB; folder ID optional", "OneDrive: needs a token; 250 MB; folder \"OddSnap\" by default",
          "GitHub: needs a token and a repo; 100 MB; branch \"main\" by default")([
    (DROPBOX, "Dropbox", 150, "huge.mp4", {"DropboxAccessToken": "k"}), (DRIVE, "Google Drive", 5120, "huge.mp4", {"GoogleDriveAccessToken": "k"}), (ONEDRIVE, "OneDrive", 250, "huge.mp4", {"OneDriveAccessToken": "k"}),
    (GITHUB, "GitHub", 100, "huge.mp4", {"GitHubToken": "k", "GitHubRepo": "me/shots"}),
])


@check("a file that is too large for every other host goes to Gofile", "Gofile: no setup, no limit, link to a download page", settings=QUIET)
def _(t):
    page = "https://page.example.test/d/abc"
    with World(t, {WHERE["Gofile"]: (200, said(status="ok", data={"downloadPage": page}))}) as world:
        one = shot("huge.mp4", 60, 3, b"-")

        def grow():
            """All of it on the disk, or everything on this machine waits for that while OddSnap starts."""
            with open(one.path, "r+b") as file:
                file.truncate(1100 * MB)
                file.seek(1100 * MB - 1)
                file.write(b"-")
                file.flush()
                os.fsync(file.fileno())
            time.sleep(3)

        ready(t, GOFILE, one, before=grow)
        open_page(t, VIDEOS)
        do(t, card(t, "huge.mp4", "video"), "Upload now")
        same("the link", link_of(t, one.path, 50), page)
        same("requests", [one.path for one in world.asked], ["/uploadfile"])
        true(f"all of it came: {world.asked[0].size}", world.asked[0].size > 1100 * MB)


# The free hosts together

def bad(status=500):
    """What each of them says when it does not work."""
    return {WHERE["Litterbox"]: (status, "a"), "tmpfiles.org": (status, said(error="b")), WHERE["Uguu"]: (status, "c"), WHERE["Gofile"]: (status, said(status="error", message="d")), WHERE["Catbox"]: (status, "e")}


ORDER = [WHERE[name] for name in ("Litterbox", "tmpfiles.org", "Uguu", "Gofile", "Catbox")]


@check("the free hosts one after another", "It tries Litterbox, tmpfiles, Uguu, Gofile, then Catbox", settings=AUTO)
def _(t):
    with World(t, bad() | {WHERE["Catbox"]: (200, LINK)}) as world:
        ready(t, FREE)
        file = take(t)
        same("the link", link_of(t, file, 20), LINK)
        same("who was asked", [one.host for one in world.asked], ORDER)
        same("the host in history is the one that worked", row_of(t, file)["upload_provider"], "Catbox")
        copies(LINK)
        # The others are known to be down, so this one does not wait for them again.
        world.asked.clear()
        same("the link of the next one", link_of(t, take(t)), LINK)
        same("who was asked for the next one", [one.host for one in world.asked], [WHERE["Catbox"]])


@check("no free host works", "If all fail, every reason is listed", "That only counts when another host worked, so being offline blames nobody", settings=AUTO)
def _(t):
    with World(t, bad()) as world:
        ready(t, FREE)
        for n in range(2):
            world.asked.clear()
            why = error_of(t, take(t), 20)
            pieces = why.split(" | ")
            same("the hosts in the reason", [piece.split(":")[0] for piece in pieces], ["Litterbox", "tmpfiles.org", "Uguu", "Gofile", "Catbox"])
            for piece, own in zip(pieces, "abcde"):
                true(f"its own reason {own!r}: {piece!r}", piece.endswith(f": {own}") or own == "e" and "Catbox" in piece)
            same(f"who was asked, time {n + 1}", [one.host for one in world.asked], ORDER)
        says(t, "Upload failed", "Litterbox")


@check("free hosts that never answer", "Each host gets 25 seconds, all together 90, plus time for large files", settings=QUIET)
def _(t):
    """Two at once, because this takes two minutes: a small one, and one of 640 000 bytes that gets 10 seconds more."""
    going = threading.Event()
    hang = lambda asked: going.wait(150) and (200, LINK)
    small, large = shot("small.png", 60), shot("large.png", 70, data=png() + bytes(640_000 - len(png())))
    with World(t, {host: hang for host in ORDER}) as world:
        try:
            ready(t, FREE, small, large)
            open_page(t)
            do(t, card(t, "small.png"), "Upload now")
            do(t, card(t, "large.png"), "Upload now")
            of = lambda name: [one for one in world.asked if any(file == name for file, _ in one.form().values())]
            why = error_of(t, small.path, 110)
            true(f"all together: {why!r}", "timed out after 90 seconds" in why)
            true(f"each: {why!r}", "Litterbox: timed out after 25 seconds." in why)
            why = error_of(t, large.path, 40)
            # Twice the time for its size in all, because it can be sent again.
            true(f"all together for a large one: {why!r}", "timed out after 110 seconds" in why)
            true(f"each for a large one: {why!r}", "Litterbox: timed out after 35 seconds." in why)
            for one, long, all_of_it in (("small.png", 25, 90), ("large.png", 35, 110)):
                times = [asked.at for asked in of(one)]
                # Each host can take a little longer than its time. What is left for a fourth one says whether it is asked: 15
                # seconds for the small one, but only 5 for the large one.
                left = all_of_it - (times[2] - times[0]) - long if len(times) > 2 else 0
                asked = [asked.host for asked in of(one)]
                true(f"who was asked for {one}, with {left:.1f} seconds left for a fourth: {asked}", asked in [ORDER[:n] for n in (3, 4)] and (len(asked) == 4 or left < 4))
                between = [after - before for before, after in zip(times, times[1:])]
                true(f"seconds between the hosts for {one}: {between}", all(long - 1.5 < one < long + 3 for one in between))
        finally:
            going.set()


# Hosts with a key

@check("Imgur", "Imgur: an access token is optional, to upload to an account", settings=AUTO)
def _(t):
    link = "https://i.example.test/a.png"
    with World(t, {WHERE["Imgur"]: (200, said(success=True, data={"link": link, "deletehash": "h"}))}) as world:
        for more, who in (({}, "Client-ID my id"), ({"ImgurAccessToken": "my token"}, "Bearer my token")):
            world.asked.clear()
            file = sends(t, world, IMGUR, link, "Imgur", ImgurClientId="my id", **more)
            sent = world.asked[0]
            same("the request", (sent.method, sent.path, token(sent)), ("POST", "/3/image", who))
            same("the form", sent.form(), {"image": (file.name, file.read_bytes())})


@check("ImgBB, imgpile and Gyazo", settings=AUTO)
def _(t):
    original, page = "https://i.example.test/original.png", "https://page.example.test/1"
    answers = {WHERE["ImgBB"]: (200, said(success=True, data={"url": original, "delete_url": page})), WHERE["imgpile"]: (200, said(media={"urls": {"original": original, "thumb": page}})), WHERE["Gyazo"]: (200, said(permalink_url=page, url=original))}
    with World(t, answers) as world:
        file = sends(t, world, IMGBB, original, "ImgBB", ImgBBApiKey="a&b")
        sent = world.asked[-1]
        same("the request to ImgBB", (sent.method, sent.path), ("POST", "/1/upload?key=a%26b"))
        same("the form for ImgBB", sent.form(), {"name": (None, b"shot"), "image": (file.name, file.read_bytes())})
        file = sends(t, world, IMGPILE, original, "imgpile", ImgPileApiToken="secret")
        sent = world.asked[-1]
        same("the request to imgpile", (sent.method, sent.path, token(sent)), ("POST", "/api/v1/media", "Bearer secret"))
        same("the form for imgpile", sent.form(), {"file": (file.name, file.read_bytes())})
        file = sends(t, world, GYAZO, page, "Gyazo", GyazoAccessToken="secret")
        sent = world.asked[-1]
        same("the request to Gyazo", (sent.method, sent.path), ("POST", "/api/upload"))
        same("the form for Gyazo", sent.form(), {"access_token": (None, b"secret"), "imagedata": (file.name, file.read_bytes())})


@check("Dropbox", "Dropbox: a taken name gets a new one, and the link is for the new file", "Dropbox: the link shows the picture directly; an existing link is used again", settings=AUTO)
def _(t):
    has_link = False

    def share(asked):
        if asked.path == "/2/sharing/create_shared_link_with_settings":
            return (409, said(error_summary="shared_link_already_exists/.")) if has_link else (200, said(url="https://www.example.test/new.png?rlkey=k&dl=0"))
        return 200, said(links=[{"url": "https://www.example.test/old.png?dl=0"}])

    with World(t, {"content.dropboxapi.com": (200, said(path_lower="/oddsnap/shot (1).png")), "api.dropboxapi.com": share}) as world:
        for has_link, link, asks in ((False, "https://www.example.test/new.png?rlkey=k&raw=1", 2), (True, "https://www.example.test/old.png?raw=1", 3)):
            world.asked.clear()
            file = sends(t, world, DROPBOX, link, "Dropbox", DropboxAccessToken="secret")
            sent = world.asked[0]
            same("the upload", (sent.method, sent.path, sent.body == file.read_bytes()), ("POST", "/2/files/upload", True))
            about = json.loads(sent.headers["Dropbox-API-Arg"])
            same("where to, and never over another one", (about["path"], about["mode"], about["autorename"]), (f"/OddSnap/{file.name}", "add", True))
            same("the token", {token(one) for one in world.asked}, {"Bearer secret"})
            same("the link is for the new name", [json.loads(one.body)["path"] for one in world.asked[1:]], ["/oddsnap/shot (1).png"] * (asks - 1))


@check("Google Drive", "Google Drive: the file is made visible to anyone with the link", settings=AUTO)
def _(t):
    link = "https://drive.google.com/file/d/7/view"
    with World(t, {"www.googleapis.com": lambda asked: (200, "{}" if "/permissions" in asked.path else said(id="7"))}) as world:
        for more, parents in (({}, None), ({"GoogleDriveFolderId": "folder"}, ["folder"])):
            world.asked.clear()
            file = sends(t, world, DRIVE, link, "Google Drive", GoogleDriveAccessToken="secret", **more)
            upload, share = world.asked
            true(f"the upload: {upload.path}", upload.path.startswith("/upload/drive/v3/files?uploadType=multipart"))
            form = upload.form()
            about = json.loads(form["metadata"][1])
            same("name and folder", (about["name"], about.get("parents")), (file.name, parents))
            same("the file", form["file"][1] == file.read_bytes(), True)
            same("who may see it", (share.method, share.path, json.loads(share.body)), ("POST", "/drive/v3/files/7/permissions", {"role": "reader", "type": "anyone"}))
            same("the token", {token(one) for one in world.asked}, {"Bearer secret"})


@check("a large file to Google Drive", "Google Drive: files over 5 MB are sent in another way made for large files", settings=QUIET)
def _(t):
    data = png() + bytes(5 * MB + 1 - len(png()))
    right, over = shot("right.png", 60, data=data[:-1]), shot("over.png", 70, data=data)

    def answer(asked):
        if "uploadType=resumable" in asked.path:
            return 200, "", {"Location": "https://session.example.test/7?key=1"}
        return 200, said(id="7")

    with World(t, {"www.googleapis.com": answer, "session.example.test": answer}) as world:
        ready(t, DRIVE, right, over, GoogleDriveAccessToken="secret")
        open_page(t)
        do(t, card(t, "right.png"), "Upload now")
        link_of(t, right.path, 20)
        true("exactly 5 MB goes at once", "uploadType=multipart" in world.asked[0].path)
        world.asked.clear()
        do(t, card(t, "over.png"), "Upload now")
        same("the link", link_of(t, over.path, 20), "https://drive.google.com/file/d/7/view")
        first, sent, _ = world.asked
        same("it asks for an address first", (first.method, json.loads(first.body), first.headers["X-Upload-Content-Length"], first.headers["X-Upload-Content-Type"]), ("POST", {"name": "over.png"}, str(5 * MB + 1), "image/png"))
        same("the file goes there", (sent.method, sent.host, sent.path, sent.body == data), ("PUT", "session.example.test", "/7?key=1", True))


@check("OneDrive", "OneDrive: gives a view link for anyone", settings=AUTO)
def _(t):
    link = "https://view.example.test/i"
    with World(t, {"graph.microsoft.com": lambda asked: (200, said(link={"webUrl": link}) if asked.path.endswith("/createLink") else said(id="7"))}) as world:
        file = sends(t, world, ONEDRIVE, link, "OneDrive", OneDriveAccessToken="secret")
        upload, share = world.asked
        same("the upload", (upload.method, upload.path, upload.body == file.read_bytes()), ("PUT", f"/v1.0/me/drive/root:/OddSnap/{file.name}:/content", True))
        same("the link", (share.method, share.path, json.loads(share.body)), ("POST", "/v1.0/me/drive/items/7/createLink", {"type": "view", "scope": "anonymous"}))
        same("the token", {token(one) for one in world.asked}, {"Bearer secret"})


@check("GitHub", "GitHub: folder \"uploads\" by default", "GitHub: a file with the same name is replaced; gives the raw link", settings=AUTO)
def _(t):
    def answer(asked):
        if asked.method == "GET":
            return 200, said(sha="abc")
        return (200, "{}") if json.loads(asked.body).get("sha") == "abc" else (422, said(message="Invalid request. \"sha\" wasn't supplied."))

    with World(t, {"api.github.com": answer}) as world:
        ready(t, GITHUB, GitHubToken="secret", GitHubRepo="me/shots")
        file = take(t)
        place = f"/repos/me/shots/contents/uploads/{file.name}"
        same("the link", link_of(t, file), f"https://raw.githubusercontent.com/me/shots/main/uploads/{file.name}")
        same("requests", [(one.method, one.path) for one in world.asked], [("PUT", place), ("GET", f"{place}?ref=main"), ("PUT", place)])
        sent = json.loads(world.asked[2].body)
        same("the file", (base64.b64decode(sent["content"]) == file.read_bytes(), sent["branch"], sent["sha"]), (True, "main", "abc"))
        same("the token", {token(one) for one in world.asked}, {"Bearer secret"})


@check("large files with an old key", "Files over 5 MB to Dropbox, Azure, WebDAV and Amazon S3 ask first, so an old key is refused before sending", settings=QUIET)
def _(t):
    # Of the servers that speak S3 only those of Amazon are known to understand the question.
    there, amazon = "store.example.test", "s3.us-east-1.amazonaws.com"
    with World(t, {there: (201, ""), amazon: (200, ""), "content.dropboxapi.com": (200, "{}")}, refuses={there: 401, amazon: 401, "content.dropboxapi.com": 401}) as world:
        for to, fields in (
            (DROPBOX, {"DropboxAccessToken": "old"}), (AZURE, {"AzureBlobSasUrl": f"https://{there}/c?sig=1"}), (WEBDAV, {"WebDavUrl": f"https://{there}/dav", "WebDavUsername": "me", "WebDavPassword": "old"}),
            (S3, {"S3Endpoint": f"https://{amazon}", "S3Bucket": "b", "S3AccessKey": "a", "S3SecretKey": "old"}),
        ):
            world.asked.clear(), world.questions.clear()
            one = shot("large.png", 60, data=png() + bytes(5 * MB))
            ready(t, to, one, **fields)
            open_page(t)
            do(t, card(t, "large.png"), "Upload now")
            error_of(t, one.path, 20)
            same(f"questions, and what came of the file, for number {to}", (len(world.questions), [asked.body for asked in world.asked]), (1, [None]))


@check("SFTP that is not set up", settings=AUTO)
def _(t):
    """What is not set up. A server that speaks SFTP does not come with these machines, so nothing is sent here."""
    for fields, why in (
        ({"SftpHost": "localhost"}, "SFTP username not configured. Add or update it in Settings -> Uploads."),
        ({"SftpHost": "localhost", "SftpUsername": "me"}, "SFTP host key fingerprint not configured. Add or update it in Settings -> Uploads."),
        ({"SftpHost": "localhost", "SftpUsername": "me", "SftpHostKeyFingerprint": "12:34"}, "SFTP host key fingerprint not configured. Add or update it in Settings -> Uploads."),
    ):
        ready(t, SFTP, **fields)
        same("why", error_of(t, take(t)), why)


@check("transfer.sh is gone", settings=AUTO)
def _(t):
    """Someone who had it chosen gets the free hosts."""
    with World(t, bad() | {WHERE["Litterbox"]: (200, LINK)}) as world:
        begin(t, more={"ImageUploadDestination": TRANSFER_SH})
        same("the link", link_of(t, take(t)), LINK)
        same("who was asked", world.hosts_asked(), [WHERE["Litterbox"]])


# What is uploaded by itself

OWN = {"up.example.test": (200, said(url=LINK))}
TO_OWN = {"CustomUploadUrl": "https://up.example.test/up"}


@check("the result of an upload takes the place of the preview", "When the capture will be uploaded, the upload result shows instead of the preview", settings=AUTO)
def _(t):
    slow = Slow((200, said(url=LINK)))
    with World(t, {"up.example.test": slow}) as world:
        try:
            ready(t, CUSTOM, **TO_OWN)
            take(t)
            wait("the server has it", lambda: world.asked)
            time.sleep(1)
            same("previews and messages while it is sent", (t.app.find("Toast preview image"), t.app.messages()), (None, []))
            slow.go()
            says(t, "Uploaded", "files.example.test")
            same("previews afterwards", t.app.find("Toast preview image"), None)
        finally:
            slow.go()


@check("only copied is never uploaded", "A capture without a file is never uploaded", "A capture that is only copied is not saved and not put in history", settings=AUTO)
def _(t):
    with World(t, OWN) as world:
        ready(t, CUSTOM, **TO_OWN)
        t.app.capture("copy")
        drag(300, 300, 460, 390)
        t.app.no_overlay()
        same("what is copied", wait("a copied picture", copied_picture).size, (160, 90))
        time.sleep(2.5)
        same("files, history and requests", (t.files(), t.app.history(), world.asked), ([], [], []))
        # The same for one that is neither saved nor kept.
        ready(t, CUSTOM, top={"SaveToFile": False, "SaveHistory": False}, **TO_OWN)
        t.app.capture()
        drag(300, 300, 460, 390)
        t.app.preview()
        time.sleep(2)
        same("files, history and requests without saving", (t.files(), t.app.history(), world.asked), ([], [], []))
        # And this shows that the server would have got it.
        ready(t, CUSTOM, **TO_OWN)
        link_of(t, take(t))


# Sites for AI

def ai(t, provider, *shots, to=0, top=None, **fields):
    ready(t, to, *shots, top=AI_KEYS | (top or {}), AiChatProvider=provider, **fields)


def for_ai(t, saves=True):
    count = len(t.files("png")) + 1
    keys("ctrl+alt+shift+9")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    drag(300, 300, 460, 390)
    t.app.no_overlay()
    return t.file("png", count=count) if saves else None


def lens(link):
    return f"/uploadbyurl?url={quote(link, safe='')}&hl=en&country=us"


for _number, _name, _host, _path in ((CHATGPT, "ChatGPT", "chatgpt.com", "/"), (CLAUDE, "Claude", "claude.ai", "/new"), (GEMINI, "Gemini", "gemini.google.com", "/app")):
    @check(f"a capture is opened in {_name}", *(["For ChatGPT, Claude and Gemini the picture is copied and the site opens, to paste it with Ctrl+V", "A kept-open preview says \"AI Redirect Ready\"",
                                                 "AI shortcut: a normal capture that is then sent to the chosen AI site", "AI shortcut takes the usual screenshot and sends it on to the AI"] if _number == CHATGPT else []), settings=AUTO)
    def _(t, number=_number, name=_name, host=_host, path=_path):
        with World(t, OWN, sites=SITES) as world:
            # The host for uploads gets nothing of it.
            ai(t, number, to=CUSTOM, top={"ToastDurationSeconds": 1}, **TO_OWN)
            file = for_ai(t)
            world.visited(host, path)
            says(t, "AI Redirect Ready", f"Opened {name}. This toast is pinned so you can drag the image in or press Ctrl+V.")
            picture = wait("the picture is copied", copied_picture)
            with Image.open(file) as own:
                true("it is the capture", picture.size == own.size and not differs(own.convert("RGB"), picture.convert("RGB")))
            # A usual one would be gone by now.
            time.sleep(4)
            says(t, "AI Redirect Ready", seconds=1)
            true("with the picture in it", t.app.find("Toast preview image"))
            same("the host for uploads", [one for one in world.asked if one.host == "up.example.test"], [])


@check("an AI site while the clipboard is taken", "If copying fails, it says to drag the preview in instead", settings=QUIET, errors=True)
def _(t):
    with World(t, sites=SITES) as world:
        ai(t, CLAUDE)
        keys("ctrl+alt+shift+9")
        wait("the capture screen", t.app.overlay)
        time.sleep(0.3)
        _open_clipboard()
        try:
            drag(300, 300, 460, 390)
            world.visited("claude.ai", "/new")
            says(t, "AI Redirect Ready", "Opened Claude. Clipboard copy failed; drag the image from this pinned toast.", seconds=25)
        finally:
            win32clipboard.CloseClipboard()


@check("AI as host", "With AI as host only AI captures are sent", settings=AUTO)
def _(t):
    with World(t, sites=SITES) as world:
        ai(t, CLAUDE, to=AI)
        take(t)
        t.app.preview()
        time.sleep(3)
        same("pages for a usual capture", world.asked, [])
        t.app.calm()
        for_ai(t)
        world.visited("claude.ai", "/new")
        says(t, "AI Redirect Ready", "Opened Claude.")


@check("AI captures skip the editor and the backdrop", "Copy-only and AI captures skip the editor", "A backdrop is added if that setting is on, not for AI", settings=QUIET)
def _(t):
    size = lambda file: Image.open(file).size
    with World(t, sites=SITES) as world:
        ai(t, CLAUDE, top={"AddBackdrop": True})
        w, h = size(take(t))
        true(f"a usual one gets the backdrop: {(w, h)}", w > 170 and h > 100)
        t.app.calm()
        same("one for AI does not", size(for_ai(t)), (160, 90))
        world.visited("claude.ai", "/new")
        world.close_browser()
        ai(t, CLAUDE, top={"OpenEditorAfterCapture": True})
        world.asked.clear()
        for_ai(t)
        world.visited("claude.ai", "/new")
        same("editors for one for AI", t.app.windows("Edit picture"), [])
        world.close_browser()
        t.app.calm()
        t.app.capture("copy")
        drag(300, 300, 460, 390)
        wait("a copied picture", copied_picture)
        time.sleep(2)
        same("editors for one that is only copied", t.app.windows("Edit picture"), [])
        t.app.capture()
        drag(300, 300, 460, 390)
        t.app.window("Edit picture", 10)


@check("a capture is opened in Google Lens", "Google Lens uploads the picture first and then opens Lens with it", "Lens uses Temp Hosts by default, or another chosen host", "The Lens link is saved in history", settings=QUIET)
def _(t):
    catbox = "https://files.example.test/other.png"
    with World(t, bad() | {WHERE["Litterbox"]: (200, LINK), WHERE["Catbox"]: (200, catbox)}, sites=SITES) as world:
        # The tool and its host are the usual ones.
        begin(t, more=AI_KEYS)
        file = for_ai(t)
        page = world.visited("lens.google.com", lens(LINK))
        same("who got the picture", [(one.host, one.form()["fileToUpload"][1] == file.read_bytes()) for one in world.asked if one.method == "POST"], [(WHERE["Litterbox"], True)])
        true("before the page was opened", world.asked[0].at < page.at)
        says(t, "Google Lens Ready", "Opened from Litterbox.")
        same("history", link_of(t, file), LINK)
        row = row_of(t, file)
        same("where it is", (row["upload_provider"], row["upload_error"]), ("Litterbox", None))
        world.close_browser()
        world.asked.clear()
        ai(t, LENS, AiChatUploadDestination=CATBOX)
        file = for_ai(t)
        world.visited("lens.google.com", lens(catbox))
        same("who got the picture with another host", [one.host for one in world.asked if one.method == "POST"], [WHERE["Catbox"]])
        same("history", link_of(t, file), catbox)


@check("Google Lens tries other hosts", "If that host fails it tries Litterbox, TmpFiles, Uguu, Gofile, ImgBB, Imgur and Catbox", "Hosts that are not set up are skipped", settings=QUIET)
def _(t):
    refusal = (500, said(error="no"))
    names = ("Litterbox", "tmpfiles.org", "Uguu", "Gofile", "ImgBB", "Imgur", "Catbox")
    answers = {WHERE[name]: refusal for name in names} | {WHERE["Gyazo"]: refusal, WHERE["Catbox"]: (200, LINK)}
    with World(t, answers, sites=SITES) as world:
        for fields, wanted in (
            ({"AiChatUploadDestination": GYAZO, "GyazoAccessToken": "k", "ImgBBApiKey": "k", "ImgurClientId": "k"}, ["Gyazo", *names]),
            ({"AiChatUploadDestination": GYAZO}, ["Litterbox", "tmpfiles.org", "Uguu", "Gofile", "Catbox"]),
        ):
            world.asked.clear()
            ai(t, LENS, **fields)
            file = for_ai(t)
            same("the link", link_of(t, file, 20), LINK)
            same("who was asked", [one.host for one in world.asked if one.method == "POST"], [WHERE[name] for name in wanted])
            says(t, "Google Lens Ready", "Opened from Catbox.")
            world.visited("lens.google.com", lens(LINK))
            world.close_browser()


@check("Google Lens without an answer", "From the preview, Lens gives up after 25 seconds", settings=QUIET)
def _(t):
    going = threading.Event()
    hang = lambda asked: going.wait(90) and (200, LINK)
    with World(t, {host: hang for host in ORDER}, sites=SITES) as world:
        try:
            ai(t, LENS)
            file = take(t)
            t.app.preview()
            left, top, right, bottom = t.app.preview().area
            move((left + right) // 2, (top + bottom) // 2)
            t.app.press("Open in AI")
            wait("the first host is asked", lambda: world.asked)
            began = world.asked[0].at
            says(t, "Google Lens upload failed", f"Saved to {file.name}", seconds=35)
            took = time.time() - began
            true(f"it took {took:.1f} s", 23.5 < took < 29)
            same("who was asked", [one.host for one in world.asked], ORDER[:2])
            second = world.asked[1].at - began
            true(f"the second one after {second:.1f} s", 17 < second < 20)
            same("the page", [one for one in world.asked if one.host == "lens.google.com"], [])
        finally:
            going.set()


@check("a capture that is gone is not opened in a site", "A missing capture says it was moved or deleted", settings=QUIET)
def _(t):
    with World(t, sites=SITES) as world:
        one = shot("gone.png")
        ai(t, CLAUDE, one)
        open_page(t)
        rows_of_menu(t, card(t, "gone.png"))
        t.app.press("Open in", kind="menu item")
        row = t.app.part("Claude", kind="menu item")
        # Its card and the menu go soon after it, so this has to be fast.
        Path(one.path).unlink()
        row.click()
        wait("it says so", lambda: any("no longer on disk" in body for _, body in t.app.messages()), 10)
        time.sleep(3)
        same("pages", [one for one in world.asked if not one.path.endswith("releases.win-x64.json")], [])


class NoBrowser:
    """The program for web pages is one that is not there. Only for this user, and only while this is open."""

    def __enter__(self):
        import winreg
        self.made = []
        kinds = {"https"}
        for place in (r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoiceLatest\ProgId"):
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, place) as key:
                    kinds.add(winreg.QueryValueEx(key, "ProgId")[0])
            except OSError:
                pass
        for kind in kinds:
            place = rf"Software\Classes\{kind}\shell\open\command"
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, place) as key:
                    before = winreg.QueryValueEx(key, "")[0]
            except OSError:
                before = None
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, place) as key:
                winreg.SetValueEx(key, "", 0, winreg.REG_SZ, r'"C:\use\no such browser.exe" "%1"')
            self.made.append((place, before))
        ctypes.windll.shell32.SHChangeNotify(0x08000000, 0, None, None)
        return self

    def __exit__(self, *_):
        import winreg
        for place, before in self.made:
            if before is None:
                winreg.DeleteKey(winreg.HKEY_CURRENT_USER, place)
            else:
                with winreg.CreateKey(winreg.HKEY_CURRENT_USER, place) as key:
                    winreg.SetValueEx(key, "", 0, winreg.REG_SZ, before)
        ctypes.windll.shell32.SHChangeNotify(0x08000000, 0, None, None)


@check("a site while no browser works", "If no browser opens, it says so", settings=QUIET)
def _(t):
    with World(t, sites=SITES) as world, NoBrowser():
        ai(t, CLAUDE)
        for_ai(t)
        says(t, "Open failed", "Windows did not open the browser.", seconds=15)
        same("a message that it is ready", [title for title, _ in t.app.messages() if title == "AI Redirect Ready"], [])
        same("pages", world.asked, [])


# The settings for AI

FOLD = "Capture straight into an AI tool with a shortcut"


@check("the test for an AI tool", "A test button tries the AI choice and opens it", "Test AI redirect opens the AI tool in the browser", "AI tools are in a closed section", settings=QUIET)
def _(t):
    with World(t, sites=SITES) as world:
        ready(t, 0, AiChatProvider=CLAUDE)
        open_uploads(t)
        fold = into_view(t, FOLD)
        there = lambda: [part.name for part in t.app.parts(SETTINGS) if part.is_shown and part.kind != "text" and part.name in ("AI tool", "Test AI redirect")]
        same("before it is opened", there(), [])
        fold.click()
        wait("after it is opened", lambda: set(there()) >= {"AI tool"})
        into_view(t, "Test AI redirect", "button").click()
        world.visited("claude.ai", "/new")
        says(t, "AI redirect works", "Claude")


@check("the test for Google Lens", "Test with Google Lens uploads a tiny picture first, then opens Lens", "It can follow the host chosen for uploads", settings=QUIET)
def _(t):
    page = "https://page.example.test/d/abc.png"
    with World(t, bad() | {WHERE["Litterbox"]: (200, LINK), WHERE["Gofile"]: (200, said(status="ok", data={"downloadPage": page}))}, sites=SITES) as world:
        ready(t, GOFILE, AiChatProvider=LENS)
        open_uploads(t)
        into_view(t, FOLD).click()
        time.sleep(0.6)
        into_view(t, "Test AI redirect", "button").click()
        world.visited("lens.google.com", lens(LINK))
        says(t, "Google Lens works", LINK)
        sent = [one for one in world.asked if one.method == "POST"]
        same("who got it", [one.host for one in sent], [WHERE["Litterbox"]])
        with Image.open(io.BytesIO(sent[0].form()["fileToUpload"][1])) as picture:
            same("the picture", (picture.format, picture.size), ("PNG", (1, 1)))
        world.close_browser()
        to_front = t.app.window(SETTINGS)
        # Windows lets a program do that right after a key.
        user32.keybd_event(0x87, 0, 0, 0), user32.keybd_event(0x87, 0, 2, 0)
        user32.SetForegroundWindow(to_front.handle)
        time.sleep(0.6)
        world.asked.clear()
        into_view(t, "Synced with Images uploads").click()
        wait("it is saved", lambda: t.app.settings()["ImageUploadSettings"].get("AiChatUploadDestinationSynced") is True)
        into_view(t, "Test AI redirect", "button").click()
        world.visited("lens.google.com", lens(page))
        same("who got it now", [one.host for one in world.asked if one.method == "POST"], [WHERE["Gofile"]])


@check("no shortcut for AI at first", "A shortcut for AI captures can be set; none by default", fresh=True)
def _(t):
    same("its keys", [t.app.settings().get(name, 0) for name in AI_KEYS], [0, 0])
    keys("ctrl+alt+shift+9")
    time.sleep(1)
    same("the capture screen", t.app.overlay(), None)
    ai(t, -1)
    file = for_ai(t)
    says(t, "AI Redirect not configured", f"Saved to {file.name}", "Choose an AI Redirect provider in Settings -> Uploads.")


# Stickers made online

def cut_out():
    """The left half is gone, and red is hidden in what is gone. The right half is blue, with a soft line between."""
    picture = Image.new("RGBA", (160, 90), (255, 0, 0, 0))
    picture.paste((20, 60, 200, 255), (80, 0, 160, 90))
    picture.paste((20, 60, 200, 128), (78, 0, 80, 90))
    data = io.BytesIO()
    picture.save(data, "PNG")
    return data.getvalue()


ONLINE = {"api.remove.bg": (200, cut_out()), "sdk.photoroom.com": (200, cut_out())}
REMOVE_BG = {"Provider": 1, "RemoveBgApiKey": "my key"}
PHOTOROOM = {"Provider": 2, "PhotoroomApiKey": "my key"}


def stickers(t, how, to=0, fields=None, **top):
    ready(t, to, top={"StickerUploadSettings": how} | top, **(fields or {}))


def cut(t):
    t.app.capture("sticker")
    drag(300, 300, 460, 390)
    t.app.no_overlay()


def is_cut(file):
    with Image.open(file) as picture:
        same("the file is a PNG", picture.format, "PNG")
        found, wanted = numpy.asarray(picture.convert("RGBA")).astype(int), numpy.asarray(Image.open(io.BytesIO(cut_out()))).astype(int)
    same("its size", found.shape, wanted.shape)
    same("how much is seen of each place", (found[..., 3] == wanted[..., 3]).all(), True)
    seen = wanted[..., 3] > 0
    true("its colors", (abs(found - wanted)[seen] <= 1).all())


@check("a sticker from Remove.bg", "Online stickers do not get the outline or shadow when made", "Sticker: shows \"Processing, please wait...\"", "\"Processing, please wait...\" shows meanwhile", "Sticker: always saved as PNG, name ends in _sticker", settings=QUIET)
def _(t):
    slow = Slow(ONLINE["api.remove.bg"])
    with World(t, {"api.remove.bg": slow}) as world:
        try:
            stickers(t, REMOVE_BG | {"AddShadow": True, "AddStroke": True}, CaptureImageFormat=1)
            cut(t)
            wait("the service has it", lambda: world.asked)
            says(t, "Sticker", "Processing, please wait...")
            same("files", t.files(), [])
            slow.go()
            file = t.file("png")
            same("its name", file.name, "shot_sticker.png")
            # With the outline or the shadow it would be larger.
            is_cut(file)
            t.app.preview()
            sent = world.asked[0]
            same("the request", (sent.method, sent.path, sent.headers["X-Api-Key"]), ("POST", "/v1.0/removebg", "my key"))
            form = sent.form()
            same("the fields", (sorted(form), form["size"][1]), (["image_file", "size"], b"auto"))
            with Image.open(io.BytesIO(form["image_file"][1])) as picture:
                same("the area that was chosen", place_of(picture.convert("RGB")), (300, 300, 460, 390))
            row = row_soon(t, file)
            same("history", (row["kind"], row["upload_provider"]), (2, "Remove.bg"))
        finally:
            slow.go()


@check("a sticker from Photoroom", settings=QUIET)
def _(t):
    with World(t, ONLINE) as world:
        stickers(t, PHOTOROOM)
        cut(t)
        is_cut(t.file("png"))
        same("the request", [(one.host, one.method, one.path, one.headers["x-api-key"], sorted(one.form())) for one in world.asked], [("sdk.photoroom.com", "POST", "/v1/segment", "my key", ["image_file"])])


@check("stickers without a key", "Remove.bg needs an own API key", "Photoroom needs an own API key", "Sticker: says what to set up if the model, key or provider is missing", settings=QUIET)
def _(t):
    with World(t, ONLINE) as world:
        for how, why in (({"Provider": 0}, "Choose a sticker provider in Settings > Stickers."), ({"Provider": 1}, "Add your Remove.bg API key in Settings > Stickers."),
                         ({"Provider": 2}, "Add your Photoroom API key in Settings > Stickers."), ({"Provider": 3}, "Go to Settings > Stickers and select Download model.")):
            stickers(t, how)
            cut(t)
            says(t, "Sticker setup needed", why)
        same("requests", (world.asked, world.elsewhere), ([], []))
        same("files", t.files(), [])


@check("a sticker that fails", "A failure says \"Sticker failed\"", "Sticker: \"Sticker failed\" with a way to its settings on an error", "Online answers over 64 MB are refused", settings=QUIET)
def _(t):
    failed = "Check your model or provider in Settings > Stickers and try again."
    with World(t, {"api.remove.bg": (402, said(errors=[{"title": "Insufficient credits"}]))}) as world:
        stickers(t, REMOVE_BG)
        cut(t)
        says(t, "Sticker failed", failed)
        true("the log knows why", "Insufficient credits" in t.app.log())
        t.app.calm()
        # It only says how much it would be, and that is enough.
        world.answers["api.remove.bg"] = lambda asked: (200, b"", {"Content-Length": str(64 * MB + 1)})
        cut(t)
        says(t, "Sticker failed", failed)
        wait("the log knows why this time", lambda: "Response exceeded the 64 MB limit." in t.app.log(), 4)
        same("files", t.files(), [])
        t.app.press("Open Sticker Settings")
        t.app.window(SETTINGS, 12)
        t.app.part("Sticker provider", window=SETTINGS, kind="combo box", seconds=12)


@check("stickers upload like screenshots", "Stickers follow the screenshots setting", "Stickers are copied, previewed and uploaded like screenshots", settings=QUIET)
def _(t):
    with World(t, ONLINE | OWN) as world:
        for on in (False, True):
            world.asked.clear()
            stickers(t, REMOVE_BG, CUSTOM, TO_OWN, AutoUploadScreenshots=on)
            copy()
            cut(t)
            file = t.file("png")
            if not on:
                t.app.preview()
            if on:
                same("the link", link_of(t, file), LINK)
                sent = next(one for one in world.asked if one.host == "up.example.test")
                same("what was sent", sent.form(), {"file": (file.name, file.read_bytes())})
                says(t, "Uploaded", "files.example.test")
                copies(LINK)
            else:
                same("the picture is copied", wait("a picture", copied_picture).size, (160, 90))
                time.sleep(2)
                same("requests with the setting off", world.hosts_asked(), ["api.remove.bg"])


@check("a sticker without a preview", "A sticker with the preview off shows \"Sticker copied\" or \"Sticker ready\"", settings=QUIET)
def _(t):
    with World(t, ONLINE):
        for after, title in ((0, "Sticker copied"), (3, "Sticker ready")):
            stickers(t, REMOVE_BG, AfterCapture=after)
            copy()
            cut(t)
            t.app.message(title, 12)
            same("previews", t.app.find("Toast preview image"), None)
            is_cut(t.file("png"))
            same("a picture is copied", bool(copied_picture()), after == 0)


# The page about stickers

def model(folder, name):
    """Only its size is looked at before it is used."""
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / f"{name}.onnx"
    file.write_bytes(bytes(MB))
    return file


OF_REMBG = Path.home() / ".u2net"


@contextmanager
def without_models():
    """Those of the other program are somewhere else than the settings."""
    had = OF_REMBG.exists()
    if had:
        raise Fail(f"{OF_REMBG} is there already")
    try:
        yield
    finally:
        shutil.rmtree(OF_REMBG, ignore_errors=True)


def open_stickers(t):
    window = open_uploads(t)
    page_tab(t, "Stickers")
    t.app.part("Sticker provider", window=SETTINGS, kind="combo box", seconds=12)
    return window


@check("removing a sticker model", "Models can be removed again", settings=QUIET)
def _(t):
    with World(t) as world, without_models():
        files = []

        def put():
            # Of OddSnap itself, and of the rembg program.
            files[:] = [model(DATA / "rembg/models", "u2netp"), model(OF_REMBG, "u2netp"), model(DATA / "rembg/models", "u2net")]

        begin(t, before=put, more={"StickerUploadSettings": {"Provider": 3}})
        open_stickers(t)
        wait("it is ready", lambda: "Ready to create stickers." in t.app.text(SETTINGS))
        button = into_view(t, "Download sticker model", "button")
        same("what the button says", button.letters, "Remove model")
        button.click()
        asks(t, "Remove sticker model")
        true("which one", "Remove the downloaded U2Netp (Fastest, Lowest quality) sticker model?" in t.app.text())
        answer_question(t, "Cancel")
        same("files after Cancel", [file.exists() for file in files], [True] * 3)
        into_view(t, "Download sticker model", "button").click()
        asks(t, "Remove sticker model")
        answer_question(t, "Remove")
        t.app.message("Sticker engine")
        same("files", [file.exists() for file in files], [False, False, True])
        wait("the page knows it", lambda: "Download a model to create stickers." in t.app.text(SETTINGS))
        wait("the button is the first one again", lambda: into_view(t, "Download sticker model", "button").letters == "Download model")
        # The settings look for a new version when they open.
        same("other servers", set(world.elsewhere) - {"github.com"}, set())


@check("removing all sticker models", "Advanced: Remove all models, shown only when there are any, asks first", "Advanced: Open engine project", settings=QUIET)
def _(t):
    with World(t, sites=SITES) as world, without_models():
        begin(t, more={"StickerUploadSettings": {"Provider": 3}})
        open_stickers(t)
        shown = lambda: [part for part in t.app.parts(SETTINGS) if part.is_shown and part.kind == "button" and part.name in ("Remove sticker models", "Open sticker engine project")]
        into_view(t, "Advanced model actions").click()
        wait("it opens", shown)
        same("without a model", [part.name for part in shown()], ["Open sticker engine project"])
        into_view(t, "Open sticker engine project", "button").click()
        page = world.visited("github.com")
        true(f"a page about the model: {page.path}", page.path.count("/") >= 2)
        world.close_browser()
        files = []
        begin(t, before=lambda: files.extend([model(DATA / "rembg/models", "u2netp"), model(OF_REMBG, "isnet-general-use")]), more={"StickerUploadSettings": {"Provider": 3}})
        open_stickers(t)
        into_view(t, "Advanced model actions").click()
        time.sleep(0.5)
        for button, left in (("Cancel", [True, True]), ("Remove", [False, False])):
            into_view(t, "Remove sticker models", "button").click()
            asks(t, "Remove Models")
            answer_question(t, button)
            time.sleep(0.8)
            same(f"files after {button}", [file.exists() for file in files], left)
        wait("the button goes with them", lambda: [part.name for part in shown()] == ["Open sticker engine project"])


@check("a sticker model that cannot be downloaded", "Copy details button shows only after a failure", settings=QUIET, errors=True)
def _(t):
    with World(t, {"github.com": (503, "")}) as world, without_models():
        begin(t, more={"StickerUploadSettings": {"Provider": 3}})
        open_stickers(t)
        details = lambda: [part for part in t.app.parts(SETTINGS) if part.name == "Copy sticker setup details" and part.is_shown]
        into_view(t, "Download sticker model", "button")
        same("the button before", details(), [])
        into_view(t, "Download sticker model", "button").click()
        says(t, "Sticker model setup failed", seconds=30)
        true("it asked for something", world.asked or world.elsewhere)
        wait("the page says it", lambda: "Sticker setup failed. Try again or select Copy details." in t.app.text(SETTINGS))
        copy()
        into_view(t, "Copy sticker setup details", "button").click()
        says(t, "Copied", "Sticker details copied to clipboard.")
        true(f"what is copied: {copied_text()!r}", copied_text())
        same("files that are left", list((DATA / "rembg").rglob("*.*")) if (DATA / "rembg").exists() else [], [])
        # Another start does not know it any more, or still says it: both have a way to try again.
        true("it can be tried again", into_view(t, "Download sticker model", "button").has("disabled") is False)


@check("shadow and outline of stickers are saved", "Add drop shadow: on or off, default off", "Add white outline: on or off, default off", settings=QUIET)
def _(t):
    begin(t)
    open_stickers(t)
    now = lambda: [(t.app.settings().get("StickerUploadSettings") or {}).get(name) or False for name in ("AddShadow", "AddStroke")]
    same("at first", now(), [False, False])
    for n, name in enumerate(("Add drop shadow", "Add white outline")):
        part = into_view(t, name)
        true(f"{name} is off", part.has("off"))
        part.click()
        wait(f"{name} is saved", lambda: now()[n] is True)
    t.app.restart()
    open_stickers(t)
    for name in ("Add drop shadow", "Add white outline"):
        true(f"{name} is still on", into_view(t, name).has("on"))
