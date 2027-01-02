"""Uploads: to servers of this file on this computer, never to a real one.

OddSnap only sends to https, so a certificate for "localhost" is made and trusted while these checks run. That is only
right on a machine that is thrown away afterwards. The services with a fixed address on the internet never get anything:
of those only what happens without their key is looked at.
"""
import atexit
import base64
import hashlib
import hmac
import socket
import socketserver
import ssl
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote, urlsplit

import win32file

from base import *
from base import _open_clipboard

# Its helpers, without its checks.
_before = len(CHECKS)
from part_history import OUTSIDE, SETTINGS, VIDEOS, answer as answer_question, asks, begin, card, choose, do, no_card, open_page, png, rows_of_menu, shot
del CHECKS[_before:]

IMGUR, IMMICH, AZURE, FTP, WEBDAV, S3, CUSTOM, AI = 1, 14, 12, 15, 17, 18, 19, 20
AUTO = {"AutoUploadScreenshots": True, "AutoIndexImages": False}
QUIET = {"AutoIndexImages": False}
GB = 1024 ** 3


# The servers

_context = None


def certificate():
    """Trusted until this program ends."""
    global _context
    if _context:
        return _context
    if not os.environ.get("CI"):
        raise Fail("a certificate is only trusted on a machine of GitHub")
    key, file = WORK / "server.key", WORK / "server.crt"
    openssl = next((one for one in ("C:/Program Files/Git/usr/bin/openssl.exe", "C:/Program Files/Git/mingw64/bin/openssl.exe") if os.path.exists(one)), "openssl")
    made = subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                           "-addext", "extendedKeyUsage=serverAuth", "-keyout", str(key), "-out", str(file)], capture_output=True, text=True)
    true(f"a certificate: {made.stderr[-300:]}", file.exists() and key.exists())
    thumb = hashlib.sha1(ssl.PEM_cert_to_DER_cert(file.read_text())).hexdigest()
    atexit.register(lambda: subprocess.run(["certutil", "-delstore", "Root", thumb], capture_output=True))
    trusted = subprocess.run(["certutil", "-addstore", "-f", "Root", str(file)], capture_output=True, text=True)
    same(f"Windows trusts it: {trusted.stdout[-300:]}", trusted.returncode, 0)
    _context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    _context.load_cert_chain(file, key)
    return _context


class Asked(SimpleNamespace):
    """What came. `body` is None when it was refused before that."""

    def form(self):
        """The fields of a web form: name -> (name of the file, content)."""
        mark = b"--" + self.headers["Content-Type"].split("boundary=")[1].strip('"').encode()
        found = {}
        for piece in self.body.split(mark)[1:-1]:
            head, _, content = piece.partition(b"\r\n\r\n")
            head = head.decode("utf-8")
            file = re.search(r'filename="([^"]*)"', head)
            found[re.search(r'[; ]name="([^"]*)"', head)[1]] = (file and file[1], content[:-2])
        return found


class Web:
    """Answers like `answer` says: (status, text or bytes, more headers), or a function that gets what was asked."""

    def __init__(self):
        self.answer, self.asked, self.questions, self.on_question = (200, ""), [], [], None
        web = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *_):
                pass

            def handle_expect_100(self):
                web.questions.append(self.path)
                if web.on_question == "hang up":
                    self.close_connection = True
                    return False
                if web.on_question:
                    if web.on_question != 417:
                        web.asked.append(Asked(method=self.command, path=self.path, headers=self.headers, body=None))
                    self.reply(web.on_question, b"", {"Connection": "close"})
                    self.close_connection = True
                    return False
                return super().handle_expect_100()

            def reply(self, status, body, headers):
                self.send_response(status)
                for name, value in ({"Content-Length": str(len(body))} | headers).items():
                    if value is not None:
                        self.send_header(name, value)
                self.end_headers()
                self.wfile.write(body)

            def act(self):
                body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                one = Asked(method=self.command, path=self.path, headers=self.headers, body=body, handler=self)
                web.asked.append(one)
                answer = web.answer(one) if callable(web.answer) else web.answer
                if answer is None:
                    return
                status, text, *more = answer
                self.reply(status, text if isinstance(text, bytes) else text.encode("utf-8"), more[0] if more else {})

            def handle(self):
                # The other side may leave at any time.
                try:
                    super().handle()
                except OSError:
                    pass

            do_GET = do_PUT = do_POST = act

        class Server(ThreadingHTTPServer):
            daemon_threads = True

            def server_bind(self):
                socketserver.TCPServer.server_bind(self)
                self.server_name, self.server_port = "localhost", self.server_address[1]

            def handle_error(self, *_):
                pass

        class Server6(Server):
            address_family = socket.AF_INET6

        context = certificate()
        first = Server(("127.0.0.1", 0), Handler)
        self.port = first.server_port
        servers = [first]
        try:
            servers.append(Server6(("::1", self.port), Handler))
        except OSError:
            pass
        for server in servers:
            # The handshake is done by the thread of each visitor.
            server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
            threading.Thread(target=server.serve_forever, daemon=True).start()

    def url(self, path=""):
        return f"https://localhost:{self.port}{path}"


_web = None


def web(answer=(200, "")):
    """The server, as if it was new."""
    global _web
    if _web is None:
        _web = Web()
    _web.answer, _web.asked, _web.questions, _web.on_question = answer, [], [], None
    return _web


def web_now():
    return _web


def ready(t, to, *shots, top=None, before=None, **fields):
    """Starts OddSnap with this service chosen and these fields filled in. `top`: other settings."""
    begin(t, *shots, before=before, more={"ImageUploadDestination": to, "ImageUploadSettings": fields} | (top or {}))
    same("the service that is chosen", t.app.settings().get("ImageUploadDestination"), to)


def to_custom(t, server, *shots, **more):
    ready(t, CUSTOM, *shots, **({"CustomUploadUrl": server.url("/up")} | more))


def link(server, name="/i/1.png"):
    """An answer of a custom server."""
    return 200, json.dumps({"url": server.url(name)})


def take(t):
    count = len(t.files("png")) + 1
    t.app.capture()
    drag(300, 300, 460, 390)
    t.app.no_overlay()
    return t.file("png", count=count)


def newest(t):
    rows = sorted(t.app.history(), key=lambda row: row["captured_at_ticks"])
    return rows[-1] if rows else None


def row_of(t, file):
    return next((row for row in t.app.history() if row["file_path"].lower() == str(file).lower()), None)


def row_soon(t, file):
    """History is written a moment after the file."""
    return wait("the file is in the history", lambda: row_of(t, file), 10)


def error_of(t, file, seconds=12):
    return wait("history knows what went wrong", lambda: (row := row_of(t, file)) and row["upload_error"], seconds)


def link_of(t, file, seconds=12):
    began = time.time()
    link = lambda: (row := row_of(t, file)) and (row["upload_url"] or row["upload_error"])
    try:
        found = wait("history knows the link", link, seconds)
    except Fail as why:
        # Who is slow? The own program of Windows trusts the same certificates.
        server = web() if web_now() is None else web_now()
        asked = [(one.method, one.path) for one in server.asked]
        tried = subprocess.run(["C:/Windows/System32/curl.exe", "-sv", "-m", "20", server.url("/curl")], capture_output=True, text=True, errors="replace")
        late = None
        while not late and time.time() - began < 60:
            time.sleep(0.5)
            late = link()
        raise Fail(f"{why}; asked: {asked}; after {time.time() - began:.0f} seconds: {late}; {t.new_log()[-600:]}; curl: {tried.returncode} {tried.stderr[-700:]}") from None
    true(f"it went well: {found}", str(found).startswith(("https:", "ftp:")))
    return found


def says(t, title, *texts, seconds=12):
    """A message with this title has all these texts."""
    try:
        wait(f"{title}: {texts}", lambda: any(one == title and all(text in body for text in texts) for one, body in t.app.messages()), seconds)
    except Fail:
        raise Fail(f"no message {title!r} with {texts}, but {t.app.messages()}") from None


