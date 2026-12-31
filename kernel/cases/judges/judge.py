# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes and checks the cases that OpenCascade and OpenSCAD have judged. See the README beside this file.

    python judge.py write cut            all cases of ops/cut.py into ../judged/cut.txt
    python judge.py write cut hole edge  only these cases are computed again
    python judge.py check cut            computes them again and compares them with the file; without a name all files
    python judge.py try cut hole         asks the judges and writes nothing
    python judge.py ours cut FOLDER      measures how far the points that our tests wrote lie from OpenCascade's shape
    python judge.py crossings cut        looks for faces that go through each other, in all cases or in those that are named
"""
import datetime
import math
import os
import struct
import subprocess
import sys
import traceback
import types

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE]
sys.modules['judge'] = sys.modules[__name__]        # `from judge import Case` in a file of ops/ means this very file

try:
    import OCP  # noqa: F401
except ImportError:
    # Any Python will do to start this: the right one is known.
    PYTHON = os.environ.get('JUDGES_PYTHON') or os.path.expanduser('~/judges/bin/python')
    if __name__ == '__main__' and os.path.exists(PYTHON) and not os.path.samefile(sys.executable, PYTHON):
        raise SystemExit(subprocess.call([PYTHON, os.path.abspath(__file__), *sys.argv[1:]]))

import numpy as np

import occt
import openscad

JUDGED = os.path.join(os.path.dirname(HERE), 'judged')
# How far two answers may lie apart: parts of the value itself for sizes, millimetres for places.
PARTS = {'volume': 1e-5, 'area': 1e-5, 'length': 1e-5, 'inertia': 1e-5}
PLACES = {'centre': 1e-3, 'box': 1e-3, 'points': 2e-3}
OTHER = 1e-5                # of a number that a case names itself, at least 1e-6
WEAK = 100                  # a limit of OpenSCAD's error that is so many times wider than allowed judges nothing
COUNTS = ('bodies', 'cavities', 'faces', 'edges')


class Case:
    """One case of an operation. `occt` and `formula` are functions of the parameters. `scad` is a text, or a function
    that returns it, where writing it needs something that is not on every computer, such as a font."""

    def __init__(self, name, why, given, occt=None, scad=None, *, no_scad=None, no_occt=None, formula=None,
                 fn=(48, 96, 192), exact=False, scad_is=None, refused=False, wider=None, wider_why=None, pieces=None):
        def wrong(text):
            raise ValueError('case %s: %s' % (name, text))
        if not name.replace('_', '').isalnum() or name != name.lower():
            wrong('a name is made of small letters, digits and _')
        if not why.strip():
            wrong('say in one sentence what it is and what usually goes wrong with it')
        if (occt is None) == (no_occt is None):
            wrong('give `occt`, or `no_occt` with the reason')
        if (scad is None) == (no_scad is None) and not refused:
            wrong('give `scad`, or `no_scad` with the reason')
        if bool(wider) != bool(wider_why):
            wrong('`wider` needs `wider_why`')
        if occt is None and scad is None:
            wrong('no judge is left')
        for key, value in given.items():
            if not key.isidentifier() or key.startswith('_'):
                wrong('the parameter %r is no name' % key)
            rows(value)
        self.name, self.why, self.given, self.occt, self.scad = name, ' '.join(why.split()), given, occt, scad
        self.no_scad, self.no_occt, self.formula, self.fn, self.exact = no_scad, no_occt, formula, fn, exact
        self.scad_is, self.refused, self.wider, self.wider_why = scad_is, refused, wider or {}, wider_why
        self.pieces = pieces


def rows(value):
    """A parameter as lines of words: one for a number, a text or a list, several for a list of lists."""
    if isinstance(value, (list, tuple)) and value and isinstance(value[0], (list, tuple)):
        return [rows(v)[0] for v in value]
    words = [repr(v) if isinstance(v, float) else str(int(v)) if isinstance(v, bool) else str(v)
             for v in (value if isinstance(value, (list, tuple)) else [value])]
    if any(not w or w.split() != [w] for w in words):
        raise ValueError('a parameter is a number, a word without blanks, a list of them, or a list of such lists')
    return [words]


class Disagree(Exception):
    pass


ABSENT = 'NOT RUN: '        # begins the reason of a judge that is not on this computer


def allowed(name, value, wider=()):
    """How far another answer may lie from this one."""
    if name in wider:
        return wider[name] * (float(abs(value).max()) if name in PARTS else 1.0)
    if name in PLACES:
        return PLACES[name]
    if name in PARTS:
        return PARTS[name] * float(abs(value).max())
    return max(OTHER * float(abs(value).max()), 1e-6)


def load(name):
    """The sentence about an operation and its cases."""
    path = os.path.join(HERE, 'ops', name + '.py')
    if not os.path.exists(path):
        raise SystemExit('there is no %s' % path)
    module = types.ModuleType('ops_' + name)
    module.__file__ = path
    with open(path, encoding='utf-8') as f:
        exec(compile(f.read(), path, 'exec'), module.__dict__)
    names = [c.name for c in module.CASES]
    if len(set(names)) < len(names):
        raise SystemExit('%s: two cases have the same name' % path)
    if not module.__doc__:
        raise SystemExit('%s: the first line is a sentence about the operation' % path)
    return module.__doc__.strip().splitlines()[0], module.CASES


def font(path):
    """Where a font is on this computer: at its place, or under its name in the folder that FONTS names."""
    here = os.path.join(os.environ.get('FONTS') or '.', os.path.basename(path))
    for place in (path, here):
        if os.path.isfile(place):
            return place.replace('\\', '/')
    raise FileNotFoundError('the font %s is not on this computer; FONTS can name a folder with it' % path)


def version(path):
    """The version that a font file gives itself, such as `Version 2.1.5`: entry 5 of its table `name`, first the one
    for Windows, which has two bytes for a letter. None for a file that is no font. `judged.rs` reads it in the same
    way."""
    with open(path, 'rb') as f:
        data = f.read()
    try:
        return ' '.join(fifth_name(data).split())
    except (struct.error, KeyError, ValueError):
        return None


def fifth_name(data):
    """Entry 5 of the table `name` in the bytes of a font."""
    start = struct.unpack_from('>I', data, 12)[0] if data[:4] == b'ttcf' else 0     # of a collection the first font
    count = struct.unpack_from('>H', data, start + 4)[0]
    tables = dict(struct.unpack_from('>4s4xI', data, start + 12 + 16 * i) for i in range(count))
    table = tables[b'name']
    count, store = struct.unpack_from('>2H', data, table + 2)
    entries = [struct.unpack_from('>6H', data, table + 6 + 12 * i) for i in range(count)]
    system, _, _, _, size, at = min((e for e in entries if e[3] == 5), key=lambda e: e[0] != 3)
    return data[table + store + at:][:size].decode('utf-16-be' if system == 3 else 'latin-1')


def no_font(case, old):
    """Why a case cannot be checked here: its font is not on this computer, or in another version than the file names.
    Letters, widths and lines differ between versions, so both a difference and its absence would mean nothing."""
    if 'font' not in case.given:
        return None
    try:
        here = version(font(case.given['font']))
    except FileNotFoundError as error:
        return ABSENT + str(error)
    made = named(old)
    if made and made != here:
        return ABSENT + 'the judges had %s of the font %s, here is %s' % (made, case.given['font'], here)
    return None


def named(old):
    """The version of the font that the lines of a case name."""
    return next((line[5:] for line in old or () if line.startswith('font ')), None)


def text(numbers):
    return ' '.join(repr(float(x)) for x in np.atleast_1d(numbers))


class Judged:
    """What the judges say about one case, and whether they agree."""

    def __init__(self, case):
        self.case, self.values, self.counts, self.points, self.faces = case, {}, {}, [], []
        self.kind, self.how, self.shape, self.flat = 'numbers', None, None, False
        self.no_occt = case.no_occt or (occt.MISSING and ABSENT + occt.MISSING)
        self.no_scad = case.no_scad or (openscad.missing() and ABSENT + openscad.missing())
        if self.no_occt and (case.refused or self.no_scad):
            raise Disagree('no judge is left: %s; %s' % (self.no_occt, self.no_scad or 'only it can refuse'))
        if case.refused:
            self.refusal()
            return
        if not self.no_occt:
            self.opencascade()
        if case.scad and not self.no_scad:
            self.openscad()
        if case.formula:
            found = {k: v for k, v in case.formula(types.SimpleNamespace(**case.given)).items()}
            self.counts['formula'] = {k: found.pop(k) for k in COUNTS if k in found}
            self.values['formula'] = {k: (np.atleast_1d(np.array(v, dtype=float)), 0.0) for k, v in found.items()}
        self.agree()

    def refusal(self):
        case, self.kind = self.case, 'refused'
        try:
            shape = case.occt(types.SimpleNamespace(**case.given))
            occt.check(shape, deep=True)
        except (occt.Refused, occt.Standard_Failure) as error:
            self.how = ' '.join(str(error).split()) or type(error).__name__
            return
        raise Disagree('OpenCascade does not refuse it')

    def opencascade(self):
        case = self.case
        shape = case.occt(types.SimpleNamespace(**case.given))
        if isinstance(shape, dict):
            found, self.counts['opencascade'] = shape, {}
        else:
            occt.check(shape, deep=bool(self.no_scad))
            found = occt.measure(shape)
            self.shape, self.kind = shape, found.pop('kind')
            self.counts['opencascade'] = {k: found.pop(k) for k in COUNTS if k in found}
            found.pop('sharp', None)
            if self.kind in ('solid', 'sheet'):
                self.points, self.faces = occt.points(shape), occt.each_face(shape)
                self.flat = occt.is_flat(shape)
            if case.pieces:
                self.faces = []
                self.counts['opencascade'] = {k: self.counts['opencascade'][k] for k in ('bodies', 'cavities')}
        self.values['opencascade'] = {k: (np.atleast_1d(np.array(v, dtype=float)), 0.0) for k, v in found.items()}

    def openscad(self):
        case = self.case
        code = case.scad() if callable(case.scad) else case.scad
        flat = self.flat or self.kind == 'nothing'
        answer = None if flat else openscad.extrapolated(code, case.given, case.scad_is, case.fn, case.exact)
        if flat or answer == openscad.FLAT:
            flat, answer = True, openscad.measured(code, case.given, case.scad_is)
        if answer is None:
            if self.no_occt:
                self.kind = 'nothing'
            if self.kind != 'nothing':
                raise Disagree('OpenSCAD gives nothing at all')
            self.how, self.values['openscad'], self.counts['openscad'] = 'exact', {}, {}
            return
        if self.kind == 'nothing':
            raise Disagree('OpenCascade gives nothing at all, OpenSCAD a body')
        self.values['openscad'], counts, meshes, self.how = answer
        self.counts['openscad'] = {} if case.scad_is else {k: counts[k] for k in COUNTS if k in counts}
        if self.no_occt:
            self.kind = 'numbers' if case.scad_is else 'solid'
        elif self.points and not case.scad_is:
            apart = [max(m.distance(p) for p, _n in self.points) for m in meshes[-2:]]
            if flat and apart[-1] > 1e-5:
                raise Disagree('a point of OpenCascade lies %.6f mm beside OpenSCAD\'s body' % apart[-1])
            if not flat and apart[-1] > max(2e-3, apart[0] / 2.5):
                raise Disagree('OpenSCAD\'s facets do not come nearer to OpenCascade\'s points: %.5f mm, then %.5f mm'
                               % tuple(apart))
            self.values['openscad']['points'] = np.array([apart[-1]]), apart[-1]

    def agree(self):
        """Every judge against the first one."""
        judges = list(self.values)
        first, said = judges[0], []
        for other in judges[1:]:
            for name, (value, limit) in self.values[other].items():
                if name not in self.values[first]:
                    if name != 'points':
                        said.append('%s knows %s, %s does not' % (other, name, first))
                    continue
                base = self.values[first][name][0]
                most = allowed(name, base, self.case.wider)
                if limit > WEAK * most:
                    said.append('%s of %s is too rough: +- %.3g where %.3g is allowed; choose larger `fn`'
                                % (name, other, limit, most))
                elif value.shape != base.shape or float(abs(value - base).max()) > max(most, limit):
                    said.append('%s: %s says %s, %s says %s (+- %.3g)' % (name, first, text(base), other, text(value),
                                                                        limit))
            for name, count in self.counts[other].items():
                # OpenSCAD alone knows no faces and edges of a round body. Of `pieces` only the formula does.
                if self.case.pieces and name in ('faces', 'edges'):
                    continue
                if self.counts[first].get(name, None if first == 'opencascade' else count) != count:
                    said.append('%s: %s says %s, %s says %s' % (name, first, self.counts[first].get(name), other,
                                                                count))
        if said:
            raise Disagree('; '.join(said))

    def lines(self):
        case = self.case
        yield 'case ' + case.name
        yield 'why ' + case.why
        for key, value in case.given.items():
            for row in rows(value):
                yield 'param %s %s' % (key, ' '.join(row))
        made = 'font' in case.given and version(font(case.given['font']))
        if made:
            yield 'font ' + made
        yield 'kind ' + self.kind
        if self.kind == 'refused':
            yield 'refused ' + self.how
        for judge, reason in (('opencascade', self.no_occt), ('openscad', self.no_scad)):
            if reason:
                yield 'cannot %s %s' % (judge, reason)
        if self.how and self.kind != 'refused':
            yield 'how openscad ' + self.how
        for name, most in case.wider.items():
            yield 'wider %s %r %s' % (name, most, case.wider_why)
        for judge, found in self.values.items():
            for name, (value, limit) in found.items():
                yield 'value %s %s %.3g %s' % (judge, name, limit, text(value))
            for name, count in self.counts[judge].items():
                yield 'count %s %s %d' % (judge, name, count)
        for f in self.faces:
            yield 'face %.9g %.7f %.7f %.7f' % tuple(f)
        for p, n in self.points:
            yield 'p %.7f %.7f %.7f %.5f %.5f %.5f' % (*p, *n)
        yield 'end'

    def summary(self):
        found = ['%s %s' % (k, '%.9g' % v[0][0] if len(v[0]) == 1 else '')
                 for k, v in next(iter(self.values.values()), {}).items() if k in ('volume', 'area') or len(v[0]) == 1]
        limit = max((lim / allowed(k, v) for k, (v, lim) in self.values.get('openscad', {}).items() if k != 'points'),
                    default=0)
        absent = [r for r in (self.no_occt, self.no_scad) if r and r.startswith(ABSENT)]
        return '; '.join([', '.join(found) or self.kind, ' and '.join(self.values) or self.how,
                          *(['OpenSCAD\'s limit is %.2g of what is allowed' % limit] if limit else []),
                          '%d points' % len(self.points), *absent])


def read(name):
    """The file of an operation: its head and the lines of each case."""
    path, head, cases = os.path.join(JUDGED, name + '.txt'), [], {}
    if not os.path.exists(path):
        return head, cases
    here = head
    with open(path, encoding='utf-8') as f:
        for line in f.read().splitlines():
            if line.startswith('case '):
                here = cases[line[5:]] = []
            here.append(line)
            if line == 'end':
                here = head
    return head, cases


def judge(case):
    try:
        return Judged(case), None
    except (Disagree, occt.Refused, openscad.Refused) as error:
        return None, str(error)
    except Exception as error:      # one wrong line in a case leaves the others alone
        at = traceback.extract_tb(error.__traceback__)[-1]
        return None, '%s: %s (%s, line %d)' % (type(error).__name__, error, os.path.basename(at.filename), at.lineno)


def write(name, only, keep=True):
    about, cases = load(name)
    _head, old = read(name)
    new, wrong = {}, 0
    unknown = set(only) - {c.name for c in cases}
    if unknown:
        raise SystemExit('ops/%s.py has no case %s' % (name, ', '.join(sorted(unknown))))
    for case in cases:
        if only and case.name not in only:
            if case.name in old:
                new[case.name] = old[case.name]
            continue
        answer, error = judge(case)
        print('%-24s %s' % (case.name, answer.summary() if answer else 'NOT WRITTEN: ' + error), flush=True)
        # What both have judged is not replaced by the word of one.
        if case.name in old and ABSENT in (error or answer.summary()) and compare(case, answer, old[case.name]) is None:
            print('%-24s stays as it is in the file' % '')
            new[case.name] = old[case.name]
            continue
        if answer:
            new[case.name] = list(answer.lines())
        wrong += answer is None
    if not keep:
        return wrong
    head = ['# Written by judges/judge.py on %s. Do not change it by hand.' % datetime.date.today().isoformat(),
            'operation ' + name, 'about ' + about, 'judge opencascade ' + ('-' if occt.MISSING else occt.version()),
            'judge openscad ' + ('-' if openscad.missing() else openscad.version())]
    os.makedirs(JUDGED, exist_ok=True)
    with open(os.path.join(JUDGED, name + '.txt'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(head + [line for c in new.values() for line in c]) + '\n')
    print('%s: %d of %d cases written' % (name, len(new), len(cases)))
    return wrong


def numbers(lines):
    found = {}
    for line in lines:
        words = line.split()
        if words[0] == 'value':
            found[tuple(words[1:3])] = np.array(list(map(float, words[4:]))), float(words[3])
        elif words[0] == 'count':
            found[tuple(words[1:3])] = np.array([float(words[3])]), 0.0
    return found


def check(name):
    try:
        _about, cases = load(name)
    except FileNotFoundError as error:      # the cases themselves are made of what a font says
        print('%-24s %s%s' % (name, ABSENT, error), flush=True)
        return 0
    _head, old = read(name)
    wrong = 0
    for case in cases:
        absent = no_font(case, old.get(case.name))
        if absent:
            print('%-24s %s' % (case.name, absent), flush=True)
            continue
        answer, said = judge(case)
        if answer:
            said = compare(case, answer, old.get(case.name))
        if not said and any(x.startswith('font ') for x in answer.lines()) and not named(old[case.name]):
            said = 'the file does not name the version of its font; write the case again'
        print('%-24s %s' % (case.name, 'DIFFERS: ' + said if said else answer.summary()), flush=True)
        wrong += bool(said)
    for extra in set(old) - {c.name for c in cases}:
        print('%-24s DIFFERS: it is in the file, but not in ops/%s.py' % (extra, name))
        wrong += 1
    return wrong


def same_text(old, new):
    """Whether two lists of lines say the same. Their numbers may differ in the last digits: the sine of one angle is not
    the same on every computer, and numbers that come out of a system of equations were 6e-13 of their size apart on two.
    What ought to be 0 beside large numbers, as a moment between two axes, is noise of the size of those large ones."""
    def number(word):
        try:
            return float(word)
        except ValueError:
            return None

    def same(a, b):
        if len(a) != len(b):
            return False
        pairs = [(x, y, number(x), number(y)) for x, y in zip(a, b)]
        largest = max((abs(x) for *_, x, y in pairs if x is not None and math.isfinite(x)), default=0)
        noise = max(1e-12, 1e-14 * largest)
        return all(a == b or None not in (x, y) and math.isclose(x, y, rel_tol=1e-11, abs_tol=noise)
                   for a, b, x, y in pairs)
    return len(old) == len(new) and all(same(a.split(), b.split()) for a, b in zip(old, new))


def compare(case, answer, old):
    """What is different in the file, as a text, or None. What only one side has judged is left out."""
    if old is None:
        return 'it is not in the file'
    if answer is None:
        return None
    fresh = list(answer.lines())

    def given(lines):
        return [x for x in lines if x.split()[0] in ('why', 'param', 'wider')]
    if not same_text(given(old), given(fresh)):
        return 'its description in the file is an older one'
    a, b = numbers(old), numbers(fresh)
    absent = {x.split()[1] for x in old + fresh if x.startswith('cannot ') and ABSENT in x}
    a, b = ({k: v for k, v in x.items() if k[0] not in absent and k[1] != 'points'} for x in (a, b))
    if set(a) != set(b):
        return 'other quantities: %s' % sorted(set(a) ^ set(b))
    for key, (value, limit) in a.items():
        other, most = b[key]
        if float(abs(value - other).max()) > max(limit, most, allowed(key[1], value, case.wider)):
            return '%s %s: %s in the file, now %s' % (*key, text(value), text(other))
    spots = [list(map(float, x.split()[1:4])) for x in old if x.startswith('p ')]
    if spots and answer.shape is not None:
        most = max(occt.distances(answer.shape, spots))
        # Where OpenCascade lies beside the right body, it does so elsewhere on another computer
        if most > max(1e-5, case.wider.get('points', 0.0)):
            return 'a point of the file lies %.6f mm beside the shape' % most
    return None


def ours(name, folder):
    """The other way round: points of our surface against OpenCascade's shape."""
    if occt.MISSING:
        raise SystemExit(ABSENT + occt.MISSING)
    _about, cases = load(name)
    wrong = 0
    for case in cases:
        path = os.path.join(folder, '%s.%s.txt' % (name, case.name))
        if case.refused or not case.occt or not os.path.exists(path):
            print('%-24s NOT RUN: %s' % (case.name, 'no points of ours' if case.occt else case.no_occt))
            continue
        shape = case.occt(types.SimpleNamespace(**case.given))
        if isinstance(shape, dict):
            print('%-24s has no surface, only numbers' % case.name)
            continue
        with open(path, encoding='utf-8') as f:
            points = [[float(x) for x in line.split()] for line in f]
        theirs = bool(occt.faces(shape) or occt.edges(shape))
        if not (points and theirs):
            fine = not points and not theirs
            print('%-24s %s' % (case.name, 'nothing on both sides: passes' if fine else
                                'only %s has a surface: DIFFERS' % ('OpenCascade' if theirs else 'our side')))
            wrong += not fine
            continue
        most = max(occt.distances(shape, points))
        fine = most <= case.wider.get('points', PLACES['points'])
        print('%-24s our points lie up to %.3g mm beside OpenCascade: %s' % (case.name, most,
                                                                           'passes' if fine else 'DIFFERS'))
        wrong += not fine
    return wrong


