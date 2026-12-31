"""Run the native two-peer acceptance scenarios using the peer's line protocol."""

import argparse
from collections import deque
from contextlib import ExitStack
from dataclasses import dataclass
import math
import os
from pathlib import Path
import selectors
import socket
import subprocess
import sys
import tempfile
import time


W, A, S, D = 1, 2, 4, 8
TIMEOUT, MISMATCH, HOST_LEFT = 1, 2, 3
STEP_TIMEOUT = 5
PHASE_TIMEOUT = 35
POSITION_TOLERANCE = 0.001


class Failure(RuntimeError):
    pass


def require(condition, message):
    if not condition:
        raise Failure(message)


@dataclass(frozen=True)
class Player:
    owned: bool
    x: float
    y: float

    def distance(self, other):
        return math.hypot(self.x - other.x, self.y - other.y)


@dataclass(frozen=True)
class Frame:
    tick: int
    players: dict

    def owner(self):
        owned = [key for key, player in self.players.items() if player.owned]
        require(len(owned) == 1, f"expected one local player in {self}")
        return owned[0]


class Peer:
    def __init__(self, stack, peers, label, executable, *arguments):
        self.label = label
        self.command = [str(executable), *map(str, arguments)]
        # Cheetah delays real UDP using the socket's wall clock. Pace each
        # pair via the joiner so the simulation does not time out first.
        self.paced = arguments[0] == "join" and arguments[2] > 0
        self.last_step = 0.0
        self.history = deque(maxlen=12)
        self.confirmed = ()
        self.buffer = bytearray()
        self.log = stack.enter_context(tempfile.TemporaryFile())
        self.process = subprocess.Popen(
            self.command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.log,
            bufsize=0,
        )
        stack.callback(self.close, False)
        self.selector = stack.enter_context(selectors.DefaultSelector())
        self.selector.register(self.process.stdout, selectors.EVENT_READ)
        peers.append(self)

    def read(self):
        deadline = time.monotonic() + STEP_TIMEOUT
        while b"\n" not in self.buffer:
            remaining = deadline - time.monotonic()
            require(
                remaining > 0 and self.selector.select(remaining),
                f"{self.label}: timed out waiting for a reply",
            )
            chunk = os.read(self.process.stdout.fileno(), 4096)
            require(chunk, f"{self.label}: unexpected EOF")
            self.buffer.extend(chunk)
            require(len(self.buffer) <= 65536, f"{self.label}: reply too long")
        line, _, self.buffer = self.buffer.partition(b"\n")
        reply = line.decode().strip()
        self.history.append(f"< {reply}")
        return reply

    def step(self, keys=0, action=0):
        if self.paced:
            time.sleep(max(0, self.last_step + 1 / 60 - time.monotonic()))
            self.last_step = time.monotonic()
        command = f"{keys} {action}"
        self.history.append(f"> {command}")
        self.process.stdin.write((command + "\n").encode())
        reply = self.read()
        fields = reply.split()
        if fields and fields[0] == "frame":
            try:
                tick = int(fields[1])
                players = {}
                for entry in fields[2:]:
                    if entry.startswith("wave,"):
                        _, player, generation, command = entry.split(",")
                        self.confirmed += ((int(player), int(generation), int(command)),)
                        continue
                    key, owned, x, y = entry.split(",")
                    x, y = float(x), float(y)
                    if key in players or owned not in ("0", "1") or not (
                        math.isfinite(x) and math.isfinite(y)
                    ):
                        raise ValueError(f"invalid player {entry!r}")
                    players[key] = Player(owned == "1", x, y)
                return Frame(tick, players)
            except (IndexError, ValueError) as error:
                raise Failure(f"{self.label}: malformed frame {reply!r}") from error
        require(
            reply == "connecting"
            or (len(fields) == 2 and fields[0] in ("failed", "disconnected")),
            f"{self.label}: unexpected reply {reply!r}",
        )
        return reply

    def step_frame(self, keys=0, action=0):
        return expect_frame(self.step(keys, action), self.label)

    def close(self, check=True):
        if not self.process.stdin.closed:
            self.process.stdin.close()
        try:
            code = self.process.wait(timeout=STEP_TIMEOUT)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            if check:
                raise Failure(f"{self.label}: did not exit after stdin closed")
        else:
            if check:
                require(code == 0, f"{self.label}: exit code {code}")
        finally:
            self.process.stdout.close()

    def report(self):
        print(f"\n{self.label} recent protocol for {self.command!r}:", file=sys.stderr)
        print("\n".join(self.history), file=sys.stderr)
        self.log.seek(max(0, self.log.seek(0, os.SEEK_END) - 8192))
        tail = self.log.read().decode(errors="replace").strip()
        if tail:
            print(f"{self.label} stderr:\n{tail}", file=sys.stderr)