def copies(link, seconds=6):
    """The link is copied, a moment after history knows it."""
    try:
        wait("the link is copied", lambda: copied_text() == link, seconds)
    except Fail as why:
        raise Fail(f"{why}: {link}, but {copied_text()!r}") from None


class Slow:
    """An answer that waits for `go`."""

    def __init__(self, then):
        self.then, self.going = then, threading.Event()

    def __call__(self, asked):
        self.going.wait(90)
        return self.then(asked) if callable(self.then) else self.then

    def go(self):
        self.going.set()


# Captures that upload by themselves

@check("a capture goes to the own server", "Screenshots upload by themselves once a host is chosen", "The link is copied and the message says \"Uploaded\" with the host", "In history the host name is put before the file name after the first upload",
       "Custom: any address, with your own field name", "Custom: extra headers, one per line", "Custom: the link is found by a path like data.url", "An upload shows its own result instead of the preview", settings=AUTO)
def _(t):
    server = web()
    server.answer = (200, json.dumps({"url": "https://localhost/wrong", "data": {"url": server.url("/i/right.png")}}))
    to_custom(t, server, CustomFileFormName="picture", CustomResponseUrlPath="data.url", CustomHeaders="X-Key: one:two\r\n\r\nX-Second: 2")
    file = take(t)
    says(t, "Uploaded", "Link copied \u00b7 localhost")
    same("previews", t.app.find("Toast preview image"), None)
    wait("the link is copied", lambda: copied_text() == server.url("/i/right.png"))
    same("requests", [(one.method, one.path) for one in server.asked], [("POST", "/up")])
    sent = server.asked[0]
    same("the headers", (sent.headers["X-Key"], sent.headers["X-Second"]), ("one:two", "2"))
    same("the form", sent.form(), {"picture": (file.name, file.read_bytes())})
    same("the link in history", link_of(t, file), server.url("/i/right.png"))
    row = row_of(t, file)
    same("the rest in history", (row["upload_provider"], row["upload_error"], row["file_name"]), ("Custom", None, f"custom_{file.name}"))
    # Without anything filled in but the address.
    server = web((200, json.dumps({"url": server.url("/i/usual.png"), "data": {"url": "https://localhost/wrong"}})))
    to_custom(t, server)
    file = take(t)
    same("the link", link_of(t, file), server.url("/i/usual.png"))
    same("the usual field", list(server.asked[0].form()), ["file"])


@check("answers of other shapes", "Custom: otherwise the answer itself or the first link in it is used", settings=AUTO)
def _(t):
    server = web()
    to_custom(t, server)
    for text, wanted in ((f" {server.url('/plain')}\n", "/plain"), (json.dumps({"name": "a", "files": [{"at": server.url("/first")}]}), "/first"),
                         (f"Your file is at {server.url('/words')} now.", "/words")):
        server.answer = (200, text)
        same(f"the link in {text!r}", link_of(t, take(t)), server.url(wanted))
    server.answer = (200, "Thanks a lot")
    same("no link at all", error_of(t, take(t)), "Upload returned: Thanks a lot")


@check("headers that would break the request", "Custom: headers that would break the request are refused with a message", settings=AUTO)
def _(t):
    server = web()
    server.answer = link(server)
    for line, why in (("Host: other", "Custom upload header 'Host' is managed by OddSnap and cannot be overridden."), ("X-Fine: 1\nno colon here", "Custom upload headers must use Name: Value format.")):
        to_custom(t, server, CustomHeaders=line)
        file = take(t)
        says(t, "Upload failed", why)
        same("history", error_of(t, file), why)
    same("requests", server.asked, [])


@check("addresses without https are refused", "Custom, WebDAV, S3 and Immich only work with https", "Azure Blob: needs a secret (SAS) address that starts with https; 5 GB", settings=AUTO)
def _(t):
    came = []
    plain = socket.create_server(("127.0.0.1", 0))
    port = plain.getsockname()[1]

    def listen():
        while True:
            try:
                came.append(plain.accept())
            except OSError:
                return

    threading.Thread(target=listen, daemon=True).start()
    try:
        address = f"http://127.0.0.1:{port}"
        for to, why, fields in (
            (CUSTOM, "Custom uploads require an HTTPS URL.", {"CustomUploadUrl": address}),
            (WEBDAV, "WebDAV uploads require an HTTPS URL.", {"WebDavUrl": address, "WebDavUsername": "me", "WebDavPassword": "secret"}),
            (S3, "S3 uploads require an HTTPS endpoint.", {"S3Endpoint": address, "S3Bucket": "b", "S3AccessKey": "a", "S3SecretKey": "s"}),
            (IMMICH, "Immich uploads require an HTTPS server URL.", {"ImmichBaseUrl": address, "ImmichApiKey": "k"}),
            (AZURE, "Azure Blob SAS URL must be an HTTPS URL.", {"AzureBlobSasUrl": f"{address}/c?sig=1"}),
        ):
            ready(t, to, **fields)
            same("why", error_of(t, take(t)), why)
        same("connections to the address", came, [])
    finally:
        plain.close()


@check("what a server says is wrong", "Too many uploads gives \"Upload rate-limited\" and advice", "Other failures give \"Upload failed\" and advice", "Long or web-page errors are cut to a short text",
       "The error is kept in history, and the file stays", "Web-page errors become plain sentences like", settings=AUTO)
def _(t):
    server = web()
    to_custom(t, server)
    page = "<!DOCTYPE html><html><head><style>x</style></head><body>" + "<p>A long page</p>" * 40 + "</body></html>"
    for status, text, why in (
        (429, "slow down", "Custom upload rate limit reached"),
        (400, json.dumps({"error": {"message": "This picture is too blue"}}), "This picture is too blue"),
        (422, json.dumps({"message": "No cats"}), "No cats"),
        (401, page, "Custom upload rejected the credentials"),
        (403, page, "Custom upload rejected the upload (forbidden or missing approval)"),
        (404, page, "Custom upload upload endpoint was not found"),
        (502, page, "Custom upload returned an HTML error page (502)"),
        (503, "", "Custom upload error: ServiceUnavailable"),
        (500, "long " * 100, None),
    ):
        server.answer = (status, text)
        copy("before")
        file = take(t)
        kept = error_of(t, file)
        if why:
            same(f"why, after {status}", kept, why)
        else:
            true(f"it is cut: {len(kept)}", kept.startswith("long long") and len(kept) < 200)
        title, advice = ("Upload rate-limited", "wait before retrying") if status == 429 else ("Upload failed", "Check Custom settings")
        says(t, title, f"Saved to {file.name}", kept[:100], advice)
        row = row_of(t, file)
        same("the row", (row["upload_provider"], row["upload_url"], row["file_name"]), ("Custom", None, file.name))
        true("the file stays", file.exists())
        true("no link is copied", "http" not in (copied_text() or ""))


@check("the own words of a server", "Host errors are shown in the host's own words, up to 180 characters", settings=QUIET)
def _(t):
    words = " ".join(f"word{n}" for n in range(100))
    server = web((500, words))
    one = shot("one.png")
    to_custom(t, server, one)
    open_page(t)
    do(t, card(t, "one.png"), "Upload now")
    same("the words on the card", error_of(t, one.path), words[:180])