def crossings(name, only):
    """Faces of OpenCascade's shape that go through each other. The judges build a case the way we do, so all three can agree
    on a body whose skins cross: volume, area and points are the same. This looks at the shape alone. What it names is to be
    looked at, not wrong at once: loose faces share their borders, and a face that is closed in itself can be named too."""
    if occt.MISSING:
        raise SystemExit(ABSENT + occt.MISSING)
    wrong = 0
    for case in load(name)[1]:
        if case.refused or not case.occt or only and case.name not in only:
            continue
        try:
            shape = case.occt(types.SimpleNamespace(**case.given))
            if isinstance(shape, dict):
                continue
            occt.check(shape, deep=True)
            said = 'nothing crosses'
        except (occt.Refused, ValueError, FileNotFoundError) as error:
            said = 'LOOK: %s' % error if isinstance(error, occt.Refused) else 'NOT RUN: %s' % error
        print('%-24s %s' % (case.name, said), flush=True)
        wrong += said.startswith('LOOK')
    return wrong


def main(words):
    everything = sorted(f[:-3] for f in os.listdir(os.path.join(HERE, 'ops')) if f.endswith('.py'))
    if len(words) >= 2 and words[0] in ('write', 'try'):
        wrong = write(words[1], words[2:], words[0] == 'write')
    elif words and words[0] == 'check':
        wrong = sum([check(name) for name in words[1:] or everything])
    elif len(words) == 3 and words[0] == 'ours':
        wrong = ours(*words[1:])
    elif len(words) >= 2 and words[0] == 'crossings':
        wrong = crossings(words[1], words[2:])
    else:
        raise SystemExit(__doc__)
    if wrong:
        raise SystemExit('%d case(s) without agreement' % wrong)


if __name__ == '__main__':
    main(sys.argv[1:])
