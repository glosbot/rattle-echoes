# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Trials by chance: what our kernel gave for thousands of them, against one judge at a time."""
# Nothing to do without the variable TRIALS. It names the file that our test wrote:
#
#   TRIALS_THREADS=4 TRIALS_OUT=/tmp/trials.txt cargo test --release -p body --test trials written -- --ignored
#   TRIALS=/tmp/trials.txt TRIALS_JUDGE=opencascade python3 judge.py try boolean-trials-many
#   TRIALS=/tmp/trials.txt TRIALS_JUDGE=openscad TRIALS_PART=0/4 python3 judge.py try boolean-trials-many
#
# TRIALS_PART=0/4 takes every fourth trial from the first one on, so that four of these can run beside each other.
# Our numbers stand where a formula stands beside OpenCascade, and in OpenCascade's place beside OpenSCAD, whose facets
# bring a limit of their own.
import os

from judge import Case, load
from occt import compound

HELP = load('boolean-trials')[1][0].occt.__globals__     # its helpers
COUNTED = ('bodies', 'cavities')


def read(path):
    """The name, the solids and the results of each trial."""
    found = []
    with open(path, encoding='utf-8') as lines:
        for line in lines:
            word, _, rest = line.strip().partition(' ')
            if word == 'trial':
                found.append((rest, [], {}))
            elif word == 'solid':
                kind, *numbers = rest.split()
                found[-1][1].append((kind, list(map(float, numbers))))
            elif word == 'result':
                work, _, rest = rest.partition(' ')
                found[-1][2][work] = {}
                here = found[-1][2][work]
            elif word == 'value':
                name, *numbers = rest.split()
                here[name] = list(map(float, numbers))
    return found


def cases():
    path, judge = os.environ.get('TRIALS'), os.environ.get('TRIALS_JUDGE', 'opencascade')
    if not path:
        return
    part, parts = map(int, os.environ.get('TRIALS_PART', '0/1').split('/'))
    for name, solids, results in read(path)[part::parts]:
        for work, ours in results.items():
            given = HELP['given'](work, solids)
            if judge == 'opencascade':
                def formula(_p, ours=ours):
                    return {k: int(v[0]) if k in COUNTED else v for k, v in ours.items()
                            if k not in ('faces', 'edges', 'inertia')}
                yield Case('%s_%s' % (name, work), 'by chance', given, occt=HELP['built'], formula=formula,
                           no_scad='asked alone')
            else:
                names = ('volume', 'area', 'centre', 'box', 'bodies', 'cavities')
                numbers = {k: ours[k] for k in names if k in ours}
                yield Case('%s_%s' % (name, work), 'by chance', given,
                           occt=lambda _p, numbers=numbers: numbers or compound([]),
                           scad=HELP['text'](work, solids),
                           scad_is=(lambda m, names=names: {k: getattr(m, k) for k in names}) if numbers else None)


CASES = list(cases())
