"""Anything, in any order, for minutes. Each on a machine of its own, and half of them every time with other dice."""
from base import *

BEFORE = len(CHECKS)
from part_breaking import clicks_anything

del CHECKS[BEFORE:]


def once(n):
    @check(f"clicking and typing anything, {n}", errors=True)
    def _(t):
        # With the first number OddSnap broke in a list of the settings, and with the second settings did not open any more.
        # The dice are the same then, the time is not.
        clicks_anything(t, {1: 17986656735, 2: 17986656735, 3: 17986158744, 4: 17986158744}.get(n) or int(time.time()) * 10 + n, 900)


for n in range(1, 7):
    once(n)
