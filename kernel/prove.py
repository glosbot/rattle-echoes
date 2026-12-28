# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Proves a crate with Rattle, and keeps the two forms of a file with contracts the same.

    RATTLE=FOLDER python3 prove.py prove [CRATE]         its code has no undefined behaviour and keeps the contracts in its
                                                         .rt files; without CRATE, all whose proof is missing or out of date
    RATTLE=FOLDER python3 prove.py prove CRATE START...  a look while you work: only the functions whose names begin so, such
                                                         as "fillet" for that module, with all that they use. Not noted
    python3 prove.py rust [CRATE]                        write the .rs file of each .rt file
    python3 prove.py same [CRATE]                        is each such .rs file what "rust" writes?

Rattle reads contracts only from .rt files, and Rust reads no .rt file. So code with a contract is written by hand in a
.rt file, and "rust" writes the .rs file beside it: the same code without the contracts. Rattle is not shown that one.

What is proved holds if Rattle's own library and the crates below keep their contracts. That library's proofs are not
checked here, and a proof of a crate is no verdict about a program that uses it: proved code can still panic, run
forever or be wrong in all that no contract speaks of. FOLDER is as for build.py. One step runs at a time. The first run
also checks Rattle's logic and the contracts of its library. That takes about ten minutes, and the results, 2 GB, stay in
target/rattle/proofs.

Each proof is noted in proved.json, or in the file that PROVED names, with its time and memory. proved.py says whether it
still holds. A step is ended before less than ROOM GB of memory are left on the computer, 2 if ROOM is not set, and begins
again with what is checked already.
"""
import contextlib
import fcntl
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

import build
import proved

GB = 1 << 30
FREE = 4 * GB           # no step begins with less memory free on the whole computer
ROOM = float(os.environ.get('ROOM', 2)) * GB     # a step is ended before less than this is left
WAIT_SECONDS = 1800
STEP_SECONDS = 3600
THREADS = 6
# What the contracts step reads.
SPECS = ('specs/**/*.antt', 'lemmas/**/*.antt', 'proofs/Impls.antt', 'proofs/Impls/**/*.antt')

# Which libraries of the logic there are stands in Rattle's Bazel files. This gives each one's folder and hash, as Rattle's
# own rules do. One of them is made from a table that Rattle's bootstrap script writes.
LIBRARIES = r'''
set -euo pipefail
eval "$(sed -n '/^model_header() {/,/^}/p; /^model_body() {/,/^}/p; /^write_call_table() {/,/^}/p' bootstrap/steps.sh)"
write_call_table "$1/call-table/src"
sed -En '/name = "(compiler_logic|stated_logic|logic)"/,/^\)/ s|.*"//(.*)": "(.*)",|\1 \2|p' bazel/BUILD.bazel |
  sed 's|^antt:std|antt/lib|; s|^antt:native|antt/lib/native|; s|^antt:text|antt/lib/native-text|; s|^antt:reals|antt/lib/reals|; s|^antt:|antt/port/|' |
  while read -r folder library; do
    [ "$folder" = logic/linux/table ] && folder=$1/call-table || folder=$PWD/$folder
    files=$(find -L "$folder/src" -name '*.antt' -printf '%P\n' | sort)
    bash bazel/hash_library.sh "$library" "$folder/src" $files < /dev/null >> "$1/hashes"
    echo "$library=$folder/src" >> "$1/roots"
  done
'''

CLAUSE = re.compile(r'\s*(requires|ensures|always|panics_only_if)\b[^{]*\{')
GHOST = re.compile(r'\s*(pub )?ghost\b')
MARK = re.compile(r'\s*#!?\[(dialect\(Rust\)|total|partial|never_panics|unconfined)\]\s*$')


def end_of_clause(lines, start, name):
    """The number of the line after the braces that open in line `start` have closed."""
    depth = 0
    for number in range(start, len(lines)):
        depth += lines[number].count('{') - lines[number].count('}')
        if depth == 0 and '}' in lines[number]:
            if lines[number].rstrip().endswith(('}', '};', '},')):
                return number + 1
            break
    raise build.Failed(f'{name}:{start + 1}: a clause has to begin and end with its own lines')


def for_rust(file):
    """What the .rs file beside this .rt file holds."""
    lines = file.read_text(encoding='utf-8').splitlines()
    if not lines or lines[0] != '#![dialect(Rust)]':
        raise build.Failed(f'{file}: the first line has to be #![dialect(Rust)]')
    kept, number, after_clause = [], 1 if lines[1:2] != [''] else 2, False
    while number < len(lines):
        line = lines[number]
        if CLAUSE.match(line) or GHOST.match(line):
            number, after_clause = end_of_clause(lines, number, file), True
            continue
        if after_clause and line.strip() == '{':
            kept[-1] += ' {'
        elif not MARK.match(line):
            kept.append(line)
        number, after_clause = number + 1, False
    return '\n'.join([f'// Written by prove.py from {file.name}, which also has the contracts. Change that file, not this one.', '', *kept, ''])


def statements(package):
    """The contracts in the .rt files of a package: where each stands, the function, the clause."""
    for file in sorted(package.rglob('*.rt')):
        function = ''
        for number, line in enumerate(file.read_text(encoding='utf-8').splitlines(), 1):
            if found := re.match(r'\s*(?:pub(?:\(\w+\))? )?(?:const )?fn (\w+)', line):
                function = found[1]
            elif CLAUSE.match(line):
                yield f'{file.relative_to(package.parent)}:{number}: {function} {line.strip()}'


def texts(package, inside, *patterns):
    """AnTT files with the names that Rattle's rules give them. `inside` is the folder that they are named from."""
    words = []
    for file in sorted(file for pattern in patterns for file in package.glob(pattern)):
        name = file.relative_to(package).as_posix()
        name = name.replace('lemmas/', 'Lemmas/', 1) if name.startswith('lemmas/') else os.path.relpath(name, inside)
        words.append(f'{name}={file}')
    return words


