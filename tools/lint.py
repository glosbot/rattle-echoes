# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Checks what the compiler and clippy cannot see: python3 tools/lint.py

A crate uses only those that stand before it in its Cargo.toml, has a README, no file in src/ is longer than 800 lines,
lib.rs holds no functions, program text says its licence, links lead somewhere, and no file holds the path of somebody's
home, an address or a key.
"""
import pathlib
import re
import sys
import tomllib

TOP = pathlib.Path(__file__).resolve().parent.parent
WORKSPACES = ['kernel', '.']    # the lowest first: a crate may also use those of the workspaces before its own
LONGEST = 800
PROGRAM = {'.rs', '.rt', '.py', '.sh', '.antt', '.yml'}
ADDRESSES = {'sibid@uvic.ca', 'admin@glosbot.ai'}    # an author of copied source, named in its notice, and where companies write to
PRIVATE = {
    'the path of a home': r'[A-Za-z]:[\\/]+Users[\\/]+\w|/(?:home|Users)/\w',
    'an address': r'\b[\w.+-]+@[A-Za-z0-9-]{1,63}\.[a-z]{2,}\b',
    'a key': r'-----BEGIN [A-Z ]*PRIVATE KEY|\bgh[opsu]_\w{20}|\bgithub_pat_\w{20}|\bAKIA[A-Z0-9]{16}\b|\bsk-[\w-]{20}',
}


def files():
    for file in sorted(TOP.rglob('*')):
        if file.is_file() and not {'.git', 'target', 'out', '__pycache__'} & set(file.relative_to(TOP).parts):
            yield file


def crates():
    """What Cargo.toml says about the crates, and what the compiler does not mind."""
    known = []
    for workspace in WORKSPACES:
        for member in tomllib.loads((TOP / workspace / 'Cargo.toml').read_text(encoding='utf-8'))['workspace']['members']:
            folder = TOP / workspace / member
            name = folder.relative_to(TOP).as_posix()
            if not (folder / 'README.md').exists():
                yield f'{name}: no README.md'
            for used, how in tomllib.loads((folder / 'Cargo.toml').read_text(encoding='utf-8')).get('dependencies', {}).items():
                if not isinstance(how, dict) or 'path' not in how:
                    yield f'{name}: uses {used} from outside of this repository'
                elif used not in known:
                    yield f'{name}: uses {used}, which does not stand before it'
            known.append(folder.name)
            for file in (folder / 'src').rglob('*.r[st]'):
                text, place = file.read_text(encoding='utf-8'), file.relative_to(TOP).as_posix()
                if (lines := text.count('\n')) > LONGEST:
                    yield f'{place}: {lines} lines, more than {LONGEST}'
                if file.name == 'lib.rs' and re.search(r'(?m)^\s*(?:pub(?:\(crate\))? )?(?:const )?fn ', text):
                    yield f'{place}: holds a function; lib.rs has only the comment, the modules and what they export'


def texts():
    for file in files():
        data, place = file.read_bytes(), file.relative_to(TOP).as_posix()
        if b'\0' in data or 'third_party' in file.parts:
            continue
        try:
            text = data.decode('latin-1' if file.suffix == '.dxf' else 'utf-8')    # DXF before 2007 knows no UTF-8
        except UnicodeDecodeError:
            yield f'{place}: is not UTF-8'
            continue
        for number, line in enumerate(text.splitlines(), 1):
            for what, pattern in PRIVATE.items():
                if (found := re.search(pattern, line)) and found.group() not in ADDRESSES:
                    yield f'{place}:{number}: {what}: {found.group()}'
        if file.suffix in PROGRAM and text.strip() and not re.search(r'SPDX-License-Identifier: |Copyright', text[:1500]):
            yield f'{place}: says no licence at its top'
        if file.suffix == '.md':
            for link in re.findall(r'\]\(([^)\s]+)\)', re.sub(r'(?s)```.*?```', '', text)):
                if not re.match(r'[a-z]+:|#', link) and not (file.parent / link.partition('#')[0]).exists():
                    yield f'{place}: the link {link} leads nowhere'


def main():
    found = [*crates(), *texts()]
    print('\n'.join(found + [f'lint: {len(found)} to correct' if found else 'lint: fine']))
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main())