@check("an answer that is far too long", "Answers larger than 1 MB are not read on", settings=AUTO)
def _(t):
    server = web((200, server_link := b"https://localhost/x " + b"x" * (3 * 1024 * 1024 // 2)))
    to_custom(t, server)
    same("with its length", error_of(t, take(t)), "Response is 1.5 MB, above the 1 MB limit.")
    sent = []

    def endless(asked):
        out = asked.handler
        out.send_response(200)
        out.send_header("Connection", "close")
        out.end_headers()
        out.close_connection = True
        try:
            for _ in range(200):
                out.wfile.write(server_link[:512 * 1024])
                sent.append(1)
        except OSError:
            sent.append("they left")

    server.answer = endless
    same("without its length", error_of(t, take(t)), "Response exceeded the 1 MB limit.")
    wait("the connection is closed", lambda: sent and sent[-1] == "they left")
    true(f"{len(sent) / 2} MB were sent", len(sent) < 60)


@check("a server that is not there", "No connection says the host could not be reached", settings=AUTO)
def _(t):
    with socket.create_server(("127.0.0.1", 0)) as closed:
        port = closed.getsockname()[1]
    ready(t, CUSTOM, CustomUploadUrl=f"https://localhost:{port}/up")
    file = take(t)
    why = "Custom could not be reached. Check your connection and try again."
    same("history", error_of(t, file, 40), why)
    says(t, "Upload failed", why)


@check("a certificate that nobody trusts", settings=AUTO)
def _(t):
    # The name in the certificate is another one than that of the address.
    server = web()
    server.answer = link(server)
    ready(t, CUSTOM, CustomUploadUrl=f"https://127.0.0.1:{server.port}/up")
    error_of(t, take(t), 40)
    same("requests", server.asked, [])


@check("nothing is chosen", "No host is chosen at first, so nothing is uploaded", "Nothing is uploaded by itself while the service is None, also with auto-upload on",
       settings=AUTO | {"AutoUploadGifs": True, "AutoUploadVideos": True})
def _(t):
    # No word about a service in the settings, as after the first start.
    begin(t)
    file = take(t)
    t.app.preview()
    time.sleep(1.5)
    row = row_soon(t, file)
    same("history", (row["upload_url"], row["upload_provider"], row["upload_error"]), (None, None, None))
    same("messages about uploads", [one for one in t.app.messages() if "pload" in one[0]], [])
    open_uploads(t)
    same("the setting", t.app.settings().get("ImageUploadDestination", 0), 0)
    same("the button for a test", [part for part in t.app.parts(SETTINGS) if part.name == "Test upload" and part.kind == "button" and part.is_shown], [])


@check("AI as host leaves usual captures alone", settings=AUTO)
def _(t):
    # Nothing would open or be sent without this rule but a page that does not exist: no site is chosen.
    ready(t, AI, AiChatProvider=-1)
    file = take(t)
    t.app.preview()
    time.sleep(1)
    row = wait("history has it", lambda: row_of(t, file))
    same("history", (row["upload_provider"], row["upload_error"]), (None, None))


def record(t, ending):
    count = len(list(CAPTURES.rglob(f"*.{ending}"))) + 1
    t.app.run("record")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 460, 400)
    t.app.part("Stop", seconds=10)
    time.sleep(1.2)
    t.app.press("Stop")

    def whole():
        # While it is written it has another name, and that can go at any moment.
        try:
            files = [file for file in CAPTURES.rglob(f"*.{ending}") if "_finished" not in file.name]
            files.sort(key=lambda file: file.stat().st_mtime_ns)
            size = files[-1].stat().st_size if len(files) >= count else 0
            time.sleep(0.3)
            return files[-1] if size and files[-1].stat().st_size == size else None
        except FileNotFoundError:
            return None

    return wait(f"the recording *.{ending}", whole, 25)


RECORDS = {"AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "RecordDesktopAudio": False, "OpenEditorAfterRecording": False}


@check("recordings stay here by default", "GIFs do not upload by themselves by default", "Videos do not upload by themselves by default", settings=AUTO | RECORDS)
def _(t):
    server = web()
    server.answer = link(server)
    for number, ending in ((0, "gif"), (1, "mp4")):
        to_custom(t, server, top={"RecordingFormat": number})
        file = record(t, ending)
        wait("it is in history", lambda: row_of(t, file), 12)
        time.sleep(2)
        same(f"requests for a {ending}", server.asked, [])
        same("its link", row_of(t, file)["upload_url"], None)


@check("recordings upload when that is on", "GIFs upload by themselves when that is on", "Videos upload by themselves when that is on", settings=QUIET | RECORDS | {"AutoUploadGifs": True, "AutoUploadVideos": True})
def _(t):
    server = web()
    server.answer = link(server, "/i/moving")
    for number, ending in ((0, "gif"), (1, "mp4")):
        to_custom(t, server, top={"RecordingFormat": number})
        file = record(t, ending)
        same("the link", link_of(t, file, 20), server.url("/i/moving"))
        same("what was sent", server.asked[-1].form()["file"], (file.name, file.read_bytes()))
        copies(server.url("/i/moving"))


@check("a host that is not set up", "A host that is not set up gives \"Upload setup needed\" with a button to the settings", settings=AUTO)
def _(t):
    ready(t, WEBDAV, WebDavUrl="https://localhost/dav")
    file = take(t)
    why = "WebDAV username not configured. Add or update it in Settings -> Uploads."
    says(t, "Upload setup needed", f"Saved to {file.name}", why)
    same("history", error_of(t, file), why)
    t.app.press("Open Upload Settings")
    t.app.window(SETTINGS, 15)
    true("the page about uploads", t.app.part("Upload service", window=SETTINGS, kind="combo box", seconds=12).is_shown)


@check("a link that can't be copied", "If the link can't be copied, it says so and the link stays in history", settings=AUTO, errors=True)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    file = take(t)
    wait("the server has it", lambda: server.asked)
    _open_clipboard()
    try:
        slow.go()
        says(t, "Copy failed", "could not copy the link", seconds=25)
    finally:
        win32clipboard.CloseClipboard()
    same("the link in history", link_of(t, file), server.url("/i/1.png"))


@check("a capture that is deleted while it uploads", "An upload that ends after its capture was deleted does not bring it back", settings=AUTO)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    file = take(t)
    wait("the server has it", lambda: server.asked)
    open_page(t)
    do(t, card(t, file.name), "Delete")
    asks(t, "Delete capture?")
    answer_question(t, "Delete")
    no_card(t, file.name)
    wait("history is empty", lambda: not t.app.history())
    slow.go()
    says(t, "Uploaded")
    time.sleep(1)
    same("history afterwards", t.app.history(), [])
    true("the file stays away", not file.exists())


@check("quitting while an upload waits for its answer", settings=AUTO)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    file = take(t)
    wait("the server has it", lambda: server.asked)
    try:
        began = time.time()
        t.app.quit()
        print(f"      it ended after {time.time() - began:.1f} s")
        same("the capture is in history", [row["file_path"].lower() for row in t.app.history()], [str(file).lower()])
    finally:
        slow.go()


@check("several captures while the first still uploads", settings=AUTO)
def _(t):
    server = web()
    going = threading.Event()

    def reply(asked):
        name = asked.form()["file"][0]
        if len(server.asked) == 1:
            going.wait(60)
        return link(server, f"/i/{name}")

    server.answer = reply
    to_custom(t, server)
    first = take(t)
    wait("the server has the first", lambda: server.asked)
    others = [take(t), take(t)]
    for file in others:
        same("the link of a later one", link_of(t, file), server.url(f"/i/{file.name}"))
    same("the first still waits", row_of(t, first)["upload_url"], None)
    going.set()
    same("the link of the first", link_of(t, first), server.url(f"/i/{first.name}"))


# The kinds of servers

@check("WebDAV", settings=AUTO)
def _(t):
    server = web((201, ""))
    for public, base in (("", server.url("/dav/my%20files")), (server.url("/public/"), server.url("/public"))):
        server.asked.clear()
        ready(t, WEBDAV, WebDavUrl=server.url("/dav/my%20files/"), WebDavUsername="me", WebDavPassword="p\u00e4ss:word", WebDavPublicUrl=public)
        file = take(t)
        same("the link", link_of(t, file), f"{base}/{file.name}")
        same("requests", [(one.method, one.path) for one in server.asked], [("PUT", f"/dav/my%20files/{file.name}")])
        same("the file", server.asked[0].body == file.read_bytes(), True)
        same("who it is", base64.b64decode(server.asked[0].headers["Authorization"].removeprefix("Basic ")).decode("utf-8"), "me:p\u00e4ss:word")
        copies(f"{base}/{file.name}")


@check("a large file asks first", "A server that can't handle that question gets the file the normal way", settings=QUIET)
def _(t):
    server = web((201, ""))
    data = png() + bytes(6 * 1024 * 1024)
    large = [shot(f"large {n}.png", 60 + n, data=data) for n in range(4)]
    ready(t, WEBDAV, *large, shot("small.png", 90), WebDavUrl=server.url("/dav"), WebDavUsername="me", WebDavPassword="secret")
    open_page(t)

    def send(name):
        server.asked.clear(), server.questions.clear()
        do(t, card(t, name), "Upload now")

    send("small.png")
    wait("the small one is there", lambda: server.asked)
    same("questions for a small file", server.questions, [])
    send("large 0.png")
    wait("the large one is there", lambda: server.asked, 20)
    same("questions, and the file", (len(server.questions), server.asked[0].body == data), (1, True))
    # An old password: nothing of the file is sent.
    server.on_question = 401
    send("large 1.png")
    why = error_of(t, large[1].path)
    true(f"it was refused: {why}", "Unauthorized" in why)
    same("what came", [one.body for one in server.asked], [None])
    for n, how in ((2, 417), (3, "hang up")):
        server.on_question = how
        send(f"large {n}.png")
        link_of(t, large[n].path, 25)
        same(f"questions, and the file, when the answer is {how}", (len(server.questions), [one.body == data for one in server.asked]), (1, [True]))


def signature(asked, secret, region="auto"):
    """What the signature of a request to S3 has to be."""
    sent = re.match(r"AWS4-HMAC-SHA256 Credential=([^/]+)/(\d{8})/([^/]+)/s3/aws4_request, SignedHeaders=([^,]+), Signature=(\w+)$", asked.headers["Authorization"])
    true(f"the form of {asked.headers['Authorization']}", sent)
    names = sent[4].split(";")
    lines = "".join(f"{name}:{asked.headers[name]}\n" for name in names)
    request = "\n".join([asked.method, asked.path, "", lines, sent[4], hashlib.sha256(asked.body).hexdigest()])
    scope = f"{sent[2]}/{region}/s3/aws4_request"
    text = "\n".join(["AWS4-HMAC-SHA256", asked.headers["x-amz-date"], scope, hashlib.sha256(request.encode()).hexdigest()])
    key = f"AWS4{secret}".encode()
    for part in (sent[2], region, "s3", "aws4_request"):
        key = hmac.new(key, part.encode(), hashlib.sha256).digest()
    return (sent[1], sent[3], sent[5]), hmac.new(key, text.encode(), hashlib.sha256).hexdigest()


@check("S3 and those like it", "S3, R2, B2, MinIO: needs address, bucket and two keys; 5 GB; region \"auto\" by default", "S3: files are named oddsnap/date_time_random, after an optional prefix", "S3: a public address can be set for the link",
       "S3 / R2 / B2: endpoint, bucket, region (default auto), access key, secret key, optional public address", "Folder inside the S3 bucket, default empty", settings=AUTO)
def _(t):
    server = web()
    name = r"oddsnap/\d{8}_\d{6}_[0-9a-f]{32}\.png"
    for more, folder, region in (({}, "", "auto"), ({"S3PathPrefix": "my shots/", "S3Region": "eu-1", "S3PublicUrl": server.url("/cdn/")}, "my%20shots/", "eu-1")):
        server.asked.clear()
        ready(t, S3, S3Endpoint=server.url("/"), S3Bucket="bucket", S3AccessKey="AKEY", S3SecretKey="se/cret", **more)
        file = take(t)
        address = link_of(t, file)
        sent = server.asked[0]
        true(f"where it goes: {sent.path}", sent.method == "PUT" and re.fullmatch(f"/bucket/{folder}{name}", sent.path))
        same("the file", sent.body == file.read_bytes(), True)
        (key, at, is_so), wanted = signature(sent, "se/cret", region)
        same("key, region and signature", (key, at, is_so), ("AKEY", region, wanted))
        same("the link", address, server.url(sent.path) if not more else server.url("/cdn") + sent.path.removeprefix("/bucket"))
    server.answer = (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>")
    true("its error", "S3 error (Forbidden)" in error_of(t, take(t)))


@check("Immich", "Immich: needs address and API key; 5 GB; sends the dates of the file", "Immich: the link opens the photo in Immich", settings=QUIET)
def _(t):
    server = web((201, json.dumps({"id": "abc-123", "status": "created"})))
    one = shot("old picture.png")
    # It was changed long ago.
    changed = 1_600_000_000

    ready(t, IMMICH, one, before=lambda: os.utime(one.path, (changed, changed)), ImmichBaseUrl=server.url("/"), ImmichApiKey="the key")
    open_page(t)
    do(t, card(t, "old picture.png"), "Upload now")
    same("the link", link_of(t, one.path), server.url("/photos/abc-123"))
    sent = server.asked[0]
    same("the request", (sent.method, sent.path, sent.headers["x-api-key"]), ("POST", "/api/assets", "the key"))
    form = sent.form()
    same("the file", form["assetData"], ("old picture.png", one.data))
    true(f"when it was changed: {form['fileModifiedAt']}", form["fileModifiedAt"][1].decode().startswith(time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(changed))))
    true(f"when it was made: {form['fileCreatedAt']}", form["fileCreatedAt"][1].decode().startswith(time.strftime("%Y-%m-%dT%H:", time.gmtime(os.path.getctime(one.path)))))


@check("Azure Blob", "Azure Blob: the copied link leaves the secret part out", settings=AUTO)
def _(t):
    server = web((201, ""))
    ready(t, AZURE, AzureBlobSasUrl=server.url("/container?sv=2024&sig=very%2Bsecret"))
    file = take(t)
    same("the link", link_of(t, file), server.url(f"/container/{file.name}"))
    wait("the clipboard", lambda: copied_text() == server.url(f"/container/{file.name}"))
    sent = server.asked[0]
    same("the request", (sent.method, sent.path, sent.headers["x-ms-blob-type"]), ("PUT", f"/container/{file.name}?sv=2024&sig=very%2Bsecret", "BlockBlob"))
    same("the file", sent.body == file.read_bytes(), True)
    true("the secret is not in the log", "very%2Bsecret" not in t.app.log())


class Ftp:
    """A server for FTP with TLS, on the usual port. What it stores is in `files`."""

    def __init__(self, tls=True):
        self.tls, self.files, self.folders, self.said, self.open = tls, {}, {"/"}, [], []
        self.context = certificate()
        for family, address in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
            listening = socket.socket(family)
            listening.bind((address, 21))
            listening.listen()
            self.open.append(listening)
            threading.Thread(target=self.wait_for, args=(listening,), daemon=True).start()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        for one in self.open:
            one.close()

    def wait_for(self, listening):
        while True:
            try:
                visitor, _ = listening.accept()
            except OSError:
                return
            threading.Thread(target=self.serve, args=(visitor,), daemon=True).start()

    def serve(self, link):
        try:
            self.talk(link)
        except OSError:
            pass
        finally:
            link.close()

    def talk(self, link):
        is_safe, folder, passive, kind = False, "/", None, None
        reply = lambda text: link.sendall(f"{text}\r\n".encode("utf-8"))
        absolute = lambda path: ("/" + (path if path.startswith("/") else f"{folder}/{path}").strip("/")).replace("//", "/")
        reply("220 ready")
        rest = b""
        while True:
            while b"\r\n" not in rest:
                piece = link.recv(4096)
                if not piece:
                    return
                rest += piece
            line, rest = rest.split(b"\r\n", 1)
            word, _, about = line.decode("utf-8").partition(" ")
            word = word.upper()
            self.said.append((word, about, is_safe))
            if word == "AUTH":
                if not self.tls:
                    reply("502 no")
                    continue
                reply("234 go on")
                link = self.context.wrap_socket(link, server_side=True)
                is_safe = True
            elif word == "USER":
                reply("331 and the password")
            elif word == "PASS":
                reply("230 hello" if about == "p\u00e4ss" else "530 Login incorrect.")
            elif word == "TYPE":
                kind = about
                reply("200 fine")
            elif word in ("PBSZ", "PROT", "OPTS", "NOOP"):
                reply("200 fine")
            elif word == "PWD":
                reply(f'257 "{folder}"')
            elif word == "CWD":
                is_there = absolute(about) in self.folders
                folder = absolute(about) if is_there else folder
                reply("250 there" if is_there else "550 no such folder")
            elif word == "MKD":
                path = absolute(about)
                is_fine = path not in self.folders and (path.rsplit("/", 1)[0] or "/") in self.folders
                if is_fine:
                    self.folders.add(path)
                reply(f'257 "{path}" made' if is_fine else "550 can't make it")
            elif word == "EPSV":
                passive = socket.create_server((link.getsockname()[0], 0), family=link.family)
                reply(f"229 Entering Extended Passive Mode (|||{passive.getsockname()[1]}|)")
            elif word == "STOR":
                path = absolute(about)
                if (path.rsplit("/", 1)[0] or "/") not in self.folders:
                    reply("553 no such folder")
                    continue
                reply("150 send it")
                data, _ = passive.accept()
                data = self.context.wrap_socket(data, server_side=True)
                parts = []
                while piece := data.recv(65536):
                    parts.append(piece)
                data.close(), passive.close()
                self.files[path] = (kind, b"".join(parts))
                reply("226 stored")
            elif word == "QUIT":
                reply("221 bye")
                return
            else:
                reply("502 unknown")


@check("FTP", "FTP: needs address and user; 5 GB; port 21 by default", "FTP: uses an encrypted connection", "FTP: makes missing folders and replaces a file with the same name", settings=QUIET)
def _(t):
    one = shot("my picture.png")
    fields = {"FtpUsername": "me", "FtpPassword": "p\u00e4ss"}
    with Ftp() as server:
        ready(t, FTP, one, FtpUrl="ftp://localhost/a/b%20c", **fields)
        server.files["/a/b c/my picture.png"] = ("I", b"an older one")
        open_page(t)
        do(t, card(t, "my picture.png"), "Upload now")
        same("the link", link_of(t, one.path, 25), "ftp://localhost/a/b%20c/my%20picture.png")
        same("the file", {path: (kind, data == one.data) for path, (kind, data) in server.files.items()}, {"/a/b c/my picture.png": ("I", True)})
        true("the folders", {"/a", "/a/b c"} <= server.folders)
        said = {word: is_safe for word, _, is_safe in server.said}
        same("name and password were sent encrypted", (said["USER"], said["PASS"]), (True, True))
        true("the file too", ("PROT", "P", True) in server.said)
        ready(t, FTP, one, FtpUrl="localhost/a", FtpPublicUrl=web().url("/seen/"), **fields)
        open_page(t)
        do(t, card(t, "my picture.png"), "Upload now")
        same("the link with a public address", link_of(t, one.path, 25), web().url("/seen/my%20picture.png"))
        ready(t, FTP, one, FtpUrl="localhost", FtpUsername="me", FtpPassword="wrong")
        open_page(t)
        do(t, card(t, "my picture.png"), "Upload now")
        true("a wrong password", "Login incorrect" in error_of(t, one.path, 25))
    with Ftp(tls=False) as server:
        ready(t, FTP, one, FtpUrl="localhost", **fields)
        open_page(t)
        do(t, card(t, "my picture.png"), "Upload now")
        error_of(t, one.path, 25)
        same("what is said without encryption", [word for word, *_ in server.said if word in ("USER", "PASS", "STOR")], [])


@check("files over the limit", "A file over the limit is refused before sending, with both sizes", "WebDAV: needs address and user; 5 GB", "FTP: needs address and user; 5 GB; port 21 by default", "Immich: needs address and API key; 5 GB; sends the dates of the file",
       "S3, R2, B2, MinIO: needs address, bucket and two keys; 5 GB; region \"auto\" by default", "Azure Blob: needs a secret (SAS) address that starts with https; 5 GB", settings=QUIET)
def _(t):
    server = web((201, ""))
    at = HISTORY / time.strftime("%Y-%m") / "huge.mp4"

    def grow():
        # It takes no room on the disk, so Windows is not busy with it.
        file = win32file.CreateFile(str(at), win32file.GENERIC_WRITE, 0, None, win32file.CREATE_ALWAYS, 0, None)
        try:
            win32file.DeviceIoControl(file, 0x900C4, None, 0)
            win32file.SetFilePointer(file, 5 * GB + 1, win32file.FILE_BEGIN)
            win32file.SetEndOfFile(file)
        finally:
            file.Close()

    # One start with a new history. After that only the service is another one.
    begin(t, shot("huge.mp4", 60, 3, b"-"), before=grow)
    for to, name, fields in (
        (WEBDAV, "WebDAV", {"WebDavUrl": server.url("/dav"), "WebDavUsername": "me"}),
        (S3, "S3", {"S3Endpoint": server.url(), "S3Bucket": "b", "S3AccessKey": "a", "S3SecretKey": "s"}),
        (IMMICH, "Immich", {"ImmichBaseUrl": server.url(), "ImmichApiKey": "k"}),
        (AZURE, "Azure Blob", {"AzureBlobSasUrl": server.url("/c?sig=1")}),
        (FTP, "FTP", {"FtpUrl": "ftp://localhost:1", "FtpUsername": "me"}),
    ):
        t.app.stop()
        with sqlite3.connect(HISTORY / "history.db") as base:
            base.execute("update history_entries set upload_error = null")
        base.close()
        t.app.start(t.own | {"ImageUploadDestination": to, "ImageUploadSettings": fields})
        began = time.time()
        try:
            open_page(t, VIDEOS)
        except Fail as why:
            busy = subprocess.run(["powershell.exe", "-NoProfile", "-Command", "Get-Process | Sort-Object CPU -Descending | Select-Object -First 6 Name, CPU | Out-String"],
                                  capture_output=True, text=True, errors="replace").stdout
            raise Fail(f"{name}: {why}; after {time.time() - began:.0f} seconds OddSnap answers: {t.app.answers()}; busiest: {' '.join(busy.split())}") from None
        do(t, card(t, "huge.mp4", "video"), "Upload now")
        same("why", error_of(t, at), f"File too large (5120MB). {name} limit is 5120MB.")
    t.app.stop()

    def is_gone():
        try:
            at.unlink(missing_ok=True)
            return True
        except PermissionError:
            return False

    # Someone can still be looking at it for its small picture.
    wait("the large file is deleted", is_gone, 15)
    same("requests", (server.asked, server.questions), ([], []))


# From the History page

@check("uploading from history", "A second upload of the same file says it is already running", "Uploading from history uses the host chosen now", "It copies the link and says \"Uploaded, Link copied\"", "It replaces the old link and removes the old error", "While uploading it says \"Uploading...\" and can't be pressed",
       "Menu: Upload now, Re-upload or Retry upload", "Menu: with an upload it is \"Copy link\", and it copies the link", settings=QUIET)
def _(t):
    server = web()
    new, old, bad = shot("new.png", 60), shot("old.png", 70, url="https://localhost/old", provider="Imgur", error="It failed before"), shot("bad.png", 80, provider="Imgur", error="No")
    sent = shot("sent.png", 90, url="https://localhost/sent", provider="Imgur")
    to_custom(t, server, new, old, bad, sent)
    open_page(t)
    word = lambda name: [part for part in rows_of_menu(t, card(t, name)) if "pload" in part]
    same("a new one", word("new.png"), ["Upload now"])
    keys("esc")
    same("one that is there", word("sent.png"), ["Re-upload"])
    keys("esc")
    same("one that failed", word("bad.png"), ["Retry upload"])
    keys("esc")
    server.answer = slow = Slow(link(server, "/i/again.png"))
    do(t, card(t, "old.png"), "Retry upload")
    says(t, "Uploading", "old.png")
    wait("the server has it", lambda: server.asked)
    names = rows_of_menu(t, card(t, "old.png"))
    true(f"it says so: {names}", "Uploading..." in names)
    row = t.app.part("Uploading...", kind="menu item")
    true("it can't be pressed", row.has("disabled"))
    row.click()
    time.sleep(0.5)
    keys("esc")
    same("requests", len(server.asked), 1)
    slow.go()
    says(t, "Uploaded", "Link copied")
    copies(server.url("/i/again.png"))
    wait("the new link", lambda: row_of(t, old.path)["upload_url"] == server.url("/i/again.png"))
    row = row_of(t, old.path)
    same("host, error and name", (row["upload_provider"], row["upload_error"], row["file_name"]), ("Custom", None, "old.png"))
    copy()
    do(t, card(t, "old.png"), "Copy link")
    wait("the link of the menu", lambda: copied_text() == server.url("/i/again.png"))
    # Another place, chosen while the page was open before.
    open_uploads(t)
    service(t, WEBDAV)
    page_tab(t, "History")
    do(t, card(t, "new.png"), "Upload now")
    true("the one chosen now is asked for", "WebDAV URL not configured" in error_of(t, new.path))


@check("an upload from history that fails", "A failure is kept on the card and in the Failed filter", settings=QUIET)
def _(t):
    server = web((500, json.dumps({"error": "The disk is full"})))
    one = shot("one.png", 60, url="https://localhost/old", provider="Imgur")
    to_custom(t, server, one, shot("other.png", 70))
    open_page(t)
    do(t, card(t, "one.png"), "Re-upload")
    says(t, "Upload failed", "The disk is full")
    wait("history knows it", lambda: row_of(t, one.path)["upload_error"])
    row = row_of(t, one.path)
    same("history", (row["upload_error"], row["upload_url"], row["upload_provider"]), ("The disk is full", "https://localhost/old", "Custom"))
    wait("the card says it", lambda: "Upload error: The disk is full" in t.app.text(SETTINGS))
    choose(t, "Screenshot upload state filter", "Failed upload history items")
    card(t, "one.png")
    no_card(t, "other.png")
    server.answer = (429, "")
    do(t, card(t, "one.png"), "Retry upload")
    says(t, "Upload rate-limited", "rate limit reached")


@check("no host for an upload from history", "With no host set up it says \"Upload not configured\"", "AI as destination is not allowed here", settings=QUIET)
def _(t):
    for to, provider, why in ((0, "Upload", "Choose an upload destination in Settings -> Uploads."), (AI, "AI redirects", "Choose an upload destination in Settings -> Uploads."),
                              (CUSTOM, "Custom", "Custom upload URL not configured. Add or update it in Settings -> Uploads.")):
        one = shot("one.png")
        ready(t, to, one, AiChatProvider=-1)
        open_page(t)
        do(t, card(t, "one.png"), "Upload now")
        says(t, "Upload not configured", "Check Settings -> Uploads, then retry from History.", why)
        same("the reason", error_of(t, one.path), why)
        same("the host", row_of(t, one.path)["upload_provider"], provider)


@check("files that can't be sent", "A missing file is refused with advice", "A missing file is marked as a failed upload", "An empty file is refused with advice", "A locked file or missing permission says so", settings=QUIET)
def _(t):
    server = web()
    server.answer = link(server)
    letter = next(one for one in "QRSTUVW" if not os.path.exists(f"{one}:/"))
    OUTSIDE.mkdir(parents=True, exist_ok=True)
    empty, locked, secret = shot("empty.png", 60, data=b""), shot("locked.png", 70), shot("secret.png", 80)
    # On a drive of its own, so that it stays listed when it is gone.
    away = shot("away.png", 90, path=f"{letter}:\\away.png")

    def connect():
        OUTSIDE.mkdir(parents=True, exist_ok=True)
        (OUTSIDE / "away.png").write_bytes(png())
        subprocess.run(["subst", f"{letter}:", str(OUTSIDE)], check=True)

    held = None
    to_custom(t, server, empty, locked, secret, away, before=connect)
    try:
        open_page(t)
        do(t, card(t, "empty.png"), "Upload now")
        same("an empty file", error_of(t, empty.path), "The file to upload is empty. Save the capture again and retry.")
        rows_of_menu(t, card(t, "away.png"))
        subprocess.run(["subst", f"{letter}:", "/D"], check=True)
        t.app.press("Upload now", kind="menu item")
        says(t, "Upload failed", "The saved file is no longer on disk: away.png")
        same("a missing file", error_of(t, away.path), "File no longer exists.")
        held = win32file.CreateFile(locked.path, win32con.GENERIC_READ, 0, None, win32con.OPEN_EXISTING, 0, None)
        do(t, card(t, "locked.png"), "Upload now")
        same("a locked file", error_of(t, locked.path), "OddSnap could not read the file for upload. Make sure it is not locked by another app and retry.")
        subprocess.run(["icacls", secret.path, "/deny", "*S-1-1-0:(RD)"], check=True, capture_output=True)
        do(t, card(t, "secret.png"), "Upload now")
        same("a file that may not be read", error_of(t, secret.path), "OddSnap does not have permission to read the file for upload.")
        same("requests", server.asked, [])
    finally:
        if held:
            held.Close()
        subprocess.run(["subst", f"{letter}:", "/D"], capture_output=True)
        subprocess.run(["icacls", secret.path, "/remove:d", "*S-1-1-0"], capture_output=True)


@check("the page of an upload is opened", "Menu: Open URL", settings=QUIET)
def _(t):
    title = "OddSnap opened this"
    server = web((200, f"<title>{title}</title><h1>{title}</h1>", {"Content-Type": "text/html"}))
    begin(t, shot("sent.png", url=server.url("/page?a=1&b=2"), provider="Custom"))
    open_page(t)
    do(t, card(t, "sent.png"), "Open URL")
    try:
        wait("the browser asks for the page", lambda: any(one.path == "/page?a=1&b=2" for one in server.asked), 40)
        same("messages", [one for one in t.app.messages() if one[0] == "Open failed"], [])
    finally:
        time.sleep(2)
        for window in windows_of():
            if title in window.title:
                win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)


# The Uploads page

def page_tab(t, name):
    t.app.part(name, window=SETTINGS, kind="list item").click()
    time.sleep(0.5)


def open_uploads(t):
    t.app.run("settings")
    window = t.app.window(SETTINGS, 15)
    w, h = monitor()
    win32gui.MoveWindow(window.handle, 60, 30, min(1200, w - 80), h - 90, True)
    time.sleep(0.5)
    page_tab(t, "Uploads")
    t.app.part("Upload service", window=SETTINGS, kind="combo box", seconds=12)
    return window


def service(t, number):
    """Chooses a service with the keys."""
    now = lambda: t.app.settings().get("ImageUploadDestination", 0)
    if now() == number:
        return
    t.app.part("Upload service", window=SETTINGS, kind="combo box").click()
    time.sleep(0.3)
    keys("esc")
    keys("home")
    for _ in range(25):
        time.sleep(0.12)
        if now() == number:
            time.sleep(0.4)
            return
        before = now()
        keys("down")
        # A slow computer writes it down later, and the next key would go past it.
        wait_or_not(lambda: now() != before, 1)
    raise Fail(f"service {number} is not in the list")


def into_view(t, name, kind=None):
    """Turns the wheel until this part can be clicked."""
    window = t.app.window(SETTINGS)
    move(window.area[2] - 60, window.middle[1])
    for clicks in (0, *[-3] * 10, *[3] * 12):
        if clicks:
            wheel(clicks)
            time.sleep(0.25)
        # The title of a row can have the same name as what can be used in it, and comes first.
        found = [part for part in t.app.parts(SETTINGS) if part.is_shown and part.name == name and kind in (None, part.kind)]
        part = next((part for part in found if part.kind != "text"), None)
        if part and part.top > window.area[1] + 60 and part.bottom < window.area[3] - 12:
            return part
    raise Fail(f"{name} does not come into view")


def test_upload(t):
    into_view(t, "Test upload", "button").click()


def fill_in(t, name, text):
    part = into_view(t, name)
    part.click()
    keys("ctrl+a", "delete")
    write(text)
    keys("tab")
    time.sleep(0.7)


# Number, name, what the page says, and the fields with what is in them at first. None: a secret.
SERVICES = [
    (0, "None", [], {}),
    (21, "Recommended: free, no setup", [], {}),
    (4, "Litterbox (temp)", ["No setup required.", "72h"], {}),
    (22, "tmpfiles.org (temp)", ["No setup required."], {}),
    (7, "Uguu (temp)", ["No setup required.", "48h"], {}),
    (23, "Gofile (free)", ["No setup required."], {}),
    (3, "Catbox (free)", ["No setup required."], {}),
    (6, "file.io (temp)", ["No setup required.", "1 download"], {}),
    (1, "Imgur", [], {"Imgur client ID": "", "Imgur access token": None}),
    (2, "ImgBB (API key)", [], {"ImgBB API key": None}),
    (24, "imgpile (API token)", [], {"imgpile API token": None}),
    (5, "Gyazo (API token)", [], {"Gyazo access token": None}),
    (9, "Dropbox", [], {"Dropbox access token": None, "Dropbox path prefix": "OddSnap"}),
    (10, "Google Drive", [], {"Google Drive access token": None, "Google Drive folder ID": ""}),
    (11, "OneDrive", [], {"OneDrive access token": None, "OneDrive folder": "OddSnap"}),
    (12, "Azure Blob", [], {"Azure Blob SAS URL": None}),
    (13, "GitHub", [], {"GitHub token": None, "GitHub repository": "", "GitHub branch": "main"}),
    (14, "Immich", [], {"Immich base URL": "", "Immich API key": None}),
    (15, "FTP", [], {"FTP URL": "", "FTP username": "", "FTP password": None, "FTP public URL base": ""}),
    (16, "SFTP", [], {"SFTP host": "", "SFTP port": "22", "SFTP username": "", "SFTP password": None, "SFTP remote path": "/", "SFTP public URL base": "", "SFTP host key fingerprint": ""}),
    (17, "WebDAV", [], {"WebDAV URL": "", "WebDAV username": "", "WebDAV password": None, "WebDAV public URL base": ""}),
    (18, "S3 / R2 / B2", [], {"S3 endpoint URL": "", "S3 bucket": "", "S3 region": "auto", "S3 access key": "", "S3 secret key": None, "S3 public URL": ""}),
    (19, "Custom HTTP", [], {"Custom upload URL": "", "Custom file form field": "file", "Custom response URL JSON path": "url", "Custom upload headers": ""}),
]
FIELDS = {name for *_, fields in SERVICES for name in fields}


@check("every service with its fields", "Services in order: None, Recommended", "Then: Dropbox, Google Drive, OneDrive", "Only the chosen service's fields are shown", "Only the fields of the chosen host show",
       "Imgur: Client ID and access token", "ImgBB: API key", "imgpile: API token", "Catbox: no setup (UI", "Litterbox: no setup, says files expire after 72 hours", "Gyazo: access token", "file.io: no setup, says files go after 1 download",
       "Uguu: no setup, says files expire after 48 hours", "tmpfiles.org: no setup (UI", "Gofile: no setup (UI", "S3 / R2 / B2: endpoint, bucket, region (default auto), access key, secret key, optional public address",
       "Dropbox: access token and folder, default folder OddSnap", "Google Drive: access token and optional folder ID", "OneDrive: access token and folder, default folder OddSnap", "Azure Blob: container SAS address",
       "GitHub: token, repo, branch (default main)", "Immich: server address and API key", "FTP: address, user name, password, optional public address", "SFTP: host, port (default 22), user name, password, folder (default /)",
       "WebDAV: address, user name, password, optional public address", "Custom HTTP: upload address", "Custom HTTP: name of the file field, default file", "Custom HTTP: where the link is in the answer, default url",
       "The test is hidden when no host is chosen", settings=QUIET)
def _(t):
    begin(t)
    open_uploads(t)
    t.app.part("Upload service", window=SETTINGS, kind="combo box").click()
    time.sleep(0.3)
    keys("esc")
    keys("home")
    wrong = []
    for n, (number, name, words, fields) in enumerate(SERVICES):
        if n:
            keys("down")
        try:
            wait(name, lambda: t.app.settings().get("ImageUploadDestination", 0) == number, 3)
        except Fail:
            raise Fail(f"after {SERVICES[n - 1][1]} comes number {t.app.settings().get('ImageUploadDestination')}, not {name}") from None
        time.sleep(0.5)
        parts = [part for part in t.app.parts(SETTINGS) if part.is_shown]
        box = next(part for part in parts if part.name == "Upload service" and part.kind == "combo box")
        inside = [part.name for part in parts if box.left <= part.left and part.right <= box.right and box.top <= part.top and part.bottom <= box.bottom]
        if name not in inside and box.value != name:
            wrong.append(f"the box says {inside}, not {name}")
        shown = {part.name: part for part in parts if part.name in FIELDS and part.kind != "text"}
        if set(shown) != set(fields):
            wrong.append(f"{name} has the fields {sorted(shown)}")
        for field, usual in fields.items():
            if usual is not None and field in shown and (shown[field].value or "") != usual:
                wrong.append(f"{field} is {shown[field].value!r}, not {usual!r}")
        text = "\n".join(part.name for part in parts)
        wrong += [f"{name} does not say {word}" for word in words if word not in text]
        # With many fields it is below what can be seen, and has no place then.
        if any(part.name == "Test upload" and part.kind == "button" and (number or part.is_shown) for part in t.app.parts(SETTINGS)) != bool(number):
            wrong.append(f"the test for {name}")
    same("what is wrong", wrong, [])
    keys("down")
    time.sleep(0.4)
    same("nothing comes after the last", t.app.settings()["ImageUploadDestination"], CUSTOM)


@check("what is missing", "A host with a missing setting names what is missing", settings=QUIET)
def _(t):
    # Nothing can be sent anywhere without these.
    begin(t)
    open_uploads(t)
    for number, name, what in ((1, "Imgur", "Imgur client ID"), (2, "ImgBB", "ImgBB API key"), (24, "imgpile", "imgpile API token"), (5, "Gyazo", "Gyazo access token"), (9, "Dropbox", "Dropbox access token"),
                               (10, "Google Drive", "Google Drive access token"), (11, "OneDrive", "OneDrive access token"), (12, "Azure Blob", "Azure Blob SAS URL"), (13, "GitHub", "GitHub token"),
                               (14, "Immich", "Immich base URL"), (15, "FTP", "FTP URL"), (16, "SFTP", "SFTP host"), (17, "WebDAV", "WebDAV URL"), (18, "S3", "S3 endpoint"), (19, "Custom", "Custom upload URL")):
        into_view(t, "Upload service", "combo box")
        service(t, number)
        test_upload(t)
        says(t, "Upload failed", f"{name}: {what} not configured. Add or update it in Settings -> Uploads.")


@check("the second thing that is missing", "WebDAV: needs address and user; 5 GB", "FTP: needs address and user; 5 GB; port 21 by default", "Immich: needs address and API key; 5 GB; sends the dates of the file",
       "S3, R2, B2, MinIO: needs address, bucket and two keys; 5 GB; region \"auto\" by default", settings=AUTO)
def _(t):
    here = "https://localhost:1"
    for to, what, fields in (
        (WEBDAV, "WebDAV username", {"WebDavUrl": here}),
        (FTP, "FTP username", {"FtpUrl": "localhost:1"}),
        (IMMICH, "Immich API key", {"ImmichBaseUrl": here}),
        (S3, "S3 bucket", {"S3Endpoint": here}),
        (S3, "S3 access key", {"S3Endpoint": here, "S3Bucket": "b"}),
        (S3, "S3 secret key", {"S3Endpoint": here, "S3Bucket": "b", "S3AccessKey": "a"}),
    ):
        ready(t, to, **fields)
        same("why", error_of(t, take(t)), f"{what} not configured. Add or update it in Settings -> Uploads.")


@check("the test", "\"Test upload\" sends a tiny picture and shows the result", "Test upload sends a tiny picture to the chosen service", "A good test shows \"Upload works\" with the link", "A bad test shows the service name and the reason",
       "When a service limits requests, the message says to wait or try another", "Custom HTTP: extra headers, one per line", settings=QUIET)
def _(t):
    server = web()
    server.answer = link(server, "/i/tiny.png")
    ready(t, CUSTOM)
    open_uploads(t)
    fill_in(t, "Custom upload URL", server.url("/typed"))
    into_view(t, "Custom upload headers").click()
    write("X-One: 1")
    keys("enter")
    write("X-Two: 2")
    keys("tab")
    time.sleep(0.7)
    test_upload(t)
    says(t, "Upload works", server.url("/i/tiny.png"))
    sent = server.asked[0]
    same("the request", (sent.path, sent.headers["X-One"], sent.headers["X-Two"]), ("/typed", "1", "2"))
    with Image.open(io.BytesIO(sent.form()["file"][1])) as picture:
        same("the picture", (picture.format, picture.size), ("PNG", (1, 1)))
    server.answer = (500, json.dumps({"message": "No room left"}))
    test_upload(t)
    says(t, "Upload failed", "Custom: No room left", "Check Settings -> Uploads for Custom")
    server.answer = (429, "")
    test_upload(t)
    says(t, "Upload failed", "Try another upload destination or wait before retrying.")
    same("history", t.app.history(), [])
    same("pictures of the test that are left", list(Path(os.environ["TEMP"]).glob("oddsnap_test_*.png")), [])


@check("a test without an answer", "A test stops after 20 seconds", "Test upload gives up after 20 seconds", settings=QUIET)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    open_uploads(t)
    test_upload(t)
    began = time.time()
    try:
        wait("the server has it", lambda: server.asked)
        time.sleep(0.5)
        button = t.app.part("Test upload", window=SETTINGS, kind="button")
        true("it can't be pressed again", button.has("disabled") or any(part.name == "Uploading..." for part in t.app.parts(SETTINGS)))
        says(t, "Test upload timed out", "Custom: Timed out after 20 seconds.", seconds=30)
        true(f"it took {time.time() - began:.1f} s", 18 < time.time() - began < 27)
        same("requests", len(server.asked), 1)
    finally:
        slow.go()


@check("the window is closed during a test", "Closing the window stops a running test", settings=QUIET)
def _(t):
    server = web()
    server.answer = slow = Slow(link(server))
    to_custom(t, server)
    window = open_uploads(t)
    test_upload(t)
    wait("the server has it", lambda: server.asked)
    win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(SETTINGS)
    slow.go()
    time.sleep(3)
    same("messages", t.app.messages(), [])
    server.answer = link(server, "/i/later.png")
    open_uploads(t)
    test_upload(t)
    says(t, "Upload works", server.url("/i/later.png"))


@check("secrets are not shown", "Passwords and keys are hidden and only replaced, not shown", "Secret boxes show dots with \"Hidden for safety. Paste a new value to replace it.\"", settings=QUIET)
def _(t):
    server = web((201, ""))
    ready(t, WEBDAV, WebDavUrl=server.url("/dav"), WebDavUsername="me")
    open_uploads(t)

    def looks(text):
        fill_in(t, "WebDAV password", text)
        move(20, 20)
        time.sleep(0.4)
        part = into_view(t, "WebDAV password")
        move(20, 20)
        time.sleep(0.4)
        picture = screen(part.area)
        true("a screen reader does not get it", not text or text not in "\n".join(f"{one.name} {one.state}" for one in t.app.parts(SETTINGS)))
        return picture

    empty, narrow, wide = looks(""), looks("iiiiii"), looks("WWWWWW")
    true("something is shown for it", differs(empty, narrow) > 0.002)
    true("thin and wide letters look the same", differs(narrow, wide) < 0.001)
    part = into_view(t, "WebDAV password")
    move(part.left + 30, part.middle[1] - 2)
    time.sleep(0.2)
    move(part.left + 34, part.middle[1])
    wait("the tip", lambda: any("Hidden for safety. Paste a new value to replace it." == one.name for one in t.app.parts()), 5)
    saved = (DATA / "settings.json").read_text(encoding="utf-8")
    true("it is not readable in the settings", "WWWWWW" not in saved)
    t.app.calm()
    open_uploads(t)
    true("nor after opening them again", "WWWWWW" not in "\n".join(f"{one.name} {one.state}" for one in t.app.parts(SETTINGS)))
    into_view(t, "WebDAV password").click()
    keys("ctrl+a", "ctrl+c")
    true("it can't be copied out", copied_text() != "WWWWWW")
    keys("tab")
    test_upload(t)
    says(t, "Upload works")
    same("it still works", base64.b64decode(server.asked[0].headers["Authorization"].removeprefix("Basic ")), b"me:WWWWWW")


@check("a port that is no number", "A port that is not a number is ignored", settings=QUIET)
def _(t):
    ready(t, 16, SftpHost="localhost", SftpPort=2022)
    open_uploads(t)
    port = lambda: t.app.settings()["ImageUploadSettings"].get("SftpPort")
    fill_in(t, "SFTP port", "abc")
    same("after letters", port(), 2022)
    fill_in(t, "SFTP port", "2200")
    wait("a number is kept", lambda: port() == 2200)


@check("a change that can't be saved", "A change that can't be saved goes back to the old value, with a message", settings=QUIET, errors=True)
def _(t):
    ready(t, CUSTOM, CustomUploadUrl="https://localhost/before")
    open_uploads(t)
    file = DATA / "settings.json"
    os.chmod(file, 0o444)
    held = open(file, "rb")
    try:
        fill_in(t, "Custom upload URL", "https://localhost/after")
        wait("the old address is back", lambda: t.app.part("Custom upload URL", window=SETTINGS).value == "https://localhost/before", 8)
        wait("it says so", lambda: "change was not saved. Previous setting restored." in t.app.text(), 8)
    finally:
        held.close()
        os.chmod(file, 0o666)
    same("the setting", t.app.settings()["ImageUploadSettings"]["CustomUploadUrl"], "https://localhost/before")


@check("the tools for AI", "AI tool: None, ChatGPT, Claude, Gemini, Google Lens; default Google Lens", "Google Lens is the default", "Test AI redirect is hidden while the tool is None", "Synced with Images uploads: on or off, default off, only for Google Lens",
       "Lens upload service can't be changed while synced", settings=QUIET)
def _(t):
    begin(t)
    open_uploads(t)
    into_view(t, "Capture straight into an AI tool with a shortcut").click()
    time.sleep(0.6)
    nested = lambda name: t.app.settings().get("ImageUploadSettings", {}).get(name)
    there = lambda name: any(part.name == name and part.is_shown and part.kind != "text" for part in t.app.parts(SETTINGS))
    box = into_view(t, "AI tool", "combo box")
    inside = lambda: [part.name for part in t.app.parts(SETTINGS) if box.left <= part.left and part.right <= box.right and box.top <= part.top and part.bottom <= box.bottom]
    true(f"the tool at first: {inside()}", "Google Lens" in inside() or box.value == "Google Lens")
    synced = into_view(t, "Synced with Images uploads")
    true("synced is off", synced.has("off"))
    true("the service can be chosen", not into_view(t, "Lens upload service").has("disabled"))
    into_view(t, "Synced with Images uploads").click()
    wait("it is saved", lambda: nested("AiChatUploadDestinationSynced") is True)
    true("the service can't be chosen", into_view(t, "Lens upload service").has("disabled"))
    box = into_view(t, "AI tool", "combo box")
    # Lists that are closed tell their own choice as an item too.
    before = {(part.name, part.area) for part in t.app.parts() if part.kind == "list item"}
    box.click()
    wait("the list", lambda: t.app.find("ChatGPT", kind="list item"))
    time.sleep(0.4)
    names = [part.name for part in t.app.parts() if part.kind == "list item" and (part.name, part.area) not in before]
    same("the tools", names, ["None", "ChatGPT", "Claude", "Gemini", "Google Lens"])
    t.app.press("Claude", kind="list item")
    wait("it is saved", lambda: nested("AiChatProvider") == 1)
    wait("only Google Lens needs a service", lambda: not there("Synced with Images uploads") and not there("Lens upload service"))
    true("there is a test", there("Test AI redirect"))
    into_view(t, "AI tool", "combo box")
    choose(t, "AI tool", "None")
    wait("it is saved", lambda: nested("AiChatProvider") == -1)
    wait("no test any more", lambda: not there("Test AI redirect"))
