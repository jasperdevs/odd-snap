"""What is heard: every sound of OddSnap, when it comes, how loud, how long, and one after another.

Sound goes into a speaker that nobody hears, and `Listen` records what comes out of it. What it should be is worked out here
once more, from the formulas of `Services/SoundPackSynth.cs`, and the two are laid over each other. A file of the user is a tone.
"""
import contextlib
import functools
import importlib.util
import math
import wave

import base
from base import *

# What other parts of here know, without their checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("sounds_more_history", HERE / "part_more_history.py")
H = importlib.util.module_from_spec(_about)
_about.loader.exec_module(H)
del CHECKS[_count:]
U, F, G = H.private("more_uploads"), H.private("more_recording"), H.private("more_scrolling")
S, codes = U.S, H.lend("reading", [])

ASSETS = HERE.parents[2] / "src" / "OddSnap" / "Assets"
RATE = 44100
PACKS = ["Default", "Soft", "Retro", "Shutter", "Chime", "Pop", "Click", "Arcade", "Custom"]
EVENTS = ["Capture", "Color", "Text", "Scan", "RecordStart", "RecordStop", "UploadStart", "UploadDone", "Error"]


# Making the sounds, as the C# app does

class Dice:
    """The random numbers of .NET for a given start."""

    def __init__(self, start):
        top = self.top = 2 ** 31 - 1
        seeds = self.seeds = [0] * 56
        last, following = 161803398 - start, 1
        seeds[55] = last
        for i in range(1, 55):
            seeds[21 * i % 55] = following
            following, last = (last - following) % top if last < following else last - following, following
        for _ in range(4):
            for i in range(1, 56):
                n = i + 30
                seeds[i] -= seeds[1 + (n - 55 if n >= 55 else n)]
                seeds[i] += top if seeds[i] < 0 else 0
        self.at, self.other = 0, 21

    def either_side(self):
        """From -1 to 1."""
        self.at, self.other = (1 if n >= 55 else n + 1 for n in (self.at, self.other))
        number = self.seeds[self.at] - self.seeds[self.other]
        number += self.top if number < 0 else 0
        self.seeds[self.at] = number
        return number / self.top * 2 - 1


def higher(hertz, steps):
    return hertz * 2 ** (steps / 12)


def fade(t, attack):
    return numpy.where(t >= attack, 1.0, 0.5 - 0.5 * numpy.cos(math.pi * t / attack))


def share(hertz):
    return 1 - math.exp(-2 * math.pi * hertz / RATE)


class Track:
    def __init__(self, seconds):
        self.sides, self.dice = numpy.zeros((2, int(seconds * RATE))), Dice(20)

    def add(self, start, seconds, sample_at, alone=False):
        """`sample_at` gets the times and the side, -1 or 1. `alone`: it cuts off what was playing."""
        first = int(start * RATE)
        for samples, side in zip(self.sides[:, first:], (-1, 1)):
            count = min(int(seconds * RATE), len(samples))
            t = numpy.arange(count) / RATE
            before = samples[:count] * (numpy.maximum(1 - t / 0.002, 0) if alone else 1)
            samples[:count] = before + sample_at(t, side) * numpy.minimum((seconds - t) / 0.01, 1)
            if alone:
                samples[count:] = 0

    def recording(self, sound, start, speed, force):
        keep = share(4500)

        def sample_at(t, _):
            at = t * RATE * speed
            i = numpy.minimum(at.astype(int), len(sound) - 2)
            samples, low, lows = sound[i] + (sound[i + 1] - sound[i]) * (at - i), 0.0, []
            for one in samples.tolist():
                low += (one - low) * keep
                lows.append(low)
            lows = numpy.array(lows)
            return force * fade(t, 0.0005) * (lows + (samples - lows) * 0.4)
        self.add(start, (len(sound) - 1) / speed / RATE, sample_at)

    def ring(self, start, force, attack, width, punch, modes):
        for m, (hertz, level, decay) in enumerate(modes):
            balance = (-1) ** m * width * min(m, 2) / 2
            self.add(start, min(decay * 8 + 0.01, 0.6), lambda t, side: force * level * (1 + balance * side) * fade(t, attack) * numpy.exp(-t / decay)
                     * numpy.sin(2 * math.pi * hertz * (t + punch * 0.006 * (1 - numpy.exp(-t / 0.006)))))

    def noise(self, start, force, decay, low, high):
        high_pass, low_pass = share(low), share(high)

        def sample_at(t, _):
            rumble = smooth = smoother = 0.0
            found = []
            for _ in range(len(t)):
                smooth += (self.dice.either_side() - smooth) * low_pass
                smoother += (smooth - smoother) * low_pass
                rumble += (smoother - rumble) * high_pass
                found.append(smoother - rumble)
            return force * 2 * fade(t, 0.0004) * numpy.exp(-t / decay) * numpy.array(found)
        self.add(start, decay * 8 + 0.01, sample_at)

    def room(self, amount):
        if amount <= 0:
            return
        dry = (self.sides.sum(axis=0) / 2).tolist()
        for side, samples in enumerate(self.sides):
            wet = [0.0] * len(dry)
            for delay in (487, 577, 673, 757, 853, 967, 1069, 1201):
                line, dark = [0.0] * (delay + side * 29), 0.0
                for i, one in enumerate(dry):
                    at = i % len(line)
                    echo = line[at]
                    dark += (echo - dark) * 0.45
                    line[at] = one + dark * 0.66
                    wet[i] += echo * 0.75
            for delay in (337, 241, 149, 83):
                line = [0.0] * (delay + side * 11)
                for i, one in enumerate(wet):
                    at = i % len(line)
                    delayed, value = line[at], one + line[at] * 0.5
                    line[at] = value
                    wet[i] = delayed - value * 0.5
            samples += numpy.array(wet) * amount

    def finish(self, wanted):
        length = self.sides.shape[1]
        gain = min(0.030 * wanted / loudness(self.sides), 0.5 / abs(self.sides).max())
        over = numpy.minimum(numpy.arange(length)[::-1] / (length * 0.5), 1)
        return numpy.trunc(32767 * self.sides * gain * over * over * (3 - 2 * over)).T / 32768


def filtered(samples, b0, b1, b2, a1, a2):
    z1 = z2 = 0.0
    found = []
    for one in samples:
        now = b0 * one + z1
        z1, z2 = b1 * one - a1 * now + z2, b2 * one - a2 * now
        found.append(now)
    return found


