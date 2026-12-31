# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Writes docs/validation.md, the report on what is validated, what is proved and what is left.

    python3 tools/validation.py            writes it
    python3 tools/validation.py check      ends with 1 if it is not what this program writes now

It is put together from the list of operations in docs/operations.md, the proofs that kernel/prove.py has noted in
kernel/proved.json, what we want to prove, in kernel/claims.toml, and the tests of the kernel that are left out as open.
Change those, not the report. .agent/specs/04_validation_report.md says how.
"""
import collections
import pathlib
import re
import sys
import tomllib

TOP = pathlib.Path(__file__).resolve().parent.parent
sys.path.append(str(TOP / 'kernel'))
import proved  # noqa: E402

REPORT = 'docs/validation.md'
# The files of the kernel that the report is made from, named from its folder.
WANTED = re.compile(rf'(?:[^/]+/)?Cargo\.toml|{re.escape(proved.NOTES)}|claims\.toml|[^/]+/(?:(?:{"|".join(proved.READ)})/.+|tests/.+\.rs)')
Line = collections.namedtuple('Line', 'group operation needed variant state shown')
# The states of a variant in the list, and which of them count as validated.
VALIDATED = {'compared': 'Compared', 'own test': 'Own test', 'compared elsewhere': 'Elsewhere'}
READ, MISSING = 'in the code', ('being written', 'missing')
NEEDED = ('everyday modelling', 'often wanted', 'special fields')
# Where the pages lie, seen from the report.
PLACES = {'list': 'operations.md', 'how': 'checking.md', 'kernel': '../kernel', 'spec': '../.agent/specs/04_validation_report.md',
          'faults': '../examples/made/faults', 'prove': '(cd kernel && RATTLE=/path/to/rattle python3 prove.py prove)', 'write': 'python3 tools/validation.py',
          'test': '(cd kernel && cargo test --release --workspace)'}


def read(kernel):
    found = [*kernel.glob('*'), *kernel.glob('*/Cargo.toml'), *(file for part in (*proved.READ, 'tests') for file in kernel.glob(f'*/{part}/**/*'))]
    names = {file.relative_to(kernel).as_posix(): file for file in found}
    return {name: file.read_bytes() for name, file in names.items() if WANTED.fullmatch(name) and file.is_file()}


def is_empty(files, crate):
    """Whether a crate has a place, but no code yet: nothing but comments. A proof of it says nothing."""
    sources = [text.decode('utf-8') for name, text in files.items() if name.startswith(f'{crate}/src/') and name.endswith('.rs')]
    return not any(line.strip() and not line.lstrip().startswith('//') for text in sources for line in text.splitlines())


def lines_of(text):
    """The list of operations, out of its tables."""
    group = operation = needed = ''
    for line in text.splitlines():
        if line.startswith('## '):
            group = line[3:]
        cells = [cell.strip() for cell in re.split(r'(?<!\\)\|', line)[1:-1]]
        if group and len(cells) == 5 and cells[0] != 'Operation' and not set(cells[0]) >= {'-'}:
            operation, needed = cells[0] or operation, cells[1] or needed
            if cells[3] not in (*VALIDATED, READ, *MISSING) or needed not in NEEDED:
                sys.exit(f'docs/operations.md: not a word of this list: {cells[3]}, {needed}, in: {line}')
            yield Line(group, operation, needed, *cells[2:])


def table(head, rows, right=()):
    """A table; the columns whose numbers are in `right` hold numbers."""
    yield '| ' + ' | '.join(head) + ' |'
    yield '| ' + ' | '.join('---:' if at in right else '---' for at in range(len(head))) + ' |'
    yield from ('| ' + ' | '.join(map(str, row)) + ' |' for row in rows)
    yield ''


def by_operation(lines):
    found = {}
    for line in lines:
        found.setdefault((line.group, line.operation), []).append(line)
    return found


def open_tests(files):
    """The tests of the kernel that are left out because their answer is wrong or not understood yet."""
    for name in sorted(files):
        if name.endswith('.rs'):
            for reason, test in re.findall(r'#\[ignore = "(?:open|known fault): ([^"]+)"\]\s*(?:#\[[^\n]*\s*)*fn (\w+)', files[name].decode('utf-8')):
                yield name, test, reason


def claims(files, state):
    """What we want to be proved: the claim, whether it is, and by what or what comes next."""
    holding = {crate: note['contracts'] for crate, how, note in state if how == 'proved'}
    for claim in tomllib.loads(files['claims.toml'].decode('utf-8'))['claim']:
        missing = []
        for by in claim.get('by', []):
            crate, _, function = by.partition(': ')
            if by == 'every crate':
                missing += [it for it, how, _ in state if how != 'proved']
            elif not any(re.search(rf':\d+: {function} ', contract) for contract in holding.get(crate, [])):
                missing.append(by)
        if not claim.get('by'):
            yield claim['says'], 'left', claim['next'][0].upper() + claim['next'][1:]
        elif missing:
            yield claim['says'], 'left', f'Not proved, or out of date: {", ".join(missing)}'
        else:
            yield claim['says'], '**proved**', ', '.join(f'`{by}`' if ': ' in by else by for by in claim['by'])


def summary(lines, state):
    operations, count = by_operation(lines).values(), collections.Counter(line.state for line in lines)
    there = sum(count[it] for it in (*VALIDATED, READ))
    good = sum(count[it] for it in VALIDATED)
    whole = sum(all(line.state in VALIDATED for line in those) for those in operations)
    some = sum(any(line.state in VALIDATED for line in those) for those in operations)
    nothing = sum(all(line.state in MISSING for line in those) for those in operations)
    holds = sum(how == 'proved' for _, how, _ in state)
    yield from table(['', 'Now', 'Left'], [
        ['Operations with every variant written and validated', f'**{whole}** of {len(operations)}', len(operations) - whole],
        ['Operations with at least one validated variant', f'**{some}** of {len(operations)}', f'{nothing} not begun'],
        ['Variants written', f'**{there}** of {len(lines)}', len(lines) - there],
        ['Variants validated, of those written', f'**{good}** of {there}', there - good],
        ['Crates proved to have no undefined behaviour', f'**{holds}** of {len(state)}', len(state) - holds],
        ['Operations proved to make the right shape', '**0**', 'all: this is compared, not proved'],
    ], right=(1,))


def proofs(files, state):
    def row(crate, how, note):
        length = sum(text.count(b'\n') for name, text in files.items() if name.startswith(f'{crate}/src/') and name.endswith('.rs'))
        if not note:
            return [f'`{crate}`', f'{length:,}', proved.STATES[how], '', '', '', '']
        names = [re.sub(r'^.*?:[0-9]+: (\w+) .*', r'\1', contract) for contract in note['contracts']]
        contracts = ', '.join(f'`{name}`' for name in names)
        return [f'`{crate}`', f'{length:,}', f'**{how}**' if how == 'proved' else proved.STATES[how], contracts, note['day'],
                f'{note["seconds"]} s' if note['seconds'] < 120 else f'{note["seconds"] / 60:.0f} min', f'{note["gigabytes"]} GB']
    yield from table(['Crate', 'Lines', 'No undefined behaviour', 'Contracts that hold', 'Proved on', 'Took', 'Memory'],
                     [row(*it) for it in state], right=(1, 5, 6))


def validated(lines):
    for group in dict.fromkeys(line.group for line in lines):
        rows = []
        for (its, operation), those in by_operation(lines).items():
            count = collections.Counter(line.state for line in those)
            if its != group or not any(count[it] for it in VALIDATED):
                continue
            left = [f'{number} to {what}' for number, what in ((count[READ], 'validate'), (sum(count[it] for it in MISSING), 'write')) if number]
            rows.append([operation, f'{sum(count[it] for it in VALIDATED)} of {len(those)}', *(count[it] or '' for it in VALIDATED), ', '.join(left) or 'nothing'])
        if rows:
            yield from [f'### {group}', '', *table(['Operation', 'Validated', *VALIDATED.values(), 'Left'], rows, right=(1, 2, 3, 4))]


def to_write(lines):
    for needed in NEEDED:
        rows = []
        for (_, operation), those in by_operation(line for line in lines if line.needed == needed).items():
            missing = [line.variant + (' (being written)' if line.state == MISSING[0] else '') for line in those if line.state in MISSING]
            if missing:
                rows.append([operation, 'nothing' if len(missing) == len(those) else f'{len(those) - len(missing)} of {len(those)}', '; '.join(missing)])
        if rows:
            yield from [f'#### {needed[0].upper() + needed[1:]}', '', *table(['Operation', 'There', 'Missing'], rows, right=(1,))]


def report(lines, files, places=PLACES, more=(), notes=0):
    """The text of the report. `files` are those of the kernel that WANTED fits. `more` stands after the summary. `notes` is the
    number of files in which the faults are written down that were met while the examples were made."""
    lines, state = list(lines), [it for it in proved.state(files) if not is_empty(files, it[0])]
    empty = [f'`{crate}`' for crate, _, _ in proved.state(files) if is_empty(files, crate)]
    count = collections.Counter(line.state for line in lines)
    unchecked = [[line.operation, line.variant] for line in lines if line.state == READ]
    version = tomllib.loads(files['Cargo.toml'].decode())['workspace']['package']['version']
    kernel = places['kernel']
    tests = list(open_tests(files))
    return '\n'.join([
        '# Validation report', '',
        f'What of the kernel, version {version}, is validated, what is proved, and what is left. Written by a program from [the list of operations]({places["list"]}), '
        f'[the noted proofs]({kernel}/proved.json), [the claims]({kernel}/claims.toml) and the tests. [How to keep it right]({places["spec"]}).', '',
        '[In short](#in-short) · [what the words mean](#what-the-words-mean) · [proofs](#proofs) · [validated operations](#validated-operations) · '
        '[what is left](#what-is-left) · [check it yourself](#check-it-yourself)', '',
        '## In short', '',
        *summary(lines, state), *more,
        'Variants differ much in size, so these numbers count lines of the list, not work.', '',
        '## What the words mean', '',
        *table(['Word', 'It means', 'It does not mean'], [
            ['**Compared**', 'a test holds the result against OpenCascade or OpenSCAD, for the cases it lists', 'that other sizes are right too'],
            ['**Own test**', 'a test holds it against numbers worked out by hand or by a formula', 'that another program agrees'],
            ['**Elsewhere**', 'it was compared with Fusion 360 for parts that are not public', 'that you can repeat it here'],
            ['**Validated**', 'one of these three', 'proved'],
            ['**Proved**', 'Rattle has shown it for every input, and only what the table of proofs says', 'that a shape is right, that nothing panics, or that it ends'],
        ]),
        f'More on comparing, and its limits: [checking]({places["how"]}).', '',
        '## Proofs', '',
        *proofs(files, state),
        "A proof rests on Rattle's compiler and logic, on the contracts of Rattle's library, which are not checked here, and on the crates below. Times are those of a laptop with six threads, and the memory counts what lay in its swap file. "
        'It speaks about exactly the code it was made for: when that changes, this table says "out of date".', '',
        *([f'Places without code yet, not counted: {", ".join(empty)}.', ''] if empty else []),
        '## Validated operations', '',
        f'How many variants of each operation are validated, and by what. Which ones, and by which test: [the list]({places["list"]}).', '',
        *validated(lines),
        '## What is left', '',
        f'### To write: {sum(count[it] for it in MISSING)} variants', '',
        *to_write(lines),
        f'### To validate: {len(unchecked)} variants', '',
        'They are in the code, but no test is noted for them. Take them as not validated.', '',
        *table(['Operation', 'Variant'], unchecked),
        f'### To compare in public: {count["compared elsewhere"]} variants', '',
        'They were compared only for parts that are not public. Each needs a judged case that everybody can run.', '',
        '### To prove', '',
        *table(['Claim', 'State', 'By, or next'], claims(files, state)),
        f'### Known faults: {len(tests)} open tests', '',
        'These tests are left out of the usual run because their answer is wrong or not understood yet.', '',
        *table(['Test', 'What is wrong'], [[f'[`{test}`]({kernel}/{name})', reason] for name, test, reason in tests]),
        *([f'### Faults met in the examples: {notes} notes', '',
           f'Whoever drew [the examples]({places["faults"].removesuffix("/made/faults")}) wrote down what the kernel refused or got wrong, in [one file for each operation]({places["faults"]}). '
           'Some are serious: a STEP file that another program reads as another shape, without an error; a panic; a call that takes minutes. '
           'They were not tried again since, so some may be repaired by now. Read the note of an operation before you rely on it.', ''] if notes else []),
        '## Check it yourself', '',
        '```', f'{places["test"]}     # what is compared and tested, more than an hour',
        f'{places["prove"]}     # the proofs that are missing or out of date',
        f'{places["write"]}     # this report', '```', '',
    ])


def main():
    text, file = report(lines_of((TOP / 'docs/operations.md').read_text(encoding='utf-8')), read(TOP / 'kernel'), notes=len(list((TOP / 'examples/made/faults').glob('*.md')))), TOP / REPORT
    if sys.argv[1:] == ['check']:
        same = file.exists() and file.read_text(encoding='utf-8') == text
        print(f'{REPORT}: {"up to date" if same else "out of date. python3 tools/validation.py writes it anew"}')
        return 0 if same else 1
    file.write_text(text, encoding='utf-8', newline='\n')
    return 0


if __name__ == '__main__':
    sys.exit(main())
