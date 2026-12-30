"""Anything, in any order, for minutes. Each on a machine of its own, and every time with other dice."""
from base import *

BEFORE = len(CHECKS)
from part_breaking import clicks_anything

del CHECKS[BEFORE:]


def once(n):
    @check(f"clicking and typing anything, {n}")
    def _(t):
        clicks_anything(t, int(time.time()) * 10 + n, 900)


for n in range(1, 7):
    once(n)