def udp_socket():
    reserved = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        reserved.bind(("127.0.0.1", 0))
    except OSError:
        reserved.close()
        raise
    return reserved


def available_port():
    with udp_socket() as reserved:
        return reserved.getsockname()[1]


def steps(limit=480):
    deadline = time.monotonic() + PHASE_TIMEOUT
    for step in range(limit):
        require(time.monotonic() < deadline, "phase exceeded its time limit")
        yield step


def expect_frame(reply, label):
    if not isinstance(reply, Frame):
        raise Failure(f"{label}: expected frame, got {reply!r}")
    return reply


def wait_solo(host):
    for _ in steps():
        frame = host.step_frame()
        if len(frame.players) == 1:
            frame.owner()
            return frame
    raise Failure(f"{host.label}: remote player did not disappear")


def compare_pair(host_frame, join_frame, phase):
    require(
        host_frame.players.keys() == join_frame.players.keys(),
        f"{phase}: different players at tick {host_frame.tick}: "
        f"{host_frame.players} vs {join_frame.players}",
    )
    require(
        host_frame.owner() != join_frame.owner(),
        f"{phase}: peers own the same player at tick {host_frame.tick}",
    )
    for key, player in host_frame.players.items():
        remote = join_frame.players[key]
        require(
            player.distance(remote) <= POSITION_TOLERANCE,
            f"{phase}: player {key} differs at tick {host_frame.tick}: "
            f"{player} vs {remote}",
        )
    return host_frame, join_frame


def settle(host, join, phase, confirmed=((), ())):
    frames = ({}, {})
    latest = None
    for index in steps():
        latest = (host.step(), join.step())
        recorded = []
        for peer, frame, history, expected in zip((host, join), latest, frames, confirmed):
            if frame == "connecting":
                continue
            frame = expect_frame(frame, peer.label)
            require(
                peer.confirmed == expected[:len(peer.confirmed)],
                f"{phase}: {peer.label} confirmed {peer.confirmed}, expected {expected}",
            )
            if index >= 90 and len(frame.players) == 2 and peer.confirmed == expected:
                history[frame.tick] = frame
                recorded.append(frame.tick)
        # A match must involve at least one tick recorded on this step.
        common = [tick for tick in recorded if tick in frames[0] and tick in frames[1]]
        if common:
            tick = max(common)
            result = compare_pair(frames[0][tick], frames[1][tick], phase)
            print(f"{phase}: both views agree at verified tick {tick}, "
                  f"confirmed waves (host, join) = ({len(host.confirmed)}, {len(join.confirmed)})")
            return result
    raise Failure(f"{phase}: no common settled verified tick, last replies {latest}")


def move(host, join, phase, before, host_keys, join_keys):
    for _ in steps(90):
        host.step_frame(host_keys)
        join.step_frame(join_keys)
    after, _ = settle(host, join, phase)
    require(
        before.players.keys() == after.players.keys(),
        f"{phase}: player identities changed during movement",
    )
    for key, player in before.players.items():
        keys = host_keys if player.owned else join_keys
        end = after.players[key]
        distance = player.distance(end)
        if keys:
            dx, dy = end.x - player.x, end.y - player.y
            along, across = {W: (dy, dx), A: (-dx, dy), S: (-dy, dx), D: (dx, dy)}[keys]
            require(along > 0 and abs(across) <= POSITION_TOLERANCE,
                    f"{phase}: wrong direction for {key} at {after.tick}: {dx}, {dy}")
        require(
            distance > POSITION_TOLERANCE if keys else distance <= POSITION_TOLERANCE,
            f"{phase}: player {key} moved {distance} with input {keys} "
            f"at verified tick {after.tick}",
        )
    return after


def unchanged(before, after, phase):
    require(
        before.distance(after) <= POSITION_TOLERANCE,
        f"{phase}: position changed from {before} to {after}",
    )


