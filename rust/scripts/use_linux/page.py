"""A window behind OddSnap for `run.py`, which writes down every key and click that reaches it.

pattern: every pixel says where on the screen it is, so a capture can be compared with what was there.
long:    400 numbered rows that scroll.
notes:   an empty text to paste into.
plain:   one color; then its title, its color and its place like 400x300+500+200, and "free" for one without a title bar.
picture: a picture file at 300, 300, above everything; then its title and the file.
clock:   16 black and white blocks that say what time it is; then its place.
scroller: at 300, 200, 700 by 500; then pictures of the page, its header and its footer, how high those are, and where it starts.
"""
import json
import sys
import time
import tkinter

kind, log, *more = sys.argv[1:]
root = tkinter.Tk()
root.title({"pattern": "Page", "long": "Long page", "notes": "Notes"}.get(kind) or more[0])


def heard(what, **about):
    with open(log, "a", encoding="utf-8") as file:
        file.write(json.dumps({"what": what, "time": time.time(), **about}) + "\n")


root.bind_all("<KeyPress>", lambda event: heard("key", key=event.keysym))
root.bind_all("<ButtonPress>", lambda event: heard("press", button=event.num, x=event.x_root, y=event.y_root))
root.bind_all("<ButtonRelease>", lambda event: heard("release", button=event.num, x=event.x_root, y=event.y_root))
root.bind_all("<FocusIn>", lambda event: heard("focus"))

if kind == "pattern":
    import numpy
    from PIL import Image, ImageTk

    root.attributes("-zoomed", True)
    canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0)
    canvas.pack(fill="both", expand=True)
    root.update()

    drawn = None

    def draw(_=None):
        global drawn
        place = w, h, left, top = canvas.winfo_width(), canvas.winfo_height(), canvas.winfo_rootx(), canvas.winfo_rooty()
        if place == drawn:
            return
        drawn = place
        y, x = numpy.mgrid[top:top + h, left:left + w].clip(0)
        pixels = numpy.stack([x & 255, y & 255, (x >> 8) | (y >> 8) << 3], axis=-1).astype(numpy.uint8)
        canvas.picture = ImageTk.PhotoImage(Image.fromarray(pixels))
        canvas.delete("all")
        canvas.create_image(0, 0, anchor="nw", image=canvas.picture)

    def follow():
        draw()
        root.after(200, follow)

    # Also when only its place is another one: a window that is made as large as the screen can get its size first and move after.
    root.bind("<Configure>", draw)
    follow()
elif kind == "long":
    root.geometry("900x700+200+120")
    canvas = tkinter.Canvas(root, background="white", highlightthickness=0, scrollregion=(0, 0, 860, 400 * 40), yscrollincrement=40)
    bar = tkinter.Scrollbar(root, command=canvas.yview)
    canvas.configure(yscrollcommand=bar.set)
    bar.pack(side="right", fill="y")
    canvas.pack(fill="both", expand=True)
    for row in range(400):
        # A stripe whose color says which row it is.
        canvas.create_rectangle(0, row * 40, 40, row * 40 + 40, width=0, fill=f"#{row & 15:x}f{row >> 4 & 15:x}")
        canvas.create_text(60, row * 40 + 20, anchor="w", font=("DejaVu Sans", 14), text=f"Row {row} of a long page, {row * 7919 % 10007}")
    canvas.bind_all("<Button-4>", lambda _: canvas.yview_scroll(-1, "units"))
    canvas.bind_all("<Button-5>", lambda _: canvas.yview_scroll(1, "units"))
elif kind == "notes":
    root.geometry("700x400+200+300")
    text = tkinter.Text(root, font=("DejaVu Sans", 14))
    text.pack(fill="both", expand=True)
    text.focus_set()

    def write(_=None):
        with open(log + ".txt", "w", encoding="utf-8") as file:
            file.write(text.get("1.0", "end-1c"))
        root.after(100, write)

    write()
elif kind == "plain":
    root.configure(background=more[1])
    root.geometry(more[2])
    if "free" in more:
        root.overrideredirect(True)
    root.lift()
elif kind == "clock":
    left, top, right, bottom = map(int, more)
    root.overrideredirect(True)
    root.geometry(f"{right - left}x{bottom - top}+{left}+{top}")
    canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0, background="black")
    canvas.pack(fill="both", expand=True)
    blocks = [canvas.create_rectangle(bit % 8 * 40, bit // 8 * 80, bit % 8 * 40 + 40, bit // 8 * 80 + 80, width=0) for bit in range(16)]

    def go_on():
        now = int(time.time() * 100) & 0xFFFF
        for bit, block in enumerate(blocks):
            canvas.itemconfigure(block, fill="white" if (now ^ now >> 1) >> bit & 1 else "black")
        root.after(12, go_on)

    go_on()
    root.lift()
elif kind == "scroller":
    from PIL import Image, ImageTk

    pictures = [Image.open(file) for file in more[:3]]
    header, footer, at = map(int, more[3:])
    high = 500 - header - footer
    root.overrideredirect(True)
    root.geometry("700x500+300+200")
    canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0)
    canvas.pack(fill="both", expand=True)
    shown = Image.new("RGB", (700, 500))

    def turn(by):
        global at
        at = min(max(at + by, 0), pictures[0].height - high)
        shown.paste(pictures[0].crop((0, at, 700, at + high)), (0, header))
        if header:
            shown.paste(pictures[1], (0, 0))
        if footer:
            shown.paste(pictures[2], (0, 500 - footer))
        canvas.picture = ImageTk.PhotoImage(shown)
        canvas.delete("all")
        canvas.create_image(0, 0, anchor="nw", image=canvas.picture)

    canvas.bind_all("<Button-4>", lambda _: turn(-120))
    canvas.bind_all("<Button-5>", lambda _: turn(120))
    turn(0)
    root.lift()
else:
    from PIL import Image, ImageTk

    root.overrideredirect(True)
    picture = ImageTk.PhotoImage(Image.open(more[1]))
    root.geometry("+300+300")
    tkinter.Label(root, image=picture, borderwidth=0, highlightthickness=0).pack()
    root.lift()
root.update()
root.after(300, lambda: heard("ready"))
root.mainloop()
