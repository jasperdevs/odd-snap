"""A window behind OddSnap for `run.py`, which writes down every key and click that reaches it.

pattern: every pixel says where on the screen it is, so a capture can be compared with what was there.
long:    400 numbered rows that scroll.
notes:   an empty text to paste into.
"""
import ctypes
import json
import sys
import time
import tkinter

ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
kind, log = sys.argv[1:3]
root = tkinter.Tk()
root.title({"pattern": "Page", "long": "Long page", "notes": "Notes"}[kind])


def heard(what, **more):
    with open(log, "a", encoding="utf-8") as file:
        file.write(json.dumps({"what": what, "time": time.time(), **more}) + "\n")


root.bind_all("<KeyPress>", lambda event: heard("key", key=event.keysym))
root.bind_all("<ButtonPress>", lambda event: heard("press", button=event.num, x=event.x_root, y=event.y_root))
root.bind_all("<ButtonRelease>", lambda event: heard("release", button=event.num, x=event.x_root, y=event.y_root))
root.bind_all("<FocusIn>", lambda event: heard("focus"))

if kind == "pattern":
    import numpy
    from PIL import Image, ImageTk

    root.state("zoomed")
    canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0)
    canvas.pack(fill="both", expand=True)
    root.update()

    def draw(_=None):
        w, h, left, top = canvas.winfo_width(), canvas.winfo_height(), canvas.winfo_rootx(), canvas.winfo_rooty()
        y, x = numpy.mgrid[top:top + h, left:left + w].clip(0)
        pixels = numpy.stack([x & 255, y & 255, (x >> 8) | (y >> 8) << 3], axis=-1).astype(numpy.uint8)
        canvas.picture = ImageTk.PhotoImage(Image.fromarray(pixels))
        canvas.delete("all")
        canvas.create_image(0, 0, anchor="nw", image=canvas.picture)

    canvas.bind("<Configure>", draw)
    draw()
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
        canvas.create_text(60, row * 40 + 20, anchor="w", font=("Segoe UI", 14), text=f"Row {row} of a long page, {row * 7919 % 10007}")
    canvas.bind_all("<MouseWheel>", lambda event: canvas.yview_scroll(-event.delta // 120 or (-1 if event.delta > 0 else 1), "units"))
    canvas.bind_all("<Home>", lambda _: canvas.yview_moveto(0))
else:
    root.geometry("700x400+200+300")
    text = tkinter.Text(root, font=("Segoe UI", 14))
    text.pack(fill="both", expand=True)
    text.focus_set()

    def write(_=None):
        with open(log + ".txt", "w", encoding="utf-8") as file:
            file.write(text.get("1.0", "end-1c"))
        root.after(100, write)

    write()
heard("ready")
root.mainloop()
