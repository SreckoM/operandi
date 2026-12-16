#!/usr/bin/env python3
"""Inspect the generated nonzero-pivot fixture and classify a recorded MDD.

The fixture's LWS dialect is intentionally narrow. The checker reads the
actual LWO point order, pivot and keyed translations, independently of
Operandi's MDD and scene importers. No files are edited by this script.
"""
from argparse import ArgumentParser
from dataclasses import dataclass, replace
from itertools import combinations
from math import isfinite
from pathlib import Path
from struct import Struct, iter_unpack, pack, unpack_from
import sys
import unittest


METRE_TOLERANCE = 1e-5
SECOND_TOLERANCE = 1e-6
LWO_NAME = 'pivot-rest.lwo'
LWS_NAME = 'pivot-motion.lws'
HEADER = Struct('>ii')
POINT = Struct('>fff')

Vec3 = tuple[float, float, float]
Points = tuple[Vec3, ...]
Samples = tuple[Points, ...]


class ComparisonError(ValueError):
    """The inputs constrain the comparison, but do not support a result."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ComparisonError(message)


def add(left: Vec3, right: Vec3) -> Vec3:
    return tuple(a + b for a, b in zip(left, right, strict=True))


def difference(left: Vec3, right: Vec3) -> Vec3:
    return tuple(a - b for a, b in zip(left, right, strict=True))


def max_delta(left: Vec3, right: Vec3) -> float:
    return max(abs(value) for value in difference(left, right))


def unique_line(lines: list[str], field: str) -> str:
    values = [line[len(field) + 1:] for line in lines if line.startswith(field + ' ')]
    require(len(values) == 1, f'Fixture LWS must contain one {field} line')
    return values[0]


def read_lwo(path: Path) -> tuple[Vec3, Points]:
    data = path.read_bytes()
    require(len(data) >= 12 and data[:4] == b'FORM' and data[8:12] == b'LWO3',
            'Fixture object must be LWO3')
    require(unpack_from('>I', data, 4)[0] == len(data) - 8, 'Fixture LWO3 length mismatch')
    layers, point_chunks = [], []
    start = 12
    while start < len(data):
        require(start + 8 <= len(data), 'Truncated LWO3 chunk header')
        kind, length = unpack_from('>4sI', data, start)
        body = start + 8
        end = body + length
        start = end + (length % 2)
        require(start <= len(data), 'Truncated LWO3 chunk or padding')
        if kind == b'LAYR':
            require(length >= 18 and unpack_from('>H', data, body)[0] == 0,
                    'Expected fixture layer number zero')
            layers.append(POINT.unpack_from(data, body + 4))
        elif kind == b'PNTS':
            require(length % POINT.size == 0, 'Incomplete LWO3 position record')
            point_chunks.append(tuple(iter_unpack(POINT.format, data[body:end])))
    require(len(layers) == len(point_chunks) == 1, 'Expected a single fixture layer and point list')
    pivot, points = layers[0], point_chunks[0]
    require(len(points) >= 4 and all(isfinite(v) for p in (pivot, *points) for v in p),
            'Fixture LWO3 needs at least four finite points and a finite pivot')
    require(all(max_delta(a, b) > 2 * METRE_TOLERANCE for a, b in combinations(points, 2)),
            'Fixture points are too close to distinguish their order')
    return pivot, points


@dataclass(frozen=True)
class Shot:
    frames: tuple[int, ...]
    fps: float
    pivot: Vec3
    translations: tuple[Vec3, ...]

    def scene_seconds(self) -> tuple[float, ...]:
        return tuple(frame / self.fps for frame in self.frames)

    def clip_seconds(self) -> tuple[float, ...]:
        return tuple((frame - self.frames[0]) / self.fps for frame in self.frames)


def read_channels(lines: list[str], frames: tuple[int, ...], fps: float) -> tuple[Vec3, ...]:
    motion = iter(lines[lines.index('ObjectMotion') + 1:])
    require(next(motion, '') == 'NumChannels 9', 'Expected nine fixture motion channels')
    channels = []
    for channel in range(9):
        expected_frames = frames if channel < 3 else frames[:1]
        require(next(motion, '') == f'Channel {channel}' and next(motion, '') == '{ Envelope',
                f'Missing fixture channel {channel}')
        require(next(motion, '') == str(len(expected_frames)), f'Wrong key count in channel {channel}')
        values = []
        for frame in expected_frames:
            parts = next(motion, '').split()
            require(len(parts) == 10 and parts[0] == 'Key' and parts[3:] == ['3'] + ['0'] * 6,
                    f'Expected a linear fixture key in channel {channel}')
            value, seconds = map(float, parts[1:3])
            require(isfinite(value) and abs(seconds - frame / fps) <= SECOND_TOLERANCE,
                    f'Invalid fixture key or time in channel {channel}, frame {frame}')
            values.append(value)
        require(next(motion, '') == 'Behaviors 1 1' and next(motion, '') == '}',
                f'Unexpected fixture channel ending in channel {channel}')
        channels.append(tuple(values))
    require(channels[3:] == [(0.,)] * 3 + [(1.,)] * 3,
            'Fixture must use identity rotation and scale')
    return tuple(zip(*channels[:3], strict=True))


def read_shot(path: Path, object_path: Path) -> Shot:
    lines = [line.strip() for line in path.read_text(encoding='utf-8').splitlines() if line.strip()]
    require(lines[:2] == ['LWSC', '8'], 'Expected the generated LWSC 8 scene')
    layer, item, source = unique_line(lines, 'LoadObjectLayer').split(maxsplit=2)
    require(layer == '1' and item == '10000000' and Path(source.strip('"')).resolve() == object_path.resolve(),
            'The fixture LWS must load the companion LWO from this folder')
    require(lines.count('ObjectMotion') == 1 and
            not any(line.startswith(('ParentItem ', 'PivotRotation ', 'AddNullObject ')) for line in lines),
            'The generated shot must use one unparented translating object')
    fps = float(unique_line(lines, 'FramesPerSecond'))
    first = int(unique_line(lines, 'FirstFrame'))
    last = int(unique_line(lines, 'LastFrame'))
    require(isfinite(fps) and 0 < fps <= 120 and 1 <= first < last <= first + 24 and
            unique_line(lines, 'FrameStep') == '1' and
            int(unique_line(lines, 'PreviewFirstFrame')) == first and
            int(unique_line(lines, 'PreviewLastFrame')) == last and
            unique_line(lines, 'PreviewFrameStep') == '1', 'Invalid fixture full or preview frame range')
    pivot = tuple(map(float, unique_line(lines, 'PivotPosition').split()))
    require(len(pivot) == 3 and all(isfinite(v) for v in pivot), 'Invalid fixture scene pivot')
    frames = tuple(range(first, last + 1))
    return Shot(frames, fps, pivot, read_channels(lines, frames, fps))


@dataclass(frozen=True)
class Fixture:
    shot: Shot
    absolute: Points
    local: Points
    world: Samples

    def coordinates(self) -> dict[str, Samples]:
        count = len(self.shot.frames)
        return {'absolute LWO': (self.absolute,) * count,
                'pivot-relative': (self.local,) * count, 'world': self.world}

    def timestamps(self) -> dict[str, tuple[float, ...]]:
        return {'scene seconds': self.shot.scene_seconds(),
                'clip-relative seconds': self.shot.clip_seconds()}


def read_fixture(folder: Path) -> Fixture:
    path = folder / LWO_NAME
    pivot, absolute = read_lwo(path)
    shot = read_shot(folder / LWS_NAME, path)
    require(pivot == shot.pivot, 'Fixture LWO layer pivot and explicit LWS pivot must agree')
    local = tuple(difference(point, pivot) for point in absolute)
    world = tuple(tuple(add(point, offset) for point in local) for offset in shot.translations)
    return Fixture(shot, absolute, local, world)


def expected_size(fixture: Fixture) -> int:
    return HEADER.size + len(fixture.shot.frames) * (4 + POINT.size * len(fixture.absolute))


def parse_recording(data: bytes, fixture: Fixture) -> tuple[tuple[float, ...], Samples]:
    require(len(data) >= HEADER.size, 'Truncated MDD header')
    frames, points = HEADER.unpack_from(data)
    require((frames, points) == (len(fixture.shot.frames), len(fixture.absolute)),
            f'MDD has {frames} samples and {points} points. Expected '
            f'{len(fixture.shot.frames)} samples and {len(fixture.absolute)} points in the fixture range')
    require(len(data) == expected_size(fixture), 'MDD byte length does not match the declared dimensions')
    seconds = unpack_from(f'>{frames}f', data, HEADER.size)
    require(all(isfinite(t) for t in seconds) and all(a < b for a, b in zip(seconds, seconds[1:])),
            'MDD times must be finite and strictly increasing')
    positions = tuple(iter_unpack(POINT.format, data[HEADER.size + 4 * frames:]))
    require(all(isfinite(v) for p in positions for v in p), 'MDD contains a nonfinite point coordinate')
    return seconds, tuple(positions[i:i + points] for i in range(0, len(positions), points))


def coordinate_error(actual: Samples, expected: Samples) -> float:
    return max(max_delta(p, q) for a, b in zip(actual, expected, strict=True)
               for p, q in zip(a, b, strict=True))


def permutation(actual: Points, expected: Points) -> tuple[int, ...] | None:
    order = []
    for point in actual:
        matches = [i for i, ref in enumerate(expected) if max_delta(point, ref) <= METRE_TOLERANCE]
        if len(matches) != 1:
            return None
        order.append(matches[0])
    if len(set(order)) != len(order):
        return None
    return tuple(order)


def reordered_note(actual: Samples, hypotheses: dict[str, Samples], frames: tuple[int, ...]) -> str:
    details = []
    for name, expected in hypotheses.items():
        orders = tuple(permutation(a, b) for a, b in zip(actual, expected, strict=True))
        if all(order is not None for order in orders):
            identity = tuple(range(len(actual[0])))
            for frame, order in zip(frames, orders, strict=True):
                if order != identity:
                    details.append(f'{name} point order differs at scene frame {frame} '
                                   f'(zero-based MDD indices map to LWO indices {order})')
                    break
    return ' | '.join(details)


def describe_errors(errors: dict[str, float], suffix: str) -> str:
    return ', '.join(f'{name} {error:.6g} {suffix}' for name, error in errors.items())


@dataclass(frozen=True)
class Comparison:
    coordinates: str
    timestamps: str
    seconds: tuple[float, ...]
    max_coordinate_error: float
    max_time_error: float
    coordinate_errors: dict[str, float]


def classify(fixture: Fixture, data: bytes) -> Comparison:
    seconds, positions = parse_recording(data, fixture)
    time_errors = {name: max(abs(a - b) for a, b in zip(seconds, expected, strict=True))
                   for name, expected in fixture.timestamps().items()}
    clocks = [name for name, error in time_errors.items() if error <= SECOND_TOLERANCE]
    require(len(clocks) == 1, f'{"Ambiguous" if clocks else "Mismatched"} timestamps {seconds}. '
            f'Maximum errors: {describe_errors(time_errors, "s")}')
    hypotheses = fixture.coordinates()
    errors = {name: coordinate_error(positions, expected) for name, expected in hypotheses.items()}
    spaces = [name for name, error in errors.items() if error <= METRE_TOLERANCE]
    if not spaces:
        reordered = reordered_note(positions, hypotheses, fixture.shot.frames)
        lead = reordered or 'Mismatched positions: no hypothesis fits all recorded points in order'
        raise ComparisonError(f'{lead}. Maximum component errors: {describe_errors(errors, "m")}')
    require(len(spaces) == 1, f'Ambiguous coordinates: {", ".join(spaces)} all match '
            f'within {METRE_TOLERANCE:g} m')
    return Comparison(spaces[0], clocks[0], seconds, errors[spaces[0]], time_errors[clocks[0]], errors)


def inspect(fixture: Fixture) -> None:
    first, last = fixture.shot.frames[0], fixture.shot.frames[-1]
    print(f'Fixture frames {first} through {last} at {fixture.shot.fps:g} fps')
    print(f'LWO and LWS pivot {fixture.shot.pivot} m')
    for frame, translation in zip(fixture.shot.frames, fixture.shot.translations, strict=True):
        print(f'  Frame {frame} item translation {translation} m')
    print('Point | absolute LWO | pivot-relative | world first frame | world last frame (metres)')
    for index, row in enumerate(zip(fixture.absolute, fixture.local, fixture.world[0], fixture.world[-1], strict=True)):
        print(f'{index} | ' + ' | '.join(str(point) for point in row))
    for name, times in fixture.timestamps().items():
        print(f'{name}: ' + ', '.join(f'{t:.9g}' for t in times))


def encode_simulation(seconds: tuple[float, ...], samples: Samples) -> bytes:
    """Independent in-memory test data. This never writes a Layout recording."""
    return (pack('>ii', len(seconds), len(samples[0])) + pack(f'>{len(seconds)}f', *seconds) +
            b''.join(pack('>fff', *point) for frame in samples for point in frame))


def self_test(fixture: Fixture) -> bool:
    class KnownRecordingTests(unittest.TestCase):
        def test_measured_fixture_endpoints(self):
            self.assertEqual(fixture.absolute[0], (0.625, -2.25, 0.875))
            self.assertEqual(fixture.local[0], (-0.625, 0.25, 0.125))
            self.assertEqual(fixture.world[0][0], (4.125, 1.75, -3.125))
            self.assertEqual(fixture.world[-1][0], (5.125, 1.25, -1.625))
            self.assertEqual(fixture.world[2][1], (6.25, 0.875, -1.875))

        def test_all_spaces_and_clocks(self):
            for space, samples in fixture.coordinates().items():
                for clock, seconds in fixture.timestamps().items():
                    with self.subTest(space=space, clock=clock):
                        report = classify(fixture, encode_simulation(seconds, samples))
                        self.assertEqual((report.coordinates, report.timestamps), (space, clock))
                        self.assertEqual(report.max_coordinate_error, 0.)

        def test_reordered_even_on_only_the_last_frame(self):
            samples = list(fixture.world)
            samples[-1] = (samples[-1][1], samples[-1][0], *samples[-1][2:])
            with self.assertRaisesRegex(ComparisonError, 'world point order differs at scene frame 7'):
                classify(fixture, encode_simulation(fixture.shot.scene_seconds(), tuple(samples)))

        def test_constant_wrong_permutation(self):
            samples = tuple(tuple(reversed(fixture.local)) for _ in fixture.shot.frames)
            with self.assertRaisesRegex(ComparisonError, 'pivot-relative point order differs at scene frame 3'):
                classify(fixture, encode_simulation(fixture.shot.clip_seconds(), samples))

        def test_no_coherent_coordinate_space(self):
            samples = (*fixture.world[:-1], fixture.local)
            with self.assertRaisesRegex(ComparisonError, 'Mismatched positions'):
                classify(fixture, encode_simulation(fixture.shot.scene_seconds(), samples))

        def test_ambiguous_spaces(self):
            ambiguous = replace(fixture, local=fixture.absolute)
            with self.assertRaisesRegex(ComparisonError, 'Ambiguous coordinates'):
                classify(ambiguous, encode_simulation(ambiguous.shot.scene_seconds(), (ambiguous.absolute,) * len(ambiguous.shot.frames)))

        def test_ambiguous_clocks(self):
            beginning_at_zero = replace(fixture.shot, frames=tuple(range(len(fixture.shot.frames))))
            ambiguous = replace(fixture, shot=beginning_at_zero)
            with self.assertRaisesRegex(ComparisonError, 'Ambiguous timestamps'):
                classify(ambiguous, encode_simulation(beginning_at_zero.scene_seconds(), fixture.world))

        def test_invalid_times_and_dimensions(self):
            seconds = fixture.shot.scene_seconds()
            invalid = [
                ('Mismatched timestamps', encode_simulation(tuple(t + 0.01 for t in seconds), fixture.world)),
                ('strictly increasing', encode_simulation((seconds[0],) + seconds[:-1], fixture.world)),
                ('byte length', encode_simulation(seconds, fixture.world) + b'\x00'),
                ('nonfinite point', encode_simulation(seconds, fixture.world)[:-4] + pack('>f', float('nan'))),
                ('Truncated MDD header', b'\x00'),
                ('Expected .* in the fixture range', encode_simulation(seconds[:-1], fixture.world[:-1])),
            ]
            for message, data in invalid:
                with self.subTest(message=message), self.assertRaisesRegex(ComparisonError, message):
                    classify(fixture, data)

    suite = unittest.defaultTestLoader.loadTestsFromTestCase(KnownRecordingTests)
    return unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()


def main() -> int:
    parser = ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('inspect', help='measure the generated fixture file inputs').add_argument('fixture', type=Path)
    commands.add_parser('self-test', help='simulate the recording hypotheses in memory').add_argument('fixture', type=Path)
    compare = commands.add_parser('compare', help='classify a Layout recording')
    compare.add_argument('fixture', type=Path)
    compare.add_argument('recording', type=Path)
    args = parser.parse_args()
    try:
        fixture = read_fixture(args.fixture)
        if args.command == 'inspect':
            inspect(fixture)
        elif args.command == 'self-test':
            return int(not self_test(fixture))
        else:
            with args.recording.open('rb') as stream:
                measured = classify(fixture, stream.read(expected_size(fixture) + 1))
            print(f'PASS {measured.coordinates} coordinates, {measured.timestamps}')
            print(f'{len(measured.seconds)} samples × {len(fixture.absolute)} points in LWO point order')
            print('Recorded seconds: ' + ', '.join(f'{t:.9g}' for t in measured.seconds))
            print(f'Maximum matching errors: {measured.max_coordinate_error:.6g} m, {measured.max_time_error:.6g} s')
            print('All coordinate hypotheses: ' + describe_errors(measured.coordinate_errors, 'm'))
    except (ValueError, OSError) as error:
        print(f'FAIL {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