def play(start, executable, latency, loss):
    port = available_port()
    host = start("host", executable, "host", port)
    initial = wait_solo(host)
    key = initial.owner()
    for _ in steps(90):
        host.step_frame(D)
    for _ in steps(90):
        moved = host.step_frame()
    require(
        initial.players[key].distance(moved.players[key]) > POSITION_TOLERANCE,
        "host did not move before the late join",
    )

    def connect(label):
        return start(label, executable, "join", port, latency, loss)

    join = connect("late joiner")
    pair, joined = settle(host, join, "late join")
    unchanged(moved.players[key], joined.players[key], "late join host position")
    pair = move(host, join, "host movement", pair, W, 0)
    pair = move(host, join, "joiner movement", pair, 0, A)
    move(host, join, "concurrent movement", pair, S, D)

    host.step_frame()
    join.step_frame(action=1)
    # Player 2 sends command 1 on its first join and again after two rejoins.
    first = ((2, 1, 1),)
    settle(host, join, "confirmed wave", (first, first))
    seen, _ = settle(host, join, "wave remains exactly once", (first, first))

    for attempt in range(1, 3):
        join.close()
        solo = wait_solo(host)
        require(solo.owner() == key, "host identity changed while the joiner left")
        require(host.confirmed == first, "host lost or duplicated the confirmed wave")
        unchanged(seen.players[key], solo.players[key], "host after leave")
        join = connect(f"reconnect {attempt}")
        _, joined = settle(host, join, f"reconnect {attempt}", (first, ()))
        seen, later_joined = settle(host, join, f"neutral reconnect {attempt}", (first, ()))
        require(
            joined.players.keys() == later_joined.players.keys(),
            f"reconnect {attempt}: player identities changed at rest",
        )
        for player_key, player in joined.players.items():
            unchanged(player, later_joined.players[player_key], f"reconnect {attempt}")

    host.step_frame()
    join.step_frame(action=1)
    rejoined = ((2, 3, 1),)
    settle(host, join, "new wave after reconnect", (first + rejoined, rejoined))
    host.close()
    wait_reason(join, HOST_LEFT, "lost host", loss=loss)
    require(join.confirmed == rejoined, "unexpected wave while waiting for host loss")
    join.close()
    restarted = start("restarted host", executable, "host", port)
    wait_solo(restarted)
    join = connect("joiner after host restart")
    settle(restarted, join, "retry after host loss")
    join.close()
    restarted.close()


def wait_reason(peer, reason, phase, host=None, loss=0):
    expected = (f"failed {reason}", f"disconnected {reason}")
    last = None
    # Packet loss can drop the host's farewell. In that case the joiner
    # must still report a timeout and recover. Baseline requires HOST_LEFT.
    if reason == HOST_LEFT and loss:
        expected += (f"disconnected {TIMEOUT}",)
    for _ in steps(3500):
        if host is not None:
            host.step_frame()
        last = peer.step()
        if last in expected:
            print(f"{phase}: peer reported {last}")
            return
        require(
            last == "connecting" or (reason == HOST_LEFT and isinstance(last, Frame)),
            f"{phase}: expected reason {reason}, got {last!r}",
        )
        if not peer.paced:
            time.sleep(0.01)
    raise Failure(f"{phase}: no reason {reason}, last reply {last!r}")


def failures(start, executable, mismatch):
    with udp_socket() as reserved:
        port = reserved.getsockname()[1]
        busy = start("busy port", executable, "host", port, expect_ready=False)
        reply = busy.read()
        require(
            reply.startswith(f"error cannot host on UDP port {port}."),
            f"busy port: expected a bind error for port {port}, got {reply!r}",
        )
        print(f"busy port: {reply}")

    absent = start("unavailable host", executable, "join", port, 0, 0)
    wait_reason(absent, TIMEOUT, "unavailable host")
    absent.close()

    host = start("retry host", executable, "host", port)
    wait_solo(host)
    wrong = start("incompatible joiner", mismatch, "join", port, 0, 0)
    wait_reason(wrong, MISMATCH, "incompatible build", host)
    wrong.close()
    wait_solo(host)

    join = start("retry joiner", executable, "join", port, 0, 0)
    settle(host, join, "compatible retry on same port")
    join.close()
    host.close()


def run(label, scenario, *arguments):
    with ExitStack() as stack:
        peers = []

        def start(name, executable, *command, expect_ready=True):
            peer = Peer(stack, peers, name, executable, *command)
            if expect_ready:
                reply = peer.read()
                require(reply == "ready", f"{name}: expected ready, got {reply!r}")
            return peer

        try:
            scenario(start, *arguments)
        except (Failure, OSError, UnicodeError) as error:
            print(f"{label}: {error}", file=sys.stderr)
            for peer in peers:
                peer.close(check=False)
                peer.report()
            return False
    print(f"{label}: passed")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("peer", type=Path)
    parser.add_argument("mismatched_peer", type=Path)
    args = parser.parse_args()
    peer = args.peer.resolve()
    mismatch = args.mismatched_peer.resolve()
    return 0 if all((
        run("baseline", play, peer, 0, 0),
        run("100 ms latency and 10% loss", play, peer, 100, 10),
        run("failure and retry", failures, peer, mismatch),
    )) else 1


if __name__ == "__main__":
    sys.exit(main())