def options(name, values):
    return [word for value in values for word in (name, str(value))]


class Prover:
    """Runs the steps of a proof, one at a time."""

    def __init__(self, space, free=FREE):
        self.space, self.compiler, self.free = space, space.compiler, free
        self.folder = self.compiler.cache / 'proofs' / build.checksum(self.compiler.rattle)[:16]
        self.folder.mkdir(parents=True, exist_ok=True)
        self.took = []      # of each step: seconds, GB of memory

    @contextlib.contextmanager
    def turn(self):
        with open(self.folder / 'turn', 'w') as file:
            fcntl.flock(file, fcntl.LOCK_EX)
            yield

    def wait_for_memory(self, what):
        start = time.monotonic()
        while True:
            if (free := build.available()) >= self.free:
                return
            if time.monotonic() - start > WAIT_SECONDS:
                raise build.Failed(f'{what}: NOT RUN, only {free / GB:.1f} GB of memory free for half an hour')
            time.sleep(5)

    def step(self, what, output, *words, folder=None):
        """One step of the compiler, which writes `output` and other files beside it.

        The compiler never gives memory back while it proves, but puts each proof that it has checked into a cache beside
        its output. So when memory runs short, the step is ended and begins again, and takes over what stands there: each
        piece was written whole, goes by the content of what it proves, and is held to a checksum when it is read. When
        nothing new stands there, it tries with half of the threads, which need less memory at the same time."""
        command = [str(self.compiler.rattle), *map(str, words), '--output', str(output)]
        cache = output.with_name(f'{output.name}.cache')
        start, seconds, memory, known, runs, threads = time.monotonic(), 0, 0, 0, 0, THREADS
        while True:
            self.wait_for_memory(what)
            done, more, most = build.timed([*command, '--threads', str(threads)], STEP_SECONDS, build.limited(),
                                           {'GLIBC_TUNABLES': build.MALLOC}, folder or self.compiler.toolchain, ROOM)
            seconds, memory, runs, before = seconds + more, max(memory, most), runs + 1, known
            known = sum(1 for _ in cache.glob('*.oantt')) if cache.is_dir() else 0
            if done.returncode != 'full' or known <= before and threads == 1:
                break
            threads = threads if known > before else threads // 2
            print(f'{what}: memory ran short after {time.monotonic() - start:.0f} s, goes on from {known} pieces with {threads} threads',
                  file=sys.stderr, flush=True)
        if done.returncode:
            how = '' if done.returncode == 1 else f'ended with {build.ending_of(done.returncode)}\n'
            raise build.Failed(f'{what}: NOT PROVED. {how}{done.stdout.decode(errors="replace").strip()}')
        took = time.monotonic() - start
        self.took.append((took, memory / 1e9))
        print(f'{what}: {took:.0f} s, {seconds:.0f} s of processor time, {memory / 1e9:.1f} GB' + (f', in {runs} runs' if runs > 1 else ''),
              file=sys.stderr)

    def logic(self):
        """The options that name the libraries of the logic, once checked."""
        checked, new = self.folder / 'logic', self.folder / 'logic.new'

        def libraries():
            return ['--logic-hashes', self.folder / 'hashes', *options('--logic', (self.folder / 'roots').read_text().split())]
        if not checked.exists():
            for name in ('hashes', 'roots'):
                (self.folder / name).unlink(missing_ok=True)
            for old in (new, self.folder / 'call-table'):
                shutil.rmtree(old, ignore_errors=True)
            subprocess.run(['bash', '-c', LIBRARIES, 'libraries', str(self.folder)], cwd=self.compiler.toolchain, check=True)
            self.step('the logic', new, 'logic', '--crate-name', 'checked_logic', *libraries())
            new.rename(checked)
        return ['--checked-logic', checked, *libraries()]

    def interfaces(self, crate):
        found = build.results(map(self.compiler.interface, crate.uses))
        return [word for files in found for word in ('--interface', files['rti'], '--codegen-interface', files['rtc'])]

    def library(self):
        """The options that name the contracts of Rattle's library, from which the proofs of all other crates start."""
        logic, folder = self.logic(), self.folder / 'library'
        folder.mkdir(exist_ok=True)
        files = {}
        for name, crate in self.space.library.items():
            files[name] = folder / f'{name}.contracts'
            passed = folder / f'{name}.passed'
            if passed.exists():
                continue
            package = self.compiler.toolchain / 'library' / name
            depth = re.findall(r'needs_type_depth = (\d+)', (package / 'BUILD.bazel').read_text())
            below = build.LIBRARY[name].split()
            specs = texts(package, 'specs', *SPECS)
            self.step(f'the contracts of {name}', files[name], 'contracts', '--crate-name', name,
                      '--library-crates', ','.join([*below, name]), *logic, *options('--max-type-depth', depth), *self.interfaces(crate),
                      *options('--contracts', [files[it] for it in below]), *options('--antt', specs),
                      '--untracked', crate.root, folder=crate.folder)
            passed.touch()
        return options('--contracts', files.values())

    def crates(self, name):
        """The crates of this workspace that `name` uses, lowest first, and then `name`."""
        found = []

        def add(it):
            for below in self.space.uses(self.space.packages[it]):
                add(below.name)
            if it not in found:
                found.append(it)
        add(name)
        return found

    def contracts(self, name):
        """The file with the contracts of a crate, for the proofs of those that use it. Its bodies are not looked at."""
        package, crate = self.space.packages[name], self.space.lib(name)
        both_forms(package.workspace, name, write=False)
        read = [part for it in self.crates(name) for part in (it, self.of(it))]
        folder = self.folder / 'crates' / name
        file, made_from = folder / f'{name}.contracts', folder / f'{name}.contracts.from'
        if not made_from.exists() or made_from.read_text() != ' '.join(read):
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
            specs = texts(package.folder, 'specs', *SPECS)
            self.step(f'the contracts of {name}', file, 'contracts', '--crate-name', name, *self.logic(),
                      *self.interfaces(crate), *self.below(name), *options('--antt', specs),
                      '--untracked', crate.root, folder=crate.folder)
            made_from.write_text(' '.join(read))
        return file

    def of(self, name):
        """The checksum of all that a proof of this crate reads from its folder."""
        package = self.space.packages[name].folder
        parts = [package / part for part in ('src', 'specs', 'lemmas', 'proofs')]
        return '-'.join(build.checksum_of_folder(part) for part in parts if part.is_dir())

    def below(self, name):
        """The contracts that the proofs of a crate start from: Rattle's library's and those of the crates it names."""
        used = [self.contracts(it.name) for it in self.space.uses(self.space.packages[name])]
        return [*self.library(), *options('--contracts', used)]

    def prove(self, name='', only=()):
        """Proves one crate, or all whose proof is missing or out of date. `only` is for a look while you work: the beginnings
        of the names of functions, such as `fillet` for that module, which are proved with all that they use."""
        if only:
            return self.one(name, only)
        files = proved.read(pathlib.Path(__file__).resolve().parent)
        for crate in [name] if name else [crate for crate, how, _ in proved.state(files) if how != 'proved']:
            self.one(crate)

    def one(self, name, only=()):
        package, crate = self.space.packages[name], self.space.lib(name)
        with self.turn():
            logic, below, contracts = self.logic(), self.below(name), self.contracts(name)
            everything = [*(self.contracts(it) for it in self.crates(name)[:-1]), contracts]
            # The compiler trusts what it finds beside its output, so each proof starts from an empty folder.
            folder = self.folder / 'crates' / f'{name}.proof'
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
            theorem = folder / f'{name}.theorem'
            self.took = []      # what other proofs use again does not count
            self.step(f'the theorem of {name}', theorem, 'theorem', '--crate-name', name, *logic,
                      *self.interfaces(crate), *below, '--contracts', contracts,
                      *options('--antt', texts(package.folder, 'proofs', 'proofs/**/*.antt')),
                      *options('--only', only), '--untracked', crate.root, folder=crate.folder)
            self.step(f'the types of {name}', folder / f'{name}.typed', 'typing', '--crate-name', name, *logic,
                      *self.library(), *options('--contracts', everything), theorem)
        if only:
            print(f'{name}: only what begins with {", ".join(only)} is proved, and all that it uses. This is not noted')
            return
        kept = list(statements(package.folder))
        self.note(package, kept)
        given = ''.join(f' and {it}' for it in self.crates(name)[:-1])
        given = f"Rattle's library{given} keep their contracts" if given else "Rattle's library keeps its contracts"
        print(f'{name}: proved, if {given}: no undefined behaviour in its code, and '
              + ('\n    '.join(['these contracts hold:', *kept]) if kept else 'nothing else, as it has no contract'))

    def note(self, package, contracts):
        kernel = package.folder.parent
        proved.add(pathlib.Path(os.environ.get('PROVED') or kernel / proved.NOTES), proved.read(kernel), package.name,
                   day=time.strftime('%Y-%m-%d'), compiler=build.checksum(self.compiler.rattle)[:16], threads=THREADS,
                   seconds=round(sum(seconds for seconds, _ in self.took)),
                   gigabytes=round(max(memory for _, memory in self.took), 1), contracts=contracts)