def loudness(sides):
    """As ears hear it: the loudest fifth of a second, with the weights of ITU-R BS.1770."""
    energy = 0
    for side in sides:
        heard = filtered(side.tolist(), 1.5308412300498355, -2.6509799951536985, 1.1690790799210682, -1.6636551132560204, 0.7125954280732254)
        energy = energy + numpy.array(filtered(heard, 1.0, -2.0, 1.0, -1.9891696736297957, 0.9891990357870394)) ** 2
    sums, window = numpy.concatenate([[0], numpy.cumsum(energy)]), RATE // 5
    loudest = sums[-1] if len(energy) <= window else (sums[window:] - sums[:-window]).max()
    return math.sqrt(max(loudest, sums[1:window + 1].max()) / (2 * RATE / 5))


@functools.lru_cache(None)
def camera(name):
    with wave.open(str(ASSETS / f"{name}.wav")) as file:
        samples = numpy.frombuffer(file.readframes(file.getnframes()), "<i2").reshape(-1, file.getnchannels()).mean(axis=1) / 32768
    peak = abs(samples).max()
    click_ = int(numpy.argmax(abs(samples) > peak * 0.15))
    return samples[max(click_ - RATE // 1000, 0):] / peak


def tap(track, time_, pitch, force):
    size = higher(1, pitch)

    def sample_at(t, _):
        dice = Dice(42)
        tick = numpy.array([dice.either_side() for _ in range(len(t))])
        rise = lambda attack: numpy.where(t < attack, numpy.sin(math.pi / 2 * t / attack), 1)
        f = (720 + 20 * numpy.exp(-t * 80)) * size
        sample = tick * numpy.exp(-t * 400) * 0.06 + numpy.sin(2 * math.pi * f * t) * rise(0.004) * numpy.exp(-t * 32) * 0.30
        sample += numpy.sin(4 * math.pi * f * t) * rise(0.004) * numpy.exp(-t * 55) * 0.107 + numpy.sin(2 * math.pi * 260 * size * t) * rise(0.006) * numpy.exp(-t * 25) * 0.12
        return force * numpy.tanh(sample * 1.2)
    track.add(time_, 0.2, sample_at)


def marimba(track, time_, pitch, force):
    f = higher(523.25, pitch)
    track.ring(time_, force, 0.002, 0.08, 0.08, [(f, 1, 0.075), (f * 3.93, 0.18 * force, 0.028), (f * 9.2, 0.05 * force, 0.010)])
    track.noise(time_, force * 0.2, 0.004, 900, 6000)


def electric_piano(track, time_, pitch, force):
    f = higher(466, pitch)

    def sample_at(t, side):
        phase = 2 * math.pi * f * (1 + side * 0.0016) * t
        body = numpy.sin(phase + numpy.sin(phase) * (0.25 + 1.2 * force * numpy.exp(-t / 0.07)))
        bell = numpy.sin(phase + numpy.sin(phase * 14) * 0.45 * numpy.exp(-t / 0.03)) - numpy.sin(phase)
        return force * fade(t, 0.002) * numpy.exp(-t / 0.10) * (body + bell * 0.6)
    track.add(time_, 0.40, sample_at)


def glass(track, time_, pitch, force):
    f = higher(880, pitch)
    track.ring(time_, force, 0.0015, 0.2, 0, [(f * 0.9993, 0.6, 0.13), (f * 1.0007, 0.6, 0.12), (f * 0.5, 0.1, 0.03), (f * 2.756, 0.17, 0.06), (f * 2.761, 0.14, 0.055), (f * 5.404, 0.06, 0.022)])
    track.noise(time_, force * 0.12, 0.002, 2500, 9000)


def droplet(track, time_, pitch, force):
    f = higher(480, pitch)

    def sample_at(t, _):
        phase = 2 * math.pi * f * (t + 4.5 * t * t)
        return force * fade(t, 0.0012) * numpy.exp(-t / 0.026) * (numpy.sin(phase) + 0.12 * numpy.sin(2 * phase) * numpy.exp(-t / 0.01))
    track.add(time_, 0.16, sample_at)
    track.noise(time_, force * 0.2, 0.0025, 1500, 7000)


def key(track, time_, pitch, force):
    size = higher(1, pitch * 0.6)
    modes = [(168, 0.4, 0.018), (391, 0.5, 0.012), (742, 0.55, 0.010), (1580, 0.4, 0.007), (2870, 0.3, 0.005), (4630, 0.14, 0.003)]
    track.ring(time_, force, 0.0006, 0.1, 0.3, [(hertz * size, level, decay) for hertz, level, decay in modes])
    track.noise(time_, force * 0.45, 0.003, 1200, 8000)


def shutter(track, time_, pitch, force):
    track.recording(camera("shutter-open")[int(0.0217 * RATE):], time_, higher(1, pitch * 0.6), force)
    camera_body(track, time_, pitch, force * 0.3)


def camera_body(track, time_, pitch, force):
    size = higher(1, pitch * 0.5)
    modes = [(137, 0.12, 0.018), (286, 0.2, 0.012), (655, 0.6, 0.010), (1180, 0.45, 0.007)]
    track.ring(time_, force, 0.0008, 0.08, 0.4, [(hertz * size, level, decay) for hertz, level, decay in modes])


def chip(track, time_, pitch, force):
    f = higher(659.26, pitch)

    def sample_at(t, _):
        step = numpy.floor(t * 60) / 60
        volume, duty = numpy.round(15 * numpy.exp(-step / 0.055)) / 15, numpy.where(step < 0.03, 0.5, 0.25)
        sound = sum(numpy.sin(math.pi * n * duty) / n ** 1.2 * numpy.cos(2 * math.pi * n * f * t) for n in range(1, min(int(10000 / f), 16) + 1))
        return force * fade(t, 0.001) * volume * sound
    track.add(time_, 0.28, sample_at, alone=True)


# Seconds, how much of the room, how loud, and one strike.
INSTRUMENTS = {
    "Default": (0.20, 0, 1, tap), "Soft": (0.42, 0.08, 0.8, marimba), "Retro": (0.42, 0.06, 0.95, electric_piano), "Shutter": (0.30, 0.04, 1, shutter), "Chime": (0.48, 0.11, 0.9, glass),
    "Pop": (0.28, 0.06, 1, droplet), "Click": (0.24, 0.04, 1, key), "Arcade": (0.32, 0.04, 1.05, chip),
}
# When, how many half notes higher, and how hard.
USUAL_HITS = {
    "Capture": [(0, 0, 1), (0.01, 12, 0.25)], "Color": [(0, 7, 0.8)], "Text": [(0, 0, 0.7), (0.055, 5, 0.75)], "Scan": [(0, 0, 0.6), (0.055, 5, 0.7), (0.11, 9, 0.75)],
    "RecordStart": [(0, 0, 0.8), (0.07, 7, 1)], "RecordStop": [(0, 7, 0.8), (0.1, 0, 1)], "UploadStart": [(0, 7, 0.6)], "UploadDone": [(0, 7, 0.7), (0.085, 12, 1)], "Error": [(0, -2, 0.9), (0.11, -5, 1)],
}
HITS = {
    "Default": {"Capture": [(0, 0, 1)], "RecordStart": [(0, -5, 0.8), (0.07, 2, 1)], "RecordStop": [(0, 2, 0.8), (0.1, -5, 1)], "UploadStart": [(0, 4, 0.6)], "UploadDone": [(0, 4, 0.7), (0.085, 9, 1)],
                "Error": [(0, -4, 0.9), (0.11, -7, 1)]},
    "Shutter": {"Capture": [(0, 1, 0.10), (0.022, 0, 0.16), (0.082, -3, 0.34)]},
    "Click": {"Capture": [(0, 0, 1), (0.062, 5, 0.28)], "RecordStart": [(0, 0, 0.8), (0.07, 5, 1)], "RecordStop": [(0, 5, 0.8), (0.085, 0, 1)], "Scan": [(0, 3, 0.6), (0.055, 5, 0.7), (0.11, 8, 0.9)],
              "Error": [(0, -5, 1), (0.1, -6, 0.9)]},
    "Pop": {"Capture": [(0, 0, 1), (0.055, 5, 0.28)], "Scan": [(0, 0, 0.7), (0.05, 4, 0.8), (0.1, 9, 0.9)]},
    "Arcade": {"Capture": [(0, 0, 1), (0.045, 7, 0.55)], "UploadDone": [(0, 0, 0.8), (0.05, 4, 0.85), (0.1, 7, 0.9), (0.15, 12, 1)]},
}


@functools.lru_cache(None)
def sound_of(pack, event="Capture", take=0):
    """Left and right, from -1 to 1. A capture has five takes."""
    dice = Dice(take)
    vary = lambda by: dice.either_side() * by if take else 0
    seconds, room, loud, strike = INSTRUMENTS[pack]
    track = Track(0.22 if event == "RecordStart" else seconds)
    speed = 1 + vary(0.06)
    if pack == "Shutter":
        same("the only sound of this pack that is made here", event, "Capture")
        track.recording(camera("shutter"), 0, speed, 1)
        strike = camera_body
    for when, pitch, force in HITS.get(pack, {}).get(event, USUAL_HITS[event]):
        pitch += vary(0.35)
        strike(track, when / speed, pitch, force * (1 + vary(0.1)))
    track.room(room)
    return track.finish(loud * {"Capture": 0.845, "UploadStart": 0.72}.get(event, 1))


# Hearing them

class Listen:
    """Everything that comes out of the speaker, and when."""

    def __init__(self):
        true("there is a sound server", subprocess.run(["pactl", "info"], capture_output=True, timeout=15).returncode == 0)
        # When a sound begins, PulseAudio takes back the silence it had ready. What is recorded from a usual speaker misses
        # the first hundredths of a second then, although they are played.
        have = subprocess.run(["pactl", "list", "short", "sinks"], capture_output=True, timeout=15).stdout.decode()
        if "\theard\t" not in have:
            subprocess.run(["pactl", "load-module", "module-null-sink", "sink_name=heard", "norewinds=1"], check=True, timeout=15, stdout=subprocess.DEVNULL)
        subprocess.run(["pactl", "set-default-sink", "heard"], check=True, timeout=15)
        subprocess.run(["pactl", "set-sink-volume", "@DEFAULT_SINK@", "100%"], check=True, timeout=15)
        subprocess.run(["pactl", "set-sink-mute", "@DEFAULT_SINK@", "0"], check=True, timeout=15)
        self.data, self.starts = bytearray(), []

    def go_on(self):
        while piece := self.process.stdout.read1(RATE // 100 * 8):
            self.data += piece
            self.starts.append(time.time() - len(self.data) / 8 / RATE)

    def __enter__(self):
        how = ["--device=@DEFAULT_MONITOR@", "--format=float32le", f"--rate={RATE}", "--channels=2", "--latency-msec=20", "--raw"]
        self.process = subprocess.Popen(["parec", *how], stdout=subprocess.PIPE)
        self.thread = threading.Thread(target=self.go_on, daemon=True)
        self.thread.start()
        try:
            wait("the speaker is recorded", lambda: self.data, 8)
            time.sleep(0.3)
        except Fail:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()
        self.thread.join(3)

    def samples(self, since=0.0, until=None):
        """`since` and `until`: times of the day."""
        # What came late was still played in time.
        begin_ = min(self.starts)
        first = lambda moment: max(0, round((moment - begin_) * RATE))
        found = numpy.frombuffer(bytes(self.data[:len(self.data) // 8 * 8]), "<f4").reshape(-1, 2)
        return found[first(since):first(until) if until else None]

    def sounds(self, since, pack="Default", events=None, seconds=1.2):
        """What was played since then and in the next seconds: each sound of this pack with its second, its likeness and how
        strong it is, 1 at full volume. Nothing else may be heard."""
        time.sleep(seconds)
        samples = self.samples(since)
        found = recognized(samples, pack, events)
        rest = samples.copy()
        for one in found:
            first = round(one.at * RATE)
            rest[max(first - 300, 0):first + len(sound_of(pack, one.name, one.take)) + 300] = 0
        where_ = numpy.flatnonzero(abs(rest).max(axis=1) > 0.002)
        if len(where_):
            raise Fail(f"beside {[vars(one) for one in found]} something else is heard from {where_[0] / RATE:.2f} to {where_[-1] / RATE:.2f} s, at most {abs(rest).max():.3f}")
        print("      heard:", [(one.name, one.take, round(one.at, 2), one.like, one.strong) for one in found])
        return found

    def nothing(self, since, seconds=1.2):
        time.sleep(seconds)
        samples = self.samples(since)
        true(f"{len(samples) / RATE:.1f} seconds were recorded, at most {abs(samples).max():.4f} strong", len(samples) > RATE / 2 and abs(samples).max() < 0.0005)


def likeness(samples, sound):
    """For every place where it could begin: how much what is there is like it, from -1 to 1, and how strong it is."""
    count = len(samples) - len(sound) + 1
    if count < 1:
        return numpy.zeros(0), numpy.zeros(0)
    size = 2 ** math.ceil(math.log2(len(samples) + len(sound)))
    both = sum(numpy.fft.irfft(numpy.fft.rfft(samples[:, side], size) * numpy.fft.rfft(sound[:, side], size).conj(), size)[:count] for side in (0, 1))
    sums = numpy.concatenate([[0], numpy.cumsum((samples.astype(float) ** 2).sum(axis=1))])
    energy, own = sums[len(sound):] - sums[:-len(sound)], float((sound ** 2).sum())
    return both / numpy.sqrt(numpy.maximum(energy, own * 1e-7) * own), both / own


def recognized(samples, pack="Default", events=None, start=None, least=0.95):
    """The sounds of a pack in what was recorded, in their order. `start`: only this much of each is compared, for those that
    are cut off by the next one."""
    known = [(event, take) for event in events or (EVENTS if pack == "Default" else ["Capture"]) for take in range(5 if event == "Capture" else 1)]
    hits = []
    for event, take in known:
        same_, strong = likeness(samples, sound_of(pack, event, take)[:start and int(start * RATE)])
        for at in numpy.flatnonzero((same_ > least) & (strong > 0.02)):
            hits.append((float(same_[at]), int(at), event, take, float(strong[at])))
    found, long = [], (start or INSTRUMENTS[pack][0]) * RATE
    for one in sorted(hits, reverse=True):
        if all(abs(one[1] - other[1]) > 0.8 * long for other in found):
            found.append(one)
    return [SimpleNamespace(name=event, take=take, at=at / RATE, like=round(like, 3), strong=round(strong, 3)) for like, at, event, take, strong in sorted(found, key=lambda one: one[1])]


names = lambda found: [one.name for one in found]


def length_of(samples):
    """From the first moment that is heard to the last."""
    loud = numpy.flatnonzero(abs(samples).max(axis=1) > 0.0003)
    return (loud[-1] - loud[0] + 1) / RATE if len(loud) else 0


# Tones, for files of the user

def tone(name, hertz=1000, seconds=1.0, silence=0.0, *how):
    """A file of this kind. `how`: more for FFmpeg."""
    file, plain_ = WORK / name, WORK / f"{name}.wav"
    at = numpy.arange(int(RATE * seconds)) / RATE
    with wave.open(str(plain_), "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        # It comes and goes softly, so it is only this tone.
        soft = numpy.minimum(numpy.minimum(at, at[::-1]) / 0.01, 1)
        out.writeframes((numpy.concatenate([0.25 * soft * numpy.sin(2 * numpy.pi * hertz * at), numpy.zeros(int(silence * RATE))]) * 32767).astype("<i2").tobytes())
    if file.suffix == ".wav" and not how:
        plain_.replace(file)
    else:
        F.film.tell("ffmpeg", "-y", "-v", "error", "-i", plain_, *how, file)
    return file


def tones(samples, hertz=1000, least=0.1):
    """When this tone was heard: the second at which it began, and how long."""
    turning = numpy.exp(-2j * numpy.pi * hertz * numpy.arange(len(samples)) / RATE)
    sums, wide = numpy.concatenate([[0], numpy.cumsum(samples.mean(axis=1) * turning)]), RATE // 50
    is_there = numpy.concatenate([[0], (2 * abs(sums[wide:] - sums[:-wide]) / wide > least).astype(int), [0]])
    ends = numpy.flatnonzero(numpy.diff(is_there))
    return [((first + wide / 2) / RATE, (last - first) / RATE) for first, last in zip(ends[::2], ends[1::2]) if last - first > RATE / 50]


HEARD = {"MuteSounds": False}
OWN = lambda file, **more: HEARD | {"SoundPack": 8, "CustomCaptureSoundPath": str(file)} | more


def start(t, settings):
    t.app.start(settings)
    # The next check starts it with its own again.
    t.app.wanted = None
    time.sleep(1)


def capture(t):
    """Returns when it was asked for."""
    began = time.time()
    t.app.run("fullscreen")
    return began


def pick(t, at=(333, 444)):
    t.app.capture("color")
    began = time.time()
    click(*at)
    t.app.no_overlay()
    return began


def go_wrong(t):
    """A file that is no picture is to be edited."""
    file = WORK / "no picture.png"
    file.write_text("nothing to see")
    began = time.time()
    t.app.run("edit", file)
    return began


def shown(name, picture):
    file = WORK / f"{name}.png"
    picture.save(file)
    return Page("picture", name, file, "managed"), (300, 300, 300 + picture.width, 300 + picture.height)


# What is heard when

@check("the sound of a capture", "Capture sound plays when a screenshot is taken", "Default is a soft tap", settings=HEARD)
def _(t):
    with Listen() as heard:
        heard.nothing(0, 0.7)
        found = heard.sounds(capture(t))
        same("what was heard", names(found), ["Capture"])
        true(f"it is as strong as it should be: {found[0].strong}", abs(found[0].strong - 1) < 0.03)
        t.file()


@check("the sound of a color", "Color sound plays when a color is picked", "A sound plays when a colour is taken", "A message shows the color, with a sound", settings=HEARD)
def _(t):
    with Listen() as heard:
        found = heard.sounds(pick(t))
        same("what was heard", names(found), ["Color"])
        said = t.app.message("Color copied")
        # Letters and numbers are mixed up when they are read.
        alike = str.maketrans("OQDILSBAZ", "000115842", " ")
        true(f"the message has the color: {said}", (copied_text() or "?").strip("#").upper().translate(alike) in said.upper().translate(alike))


@check("the sound of text that is copied at once", "Text sound plays when text is read", "A sound plays when text is found", "Text: reads the text in the area, with a sound", settings=HEARD | {"OcrAutoCopyToClipboard": True})
def _(t):
    page, area = shown("Words", lettering("purple elephant"))
    with page, Listen() as heard:
        t.app.capture("text")
        began = time.time()
        drag(*area)
        same("the text", bare(wait("the text is copied", copied_text, 15)), "purpleelephant")
        same("what was heard", names(heard.sounds(began)), ["Text"])


@check("the sounds of the window with text", "Text sound also plays when text is copied from the text window", "\"Copy text\" copies it, with a sound and a message", settings=HEARD | {"OcrAutoCopyToClipboard": False})
def _(t):
    page, area = shown("Words", lettering("purple elephant"))
    with page, Listen() as heard:
        t.app.capture("text")
        began = time.time()
        drag(*area)
        t.app.window("Text capture", 15)
        same("when it opens", names(heard.sounds(began)), ["Text"])
        same("the clipboard", clipboard_kinds(), [])
        began = time.time()
        t.app.press("Copy text", window="Text capture", kind="button")
        same("the text", bare(wait("the text is copied", copied_text)), "purpleelephant")
        same("when it is copied", names(heard.sounds(began)), ["Text"])
        t.app.message("Copied")


def said_in(picture):
    file = io.BytesIO()
    picture = ImageOps.autocontrast(picture.convert("L"))
    picture.resize((picture.width * 3, picture.height * 3), Image.LANCZOS).save(file, "PNG")
    done = subprocess.run(["tesseract", "stdin", "stdout", "--psm", "11", "-l", "eng"], input=file.getvalue(), capture_output=True, timeout=60)
    return bare(done.stdout.decode("utf-8", "replace"))


@check("the sound of a code", "Scan sound plays when a code is found", "Scan sound plays (", "Scan: shows \"Reading code...\" with a sound", settings=HEARD)
def _(t):
    page, area = shown("Code", codes.code_picture(*codes.LONG_QR, size=5))
    with page, Listen() as heard:
        t.app.capture("scan")
        began = time.time()
        drag(*area)
        # That message is only there until the code is read.
        seen = []
        while time.time() < began + 2.5:
            now = screen((W - 380, base.H - 130, W, base.H))
            if not seen or not is_like(now, seen[-1], 0):
                seen.append(now)
        same("the text", wait("the text of the code is copied", copied_text, 20), codes.LONG_TEXT)
        same("what was heard", names(heard.sounds(began)), ["Scan"])
        said = [said_in(picture) for picture in seen[:40]]
        true(f"what the messages said: {said}", any("readingcode" in one for one in said))


@check("the sounds of messages", "A message plays the capture sound", "An error plays the error sound", "Error sound plays with error messages", settings=HEARD, errors=True)
def _(t):
    with Listen() as heard:
        t.app.capture("scan")
        began = time.time()
        # The page has no code.
        drag(700, 600, 900, 750)
        t.app.message("No QR/barcode found", 25)
        same("a message after the sound for looking", names(heard.sounds(began)), ["Scan", "Capture"])
        t.app.calm()
        found = heard.sounds(go_wrong(t))
        same("an error", names(found), ["Error"])
        t.app.message("could not open this image")


@check("the sounds of a recording", "Record start sound plays when a recording starts", "Record stop sound plays when a recording stops", "Start sound plays (", "Stop sound plays (", settings=F.PLAIN | HEARD)
def _(t):
    with Listen() as heard:
        F.chooser(t)
        began = time.time()
        drag(*F.AREA)
        wait("the bar", lambda: F.bar(t.app), 10)
        same("at its start", names(heard.sounds(began, seconds=1.5)), ["RecordStart"])
        began = time.time()
        F.stop(t)
        F.saved(t)
        found = heard.sounds(began)
        # The preview comes when the file is done.
        same("at its end", names(found), ["RecordStop", "Capture"])


@check("the sounds of a scrolling capture", "Scrolling capture uses the same start and stop sounds", "Starts as soon as the area is chosen, with a sound", "A sound plays when it ends", settings=G.PLAIN | HEARD)
def _(t):
    with Listen() as heard:
        G.choosing(t)
        began = time.time()
        drag(*G.AREA)
        chosen = time.time()
        wait("the bar", lambda: G.bar(t.app), 8)
        found = heard.sounds(began)
        same("at its start", names(found), ["RecordStart"])
        true(f"{began + found[0].at - chosen:.2f} seconds after the area was chosen", began + found[0].at - chosen < 1.2)
        began = time.time()
        keys("enter")
        t.file(seconds=20)
        same("at its end", names(heard.sounds(began)), ["RecordStop", "Capture"])


@check("the sounds of an upload", "Upload start and upload done have their own sounds", "A sound plays when an upload starts", "A sound plays when it is done", settings=U.AUTO | HEARD)
def _(t):
    server = U.web()
    server.answer = slow = U.Slow(U.link(server))
    U.to_custom(t, server)
    with Listen() as heard:
        try:
            began = time.time()
            file = U.take(t)
            wait("the server has it", lambda: server.asked)
            same("while it waits for the answer", names(heard.sounds(began)), ["UploadStart"])
            began = time.time()
        finally:
            slow.go()
        U.link_of(t, file)
        # And the message has no sound of its own.
        U.says(t, "Uploaded", "Link copied")
        same("when it is done", names(heard.sounds(began)), ["UploadDone"])


@check("the sound of an upload that fails", "An error plays the error sound", settings=U.AUTO | HEARD)
def _(t):
    server = U.web((500, "broken"))
    U.to_custom(t, server)
    with Listen() as heard:
        began = time.time()
        file = U.take(t)
        U.error_of(t, file)
        U.says(t, "Upload failed")
        found = heard.sounds(began)
        same("what was heard", names(found), ["UploadStart", "Error"])


@check("messages about AI make no sound of their own", "Upload and AI messages are silent", settings=U.QUIET | HEARD)
def _(t):
    with U.World(t, sites=U.SITES) as world, Listen() as heard:
        U.ai(t, U.CLAUDE)
        began = time.time()
        U.for_ai(t)
        world.visited("claude.ai", "/new")
        U.says(t, "AI Redirect Ready", "Opened Claude")
        time.sleep(1)
        # The second one can cut off the end of the first.
        found = recognized(heard.samples(began), start=0.15)
        same("only the sounds of sending it", names(found), ["UploadStart", "UploadDone"])


@check("nothing is heard with Mute", "Mute capture sounds: on or off, default off; it mutes every sound", errors=True, fresh=True, settings={"MuteSounds": None})
def _(t):
    pane = S.Pane(t, "General")
    with Listen() as heard:
        pane.flip("Mute capture sounds", "MuteSounds", True)
        began = capture(t)
        t.file()
        t.app.calm()
        pick(t)
        t.app.message("Color copied")
        go_wrong(t)
        t.app.message("could not open this image")
        heard.nothing(began)
        t.app.calm()
        pane = S.Pane(t, "General")
        S.first.stays(t, "MuteSounds", True)
        pane.flip("Mute capture sounds", "MuteSounds", False)
        t.page.to_front()
        same("without it", names(heard.sounds(capture(t))), ["Capture"])


# How they sound

@check("a capture never sounds the same twice in a row", "The capture sound has 5 slightly different versions that take turns", settings=HEARD | {"SaveHistory": False})
def _(t):
    start(t, HEARD | {"SaveHistory": False})
    with Listen() as heard:
        began = time.time()
        for _ in range(7):
            capture(t)
            time.sleep(0.8)
        found = heard.sounds(began)
        same("all of them", names(found), ["Capture"] * 7)
        same("which version each is", [one.take for one in found], [0, 1, 2, 3, 4, 0, 1])


ABOUT = {
    "Soft": "Soft is a wooden marimba", "Retro": "Retro is an 80s electric piano", "Shutter": "Shutter is a recorded camera", "Chime": "Chime is a glass bar", "Pop": "Pop is a water drop",
    "Click": "Click is a keyboard key", "Arcade": "Arcade is an old game console",
}
for _pack, _line in ABOUT.items():
    @check(f"the sound of {_pack}", _line, settings=HEARD | {"SoundPack": PACKS.index(_pack)})
    def _(t, pack=_pack):
        with Listen() as heard:
            began = time.time()
            for _ in range(2):
                capture(t)
                time.sleep(1.2)
            found = heard.sounds(began, pack)
            same("two captures", names(found), ["Capture"] * 2)
            same("another version for the second", (found[1].take - found[0].take) % 5, 1)
            true(f"how strong they are: {[one.strong for one in found]}", all(abs(one.strong - 1) < 0.03 for one in found))


@check("each pack is heard when it is chosen", "Choosing a sound pack plays its capture sound", "All packs are about equally loud", "Sounds are made by the app itself, not from files, except Shutter", settings=HEARD)
def _(t):
    start(t, HEARD)
    pane, loud = S.Pane(t, "General"), {}
    with Listen() as heard:
        for pack in ("Soft", "Retro", "Shutter", "Chime", "Pop", "Click", "Arcade", "Default"):
            before = time.time()
            value = PACKS.index(pack)
            # In the list Custom comes after Default.
            pane.choose("Sound pack", "SoundPack", [(pack, value, value + 1 if value else 0)], is_long=True)
            found = heard.sounds(before, pack, seconds=1)
            same(f"what is heard for {pack}", [(one.name, one.take) for one in found], [("Capture", 0)])
            first = round(found[0].at * RATE)
            loud[pack] = 20 * math.log10(loudness(heard.samples(before)[first:first + len(sound_of(pack))].T))
    print("      loudness:", {pack: round(one, 1) for pack, one in loud.items()})
    true(f"at most 3 decibels between them: {loud}", max(loud.values()) - min(loud.values()) < 3)
    # What was heard is what the formulas give, and the camera is the one of the C# app. Nothing came from the disk.
    same("files with sound", [file for folder in (DATA, SHARE, Path(t.app.program).parent) for file in folder.rglob("*") if file.suffix in (".wav", ".mp3", ".ogg", ".flac")], [])


@check("the start of a recording is over before its first picture", "Record start sound is 0.22 seconds, so the recording does not hear it", settings=F.PLAIN | HEARD)
def _(t):
    # The other sounds of these packs take twice as long.
    for pack in ("Soft", "Retro", "Chime"):
        start(t, F.PLAIN | HEARD | {"SoundPack": PACKS.index(pack)})
        t.page.to_front()
        with Listen() as heard:
            F.chooser(t)
            began = time.time()
            drag(*F.AREA)
            wait("the bar", lambda: F.bar(t.app), 10)
            found = heard.sounds(began, pack, ["RecordStart"])
            same(f"what is heard for {pack}", names(found), ["RecordStart"])
            long = length_of(heard.samples(began))
            true(f"{pack} takes {long:.3f} seconds", 0.15 < long <= 0.222)
        t.app.press("Discard")
        wait("the bar is gone", lambda: not F.bar(t.app), 5)


@check("how loud half is", "Volume is set the way ears hear it: half is a quarter of the strength", settings=HEARD)
def _(t):
    for volume, wanted in ((100, 1), (50, 0.25), (20, 0.04), (0, None)):
        start(t, HEARD | {"SoundVolume": volume})
        with Listen() as heard:
            if wanted is None:
                began = capture(t)
                t.file(count=1)
                heard.nothing(began)
                continue
            found = heard.sounds(capture(t))
            same(f"what is heard at {volume}", names(found), ["Capture"])
            true(f"at {volume} it is {found[0].strong}, not {wanted}", abs(found[0].strong / wanted - 1) < 0.06)


# In the settings

PLAY = "Play the capture sound"


@check("the button that plays the sound", "A play button plays the capture sound again", settings=HEARD | {"SoundPack": 7})
def _(t):
    pane = S.Pane(t, "General")
    button = pane.see(PLAY, S.BUTTON)
    with Listen() as heard:
        heard.nothing(0, 1)
        for n in (1, 2):
            began = time.time()
            button.click()
            found = heard.sounds(began, "Arcade")
            same(f"press {n}", [(one.name, one.take) for one in found], [("Capture", 0)])


@check("a muted sound can still be tried", "Muted sounds are still heard when you test them in settings", settings={"MuteSounds": True})
def _(t):
    pane = S.Pane(t, "General")
    with Listen() as heard:
        began = time.time()
        pane.see(PLAY, S.BUTTON).click()
        same("the button", names(heard.sounds(began)), ["Capture"])
        began = time.time()
        pane.choose("Sound pack", "SoundPack", [("Pop", 5, 6)], is_long=True)
        same("another pack", names(heard.sounds(began, "Pop")), ["Capture"])
        t.page.to_front()
        began = capture(t)
        t.file()
        heard.nothing(began)


@check("the volume is heard once the slider rests", "Volume is saved and heard after the slider rests for 0.25 seconds", settings=HEARD)
def _(t):
    start(t, HEARD)
    pane = S.Pane(t, "General")
    left, top, right, bottom = pane.see("Sound volume", lambda part: part.kind == "slider").area
    S.pull((left + right) // 2, (top + bottom) // 2, left + (right - left) // 4, (top + bottom) // 2)
    keys("end")
    S.is_saved(t, "SoundVolume", 100)
    time.sleep(1)
    with Listen() as heard:
        began = time.time()
        for _ in range(4):
            keys("left", pause=0.05)
        pressed = time.time()
        same("what is saved right then", t.app.settings()["SoundVolume"], 100)
        S.is_saved(t, "SoundVolume", 80)
        found = heard.sounds(began)
        same("one sound for all of it", names(found), ["Capture"])
        true(f"as strong as at 80: {found[0].strong}", abs(found[0].strong - 0.64) < 0.03)
        late = began + found[0].at - pressed
        true(f"{late:.2f} seconds after the last step", 0.12 < late < 1.2)


@check("the picture of the sound", "A small picture of 24 bars shows the sound and lights up while it plays", settings=HEARD | {"DisableAnimations": False})
def _(t):
    # 24 steps, each louder than the one before.
    seconds, count = 3.0, 24
    at = numpy.arange(int(RATE * seconds)) / RATE
    file = WORK / "stairs.wav"
    with wave.open(str(file), "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        step = numpy.minimum((at / seconds * count).astype(int), count - 1)
        out.writeframes((0.4 * (step + 1) / count * numpy.sin(2 * numpy.pi * 800 * at) * 32767).astype("<i2").tobytes())
    start(t, OWN(file, DisableAnimations=False))
    pane = S.Pane(t, "General")
    area = pane.see(PLAY, S.BUTTON).area

    def bars():
        """Height of each bar and whether it is lit. They are 2 wide and 2 apart, at the end of the button."""
        seen = pixels(screen(area))
        middle, high = seen.shape[0] // 2, seen.shape[0]
        back = seen[3, seen.shape[1] // 2]
        is_ink = (abs(seen - back).max(axis=-1) > 40)
        line = numpy.concatenate([[0], is_ink[middle].astype(int), [0]])
        ends = numpy.flatnonzero(numpy.diff(line))
        runs = [(first, last) for first, last in zip(ends[::2], ends[1::2]) if last - first == 2]
        found = runs[-1:]
        for one in reversed(runs[:-1]):
            if found[0][0] - one[0] != 4:
                break
            found.insert(0, one)
        color = lambda first: seen[middle, first + 1]
        return [(int(is_ink[4:high - 4, first].sum()), int(color(first).max() - color(first).min()) > 60) for first, _ in found]

    pane.rest()
    time.sleep(0.8)
    quiet = bars()
    same("how many", len(quiet), count)
    wanted = [max(20 * ((n + 1) / count) ** 0.7, 2) for n in range(count)]
    true(f"their heights: {[one[0] for one in quiet]}, not {[round(one) for one in wanted]}", all(abs(one[0] - want) <= 2 for one, want in zip(quiet, wanted)))
    same("lit before it plays", [one[1] for one in quiet], [False] * count)
    click((area[0] + area[2]) // 2, (area[1] + area[3]) // 2)
    pane.rest()
    began, lit = time.time(), []
    while time.time() < began + 4:
        now = [one[1] for one in bars()]
        lit.append((time.time() - began, sum(now)))
        same("the lit ones are at the left", now, [True] * sum(now) + [False] * (len(now) - sum(now)))
        time.sleep(0.1)
    print("      lit:", [(round(when, 1), number) for when, number in lit])
    rising = [number for when, number in lit if when < 2.8]
    true("it goes from left to right", rising == sorted(rising) and max(rising) > 18)
    for when, number in lit:
        if 0.5 < when < 2.7:
            true(f"{number} are lit after {when:.1f} of 3 seconds", abs(number - when / seconds * 25) < 5)
    same("and at the end", lit[-1][1], 0)


# The user's own file

@check("an own file is only for captures", "Custom plays your file for captures, and Default for everything else", settings=HEARD, errors=True)
def _(t):
    start(t, OWN(tone("bell.wav", 1000, 0.8)))
    with Listen() as heard:
        for _ in range(2):
            began = capture(t)
            time.sleep(1.8)
            found = tones(heard.samples(began))
            true(f"a capture is the file, once: {found}", len(found) == 1 and abs(found[0][1] - 0.8) < 0.03)
            same("and nothing of a pack", names(recognized(heard.samples(began))), [])
        same("a color", names(heard.sounds(pick(t))), ["Color"])
        t.app.calm()
        same("an error", names(heard.sounds(go_wrong(t))), ["Error"])


@check("a very short file is heard too", "Custom plays your file for captures, and Default for everything else", settings=HEARD)
def _(t):
    start(t, OWN(tone("blip.wav", 1000, 0.06)))
    with Listen() as heard:
        for n in (1, 2):
            began = capture(t)
            time.sleep(1.5)
            found = tones(heard.samples(began))
            true(f"capture {n}: {found}", len(found) == 1 and abs(found[0][1] - 0.06) < 0.025)
        same("a color after it", names(heard.sounds(pick(t))), ["Color"])


@check("a long file of a kind that is not in the list", "Own sounds are cut at 5 seconds", "Own notification sounds can be any audio file with FFmpeg, cut to a maximum length", settings=HEARD)
def _(t):
    start(t, OWN(tone("long.ogg", 1300, 8)))
    with Listen() as heard:
        began = capture(t)
        time.sleep(7)
        found = tones(heard.samples(began), 1300)
        true(f"it is heard for 5 seconds: {found}", len(found) == 1 and abs(found[0][1] - 5) < 0.06)


@check("while the own file is read, and when it cannot be read", "Until the own file is loaded, or if it is broken, the pack's sound plays", settings=HEARD)
def _(t):
    broken = WORK / "broken.wav"
    broken.write_text("nothing to hear")
    start(t, OWN(broken))
    with Listen() as heard:
        same("with a broken file", names(heard.sounds(capture(t))), ["Capture"])
        true("the log says why", "Could not load the custom capture sound" in t.app.log())
        t.app.calm()
        start(t, OWN(tone("slow.wav", 1000, 0.5)))
        with F.own_ffmpeg(t, "sleep 9"):
            same("while it is read", names(heard.sounds(capture(t))), ["Capture"])
            time.sleep(9)
            began = capture(t)
            time.sleep(1.5)
            true("and then", len(tones(heard.samples(began))) == 1)


@check("own files without FFmpeg", "Own sounds need FFmpeg, except plain 16-bit WAV", settings=HEARD)
def _(t):
    for name, is_heard in (("music.mp3", False), ("plain.wav", True)):
        file = tone(name, 1000, 0.5)
        t.app.start(OWN(file))
        F.without_ffmpeg(t)
        time.sleep(1)
        log = t.app.log()
        with Listen() as heard:
            began = capture(t)
            time.sleep(1.5)
            samples = heard.samples(began)
            same(f"{name} is heard", len(tones(samples)), int(is_heard))
            same("the sound of the pack", names(recognized(samples)), [] if is_heard else ["Capture"])
        same(f"it says that {name} needs FFmpeg", f"{file}. This audio file needs FFmpeg to be read." in log, not is_heard)


@check("a WAV of another kind without FFmpeg", "Without FFmpeg only 16-bit WAV works, others say they need FFmpeg", settings=HEARD)
def _(t):
    file = tone("fine.wav", 1000, 0.5, 0, "-c:a", "pcm_s24le")
    t.app.start(OWN(file))
    F.without_ffmpeg(t)
    time.sleep(1)
    with Listen() as heard:
        same("what is heard", names(heard.sounds(capture(t))), ["Capture"])
    log = [line for line in t.app.log().splitlines() if str(file) in line]
    true(f"what the log says: {log[-1:]}", log and "This audio file needs FFmpeg to be read." in log[-1])


@check("a file with nothing in it", "A file without sound says \"The audio file has no sound.\"", settings=HEARD)
def _(t):
    file = tone("empty.wav", 1000, 0)
    start(t, OWN(file))
    wait("the log says it", lambda: f"{file}. The audio file has no sound." in t.app.log(), 6)
    with Listen() as heard:
        same("what is heard", names(heard.sounds(capture(t))), ["Capture"])


# One after another

@check("the own sound is heard to its end", "Your own sound is never cut short by the next one", settings=HEARD, errors=True)
def _(t):
    start(t, OWN(tone("hum.wav", 1000, 4)))
    with Listen() as heard:
        began = capture(t)
        wait("it is heard", lambda: tones(heard.samples(began)), 5)
        picked = pick(t) - began
        wrong = go_wrong(t) - began
        time.sleep(5)
        samples = heard.samples(began)
        first, long = true("the tone", tones(samples))[0]
        true(f"both came while it was heard: {picked:.1f} and {wrong:.1f} of {first:.1f} to {first + long:.1f}", max(picked, wrong) < first + long - 0.4)
        true(f"it is heard for {long:.2f} seconds", len(tones(samples)) == 1 and abs(long - 4) < 0.04)
        after = recognized(samples, start=0.15)
        same("and then the others, in their order", names(after), ["Color", "Error"])
        true("after its end", after[0].at > first + long - 0.02)


def press_quickly(pane, count, pause):
    at = pane.see(PLAY, S.BUTTON).middle
    move(*at)
    time.sleep(0.4)
    began = time.time()
    for _ in range(count):
        mouse_down()
        mouse_up()
        time.sleep(pause)
    return began, time.time() - began


@check("at most eight sounds wait", "Sounds play one after another, at most 8 wait", settings=HEARD)
def _(t):
    # Without FFmpeg a file is read at once. A press while it is read counts for the one before.
    t.app.start(OWN(tone("beat.wav", 1000, 2.6, 0.2)))
    F.without_ffmpeg(t)
    time.sleep(1)
    pane = S.Pane(t, "General")
    with Listen() as heard:
        began, took = press_quickly(pane, 14, 0.06)
        true(f"all presses while the first is heard: {took:.1f} s", took < 2.6)
        time.sleep(2.8 * 11)
        found = tones(heard.samples(began))
        same(f"the first and eight that waited: {[(round(at, 1), round(long, 2)) for at, long in found]}", len(found), 9)
        true("each to its end", all(abs(long - 2.6) < 0.05 for _, long in found))


@check("a newer sound cuts in", "A waiting sound may cut in after 0.18 seconds", "A new sound cuts off the one that plays", settings=HEARD | {"SoundPack": 2})
def _(t):
    start(t, HEARD | {"SoundPack": 2})
    pane = S.Pane(t, "General")
    whole = length_of(sound_of("Retro"))
    with Listen() as heard:
        began, _ = press_quickly(pane, 5, 0.04)
        time.sleep(3)
        samples = heard.samples(began)
        found = recognized(samples, "Retro", start=0.15)
        true(f"some of the five are heard: {[one.at for one in found]}", 3 <= len(found) <= 5)
        starts = [round(one.at * RATE) for one in found]
        lengths = [length_of(samples[first - 100:following - 100]) for first, following in zip(starts, [*starts[1:], len(samples)])]
        print(f"      a whole one has {whole:.2f} s, and these", [round(one, 2) for one in lengths])
        true("each but the last is cut off, but not too soon", all(0.17 <= one < whole - 0.05 for one in lengths[:-1]))
        true("the last is whole", abs(lengths[-1] - whole) < 0.03)


@check("leaving while something is heard", "Closing the app waits at most 0.75 seconds for sound", settings=HEARD)
def _(t):
    file = tone("goodbye.wav", 1000, 5)
    took = []
    for plays in (False, True):
        start(t, OWN(file))
        with Listen() as heard:
            if plays:
                began = capture(t)
                wait("it is heard", lambda: tones(heard.samples(began)), 5)
                time.sleep(0.5)
            left = time.time()
            t.app.quit()
            took.append(time.time() - left)
            if plays:
                time.sleep(1)
                found = tones(heard.samples(began))
                true(f"it ends early: {found}", len(found) == 1 and found[0][1] < 3)
    true(f"it took {took[1]:.2f} seconds, and {took[0]:.2f} without a sound", took[1] < took[0] + 1)


@check("without a sound server", "A sound that fails to play is skipped quietly", settings=HEARD)
def _(t):
    start(t, HEARD)
    t.app.stop()
    t.app.launch(PULSE_SERVER="unix:/nowhere/pulse")
    with Listen() as heard:
        began = capture(t)
        t.file()
        t.app.preview()
        pick(t)
        t.app.message("Color copied")
        heard.nothing(began)
    wait("the log says it for each", lambda: t.app.log().count("Failed to play a queued OddSnap sound.") >= 2, 5)
    same("messages about it", [said for said, _ in t.app.messages() if find_words("sound", [(word, (0, 0, 0, 0)) for word in said.split()])], [])


# The sound of a video in the window for editing

@check("the sound of a video that is edited", "Sound plays only at normal speed", settings=F.PLAIN | {"MuteSounds": True})
@F.with_films
def _(t):
    F.edited(t, F.made("tone.mp4", 6, sound=True))
    with Listen() as heard:
        for speed, is_heard in ((None, True), ("2\u00d7", False)):
            if speed:
                t.app.press("Speed", window=F.EDITING)
                t.app.choose(speed)
                time.sleep(0.4)
            keys("home")
            began = time.time()
            t.app.press("Play", window=F.EDITING)
            time.sleep(5 if is_heard else 2.5)
            long = sum(one[1] for one in tones(heard.samples(began), least=0.03))
            true(f"at {speed or 'normal speed'} the tone is heard for {long:.1f} seconds", long > 2.5 if is_heard else long == 0)
            wait("it ended", lambda: t.app.find("Play", window=F.EDITING), 8)
            time.sleep(0.5)


@check("a video without speakers", "Without speakers it plays silently", settings=F.PLAIN)
@F.with_films
def _(t):
    t.app.stop()
    t.app.launch(PULSE_SERVER="unix:/nowhere/pulse")
    t.app.wanted = None
    F.edited(t, F.made("tone.mp4", 6, sound=True))
    left, top, right, bottom = t.app.window(F.EDITING).area
    # Where the clock is.
    area = left + 60, top + 60, right - 60, bottom - 190
    keys("home")
    time.sleep(0.4)
    before = [screen(area)]
    t.app.press("Play", window=F.EDITING)
    for _ in range(4):
        time.sleep(0.5)
        before.append(screen(area))
    moved = [round(differs(one, other), 3) for one, other in zip(before, before[1:])]
    true(f"the picture goes on: {moved}", all(one > 0.002 for one in moved))
    same("messages", t.app.corner(), [])
