# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What of the kernel is proved, and whether it still holds for the code as it is now.

    python3 proved.py       says it for each crate, and ends with 1 when a proof is missing or out of date

prove.py notes each proof in proved.json: the day, a checksum of all that it read, and the contracts that hold. A proof
speaks about exactly that code: once a crate or one below it changes, it is out of date until prove.py has run again.
This needs neither Rattle nor Linux.
"""
import functools
import hashlib
import json
import pathlib
import re
import sys
import tomllib

NOTES = 'proved.json'
READ = ('src', 'specs', 'lemmas', 'proofs')     # the folders of a crate that a proof reads
STATES = {'proved': 'proved', 'changed': 'out of date, the code has changed since', 'never': 'not proved'}


def read(kernel):
    """The files that the state of the proofs depends on: their names, seen from the folder of the kernel, and contents."""
    found = [kernel / 'Cargo.toml', kernel / NOTES, *kernel.glob('*/Cargo.toml')]
    found += [file for part in READ for file in kernel.glob(f'*/{part}/**/*')]
    return {file.relative_to(kernel).as_posix(): file.read_bytes() for file in found if file.is_file()}


def notes(files):
    return json.loads(files.get(NOTES, b'{}'))


def crates(files):
    """Each crate with those that it uses, also through others; the lowest first."""
    known = {}
    for member in tomllib.loads(files['Cargo.toml'].decode())['workspace']['members']:
        def add(name):
            if name not in known:
                used = tomllib.loads(files[f'{name}/Cargo.toml'].decode()).get('dependencies', {})
                for it in used:
                    add(it)
                known[name] = sorted({*used, *(deep for it in used for deep in known[it])}, key=list(known).index)
        add(member)
    return known


@functools.cache
def plain(data):
    """A text without empty lines, the ends of its lines and the lines that name its licence: a proof does not see them."""
    if b'\0' in data:
        return data
    return b'\n'.join(line for line in map(bytes.rstrip, data.splitlines()) if line and b'SPDX-' not in line)


def checksum(files, crate):
    names = sorted(name for name in files if re.match(rf'{crate}/({"|".join(READ)})/', name))
    return hashlib.sha256(b'\0'.join(part for name in names for part in (name.encode(), plain(files[name])))).hexdigest()[:16]


def checksums(files, crate):
    return {name: checksum(files, name) for name in [*crates(files)[crate], crate]}


def state(files):
    """For each crate: its name, the word for its state from STATES, and what prove.py has noted, or nothing."""
    known = notes(files)
    for crate in crates(files):
        note = known.get(crate)
        holds = note and note['code'] == checksums(files, crate)
        yield crate, 'proved' if holds else 'changed' if note else 'never', note


def add(file, files, crate, **facts):
    """Notes a proof in `file`. `files` is what it has read."""
    known = json.loads(file.read_text(encoding='utf-8')) if file.exists() else {}
    known[crate] = {**facts, 'code': checksums(files, crate)}
    order = [*crates(files)]
    known = {name: known[name] for name in sorted(known, key=lambda name: order.index(name) if name in order else len(order))}
    file.write_text(json.dumps(known, indent=2, ensure_ascii=False) + '\n', encoding='utf-8', newline='\n')


def main():
    sys.stdout.reconfigure(encoding='utf-8')      # the contracts have signs that a pipe on Windows does not know
    good = True
    for crate, how, note in state(read(pathlib.Path(__file__).resolve().parent)):
        print(f'{crate}: {STATES[how]}' + (f', on {note["day"]}' if note else ''))
        for contract in note['contracts'] if how == 'proved' else ():
            print(f'    {contract}')
        good &= how == 'proved'
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
