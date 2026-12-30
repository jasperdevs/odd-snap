"""Anything, in any order, for minutes. Each on a machine of its own, and half of them every time with other dice."""
from base import *

BEFORE = len(CHECKS)
from part_breaking import clicks_anything

del CHECKS[BEFORE:]


def once(n):
    @check(f"clicking and typing anything, {n}", errors=True)
    def _(t):
        # With the first number OddSnap broke once, and with the second it stood still. The dice are the same then, the time is not.
        clicks_anything(t, 17985932641 if n == 1 else 17986020364 if n < 4 else int(time.time()) * 10 + n, 900)


for n in range(1, 7):
    once(n)