def both_forms(folder, crate, write):
    """Writes the .rs file of each .rt file, or says which are not the same."""
    problems = []
    for file in sorted(folder.glob(f'{crate or "*"}/src/**/*.rt')):
        rust, text = file.with_suffix('.rs'), for_rust(file)
        if write:
            rust.write_text(text, encoding='utf-8', newline='\n')
        elif not rust.exists() or rust.read_text(encoding='utf-8') != text:
            problems.append(f'{rust.relative_to(folder).as_posix()} is not what prove.py writes from {file.name}. '
                            f'Change only {file.name}, then: python3 prove.py rust')
    if problems:
        raise build.Failed('\n'.join(problems))


def main():
    task, crate, *only = [*sys.argv[1:], '', ''][:max(2, len(sys.argv) - 1)]
    folder = pathlib.Path(__file__).resolve().parent
    if task in ('rust', 'same'):
        both_forms(folder, crate, write=task == 'rust')
        return 0
    if task != 'prove' or 'RATTLE' not in os.environ:
        print(__doc__)
        return 2
    space = build.Workspace(build.Compiler(pathlib.Path(os.environ['RATTLE']).resolve(), folder / 'target/rattle', 2), folder)
    if crate and crate not in space.names:
        raise build.Failed(f'there is no crate {crate} here, only {", ".join(space.names)}')
    Prover(space).prove(crate, only)
    return 0


if __name__ == '__main__':
    build.start(main)
