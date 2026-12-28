# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Builds and tests these crates with Rattle's own compiler, without proofs. With Rust, cargo does it.

    RATTLE=FOLDER python3 build.py build [CRATE]            compile the crates
    RATTLE=FOLDER python3 build.py check [CRATE]            the same with their tests and examples, without starting them
    RATTLE=FOLDER python3 build.py test [CRATE] [WORDS]     run their tests; WORDS pick those with one of them in the name
    RATTLE=FOLDER python3 build.py run CRATE --example NAME [WORDS]     build examples/NAME.rs and start it

FOLDER is a checkout of Rattle with its library and its compiler as build/rattle. It needs Linux on x86-64 and Python
3.11, nothing else. FAST=yes compiles with all optimizations (-O3), STEPS=yes shows each step with its time and memory.

A step of the compiler runs only if something that it reads has changed. What the steps gave lies in target/rattle, each
under the checksum of all that went in. The oldest go when they take more than a gigabyte.
"""
import collections
import concurrent.futures
import contextlib
import dataclasses
import functools
import hashlib
import os
import pathlib
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import tomllib

KEPT_BYTES = 1 << 30
KEPT_SECONDS = 1200     # younger ones stay in any case: somebody may be reading them
STEP_SECONDS = 900
TEST_SECONDS = 600

# Rattle's library, lowest first, with what each crate uses (its BUILD.bazel files).
LIBRARY = {
    'core': '', 'os': 'core', 'access': 'core os', 'heap': 'core access os', 'global': 'core', 'alloc': 'core global',
    'std': 'core access alloc global heap os',
}
# libc's memory settings that Rattle's own rules use (bazel/malloc.bzl)
MALLOC = 'glibc.malloc.top_pad=67108864:glibc.malloc.hugetlb=1:glibc.malloc.tcache_count=1000'


# A module or a text from elsewhere, as a path that begins with ../
ELSEWHERE = re.compile(r'(?m)^(?!\s*//)(.*?(?:#\[path = |\binclude_str!\())"(\.\./[^"]+)"')
# A module without a path, which lies beside the file that names it or in a folder of that file's name
MODULE = re.compile(r'(?m)^[ \t]*(?:pub(?:\([^)]*\))? )?mod (\w+);')


class Failed(Exception):
    pass


@dataclasses.dataclass(eq=False)
class Crate:
    """What the compiler takes as one crate: a library, a program, or one file of tests."""
    name: str
    folder: pathlib.Path    # the compiler starts here, so that messages name files as cargo does
    root: str               # its first file
    uses: tuple             # crates
    sources: pathlib.Path   # the folder that the compiler may read
    tests: bool = False
    env: tuple = ()         # what `env!` finds
    fast: bool = False      # compiled with -O3


@dataclasses.dataclass(eq=False)
class Package:
    """A folder with a Cargo.toml."""
    name: str
    folder: pathlib.Path
    workspace: pathlib.Path
    manifest: dict
    version: str


@functools.cache
def checksum(path):
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


@functools.cache
def checksum_of_folder(folder):
    files = sorted(file for file in folder.rglob('*') if file.is_file())
    return hashlib.sha256('\n'.join(f'{file.relative_to(folder)} {checksum(file)}' for file in files).encode()).hexdigest()


@functools.cache
def mentions(folder, word):
    return any(word in file.read_text(encoding='utf-8') for file in folder.rglob('*.rs'))


@functools.cache
def toml(file):
    return tomllib.loads(file.read_text(encoding='utf-8'))


def results(futures):
    """Waits for all of them, after all of them were started."""
    return [future.result() for future in list(futures)]


def everything(crates):
    """These crates and all below them, each after those that it uses."""
    found = {}

    def add(crate):
        if crate.name not in found:
            for below in crate.uses:
                add(below)
            found[crate.name] = crate
    for crate in crates:
        add(crate)
    return list(found.values())


def limited(memory=None):
    """Settings for a new process: the most memory that it may take, and no file of its memory after a panic, which ends
    a program with a signal. With a limit of 0 Linux would still hand that memory to a program, if /proc/sys/kernel/
    core_pattern names one. Only 1 stops that."""
    def limit():
        if memory:
            resource.setrlimit(resource.RLIMIT_AS, (memory, memory))
        resource.setrlimit(resource.RLIMIT_CORE, (1, 1))
    return limit


def available():
    """How many bytes of memory the whole computer still has for programs."""
    with open('/proc/meminfo') as file:
        return next(int(line.split()[1]) * 1024 for line in file if line.startswith('MemAvailable'))


def held(process):
    """How many bytes a program holds now, with those that lie in the swap file."""
    try:
        with open(f'/proc/{process}/status') as file:
            return sum(int(line.split()[1]) * 1024 for line in file if line.startswith(('VmRSS', 'VmSwap')))
    except OSError:         # it has just ended
        return 0


def timed(command, seconds, limit, env, folder, room=0):
    """Its result with everything it wrote, its processor time and its memory in bytes. It is ended when it takes too long,
    and when less than `room` bytes of memory are left on the whole computer. Only with `room` its memory counts the swap file too."""
    with tempfile.TemporaryFile() as out:
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=out, stderr=out, cwd=folder,
                                   env={**os.environ, **env}, preexec_fn=limit)
        over, ended, most = threading.Event(), [], []

        def watch():
            end = time.monotonic() + seconds
            while not over.wait(1 if room else seconds):
                most.append(held(process.pid))
                why = 'late' if time.monotonic() >= end else 'full' if available() < room else ''
                if why:
                    ended.append(why)
                    process.kill()
                    return
        threading.Thread(target=watch, daemon=True).start()
        _, status, used = os.wait4(process.pid, 0)
        over.set()
        process.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        done = subprocess.CompletedProcess(command, ended[0] if ended else process.returncode, out.read())
    return done, used.ru_utime + used.ru_stime, max(used.ru_maxrss * 1024, *most, 0)


def ending_of(code):
    if code == 'late':
        return 'no end in time'
    if code == 'full':
        return 'too little memory left on the computer'
    if code == -signal.SIGILL:
        return 'a panic'
    if code == -signal.SIGTRAP:
        return 'no stack or memory left'
    return f'signal {signal.Signals(-code).name}' if code < 0 else f'status {code}'


class Compiler:
    """Runs the steps of Rattle's compiler, `jobs` at the same time."""

    def __init__(self, toolchain, cache, jobs):
        self.toolchain, self.cache, self.jobs = toolchain, cache.resolve(), jobs
        self.rattle = toolchain / 'build/rattle'
        if not self.rattle.exists():
            raise Failed(f'{self.rattle} is not there: RATTLE has to name a checkout of Rattle with its compiler')
        (self.cache / 'steps').mkdir(parents=True, exist_ok=True)
        self.clean_up()
        self.free = threading.Semaphore(jobs)
        self.lock = threading.Lock()
        self.futures = {}
        self.pool = concurrent.futures.ThreadPoolExecutor(max_workers=1000)
        self.steps = self.memory = 0

    def clean_up(self):
        found = []
        for folder in (self.cache / 'steps').iterdir():
            with contextlib.suppress(OSError):  # somebody else cleans up too
                found.append((folder.stat().st_mtime, sum(file.stat().st_size for file in folder.iterdir()), folder))
        size = 0
        for used, bytes_, folder in sorted(found, reverse=True):
            size += bytes_
            if size > KEPT_BYTES and time.time() - used > KEPT_SECONDS:
                shutil.rmtree(folder, ignore_errors=True)

    def turn(self):
        """What a step waits for before it starts."""
        return self.free

    def limit(self, fast):
        return limited()

    def gathered(self, crate):
        """Rattle takes a module or a text only from the folder of the crate's first file, Rust from anywhere. So a crate that
        reaches out of it is compiled from a copy, which has those files in a folder `elsewhere`. So is one with a `.rt`
        file: the copy lacks the `.rs` file that prove.py wrote from it for Rust, as Rattle takes only one of the two."""
        inside = (crate.folder / crate.root).parent
        for_rust = [file.relative_to(inside).with_suffix('.rs') for file in inside.rglob('*.rt')]
        texts, names = {}, {}

        def add(file, place, modules=None):
            """Notes the text of a file for `place`, a path from `inside`, and of those elsewhere that it names. `modules`
            is the folder from `file.parent` in which Rust looks for the modules that a file from elsewhere names alone."""
            def moved(found):
                target = pathlib.Path(os.path.normpath(file.parent / found[2]))
                if target.is_relative_to(inside) and file.is_relative_to(inside) or not target.is_file():
                    return found[0]
                if target not in names:
                    names[target] = pathlib.Path('elsewhere', str(len(names)), target.name)
                    add(target, names[target], pathlib.Path())
                return f'{found[1]}"{os.path.relpath(names[target], place.parent)}"'
            text = file.read_text(encoding='utf-8')
            texts[place] = ELSEWHERE.sub(moved, text) if file.suffix == '.rs' else text
            for name in MODULE.findall(text) if modules is not None and file.suffix == '.rs' else ():
                for part, below in ((modules / f'{name}.rs', modules / name), (modules / name / 'mod.rs', modules / name)):
                    target = pathlib.Path(os.path.normpath(file.parent / part))
                    if target.is_file():
                        inner = pathlib.Path(os.path.relpath(file.parent / below, target.parent))
                        add(target, pathlib.Path(os.path.normpath(place.parent / part)), inner)
        for file in sorted(inside.rglob('*.rs')):
            add(file, file.relative_to(inside))
        if not names and not for_rust:
            return crate
        parts = [crate.root, checksum_of_folder(inside), *(f'{place} {hashlib.sha256(text.encode()).hexdigest()}' for place, text in texts.items())]
        folder = self.cache / 'steps' / hashlib.sha256('\n'.join(parts).encode()).hexdigest()[:32]
        if folder.exists():
            os.utime(folder)
        else:
            new = pathlib.Path(tempfile.mkdtemp(prefix='new-', dir=folder.parent))
            copy = (new / crate.root).parent
            shutil.copytree(inside, copy)
            for place, text in texts.items():
                (copy / place).parent.mkdir(parents=True, exist_ok=True)
                (copy / place).write_text(text, encoding='utf-8')
            for place in for_rust:
                (copy / place).unlink(missing_ok=True)
            try:
                new.rename(folder)
            except OSError:  # somebody else was faster
                shutil.rmtree(new)
        return dataclasses.replace(crate, folder=folder, sources=(folder / crate.root).parent)

    def once(self, key, work):
        """The future of this piece of work, which only the first caller starts."""
        with self.lock:
            if key not in self.futures:
                self.futures[key] = self.pool.submit(work)
            return self.futures[key]

    def step(self, words, crate, inputs, outputs, reads_source=False, fast=False):
        """Runs one step, or takes what it gave before. `inputs` are pairs of an option and a file that another step gave,
        `outputs` maps an option to the ending of the file that it names."""
        words = [words[0], '--crate-name', crate.name, '--library-crates', ','.join(LIBRARY), *words[1:]]
        parts = [checksum(self.rattle), *words, *outputs.values()]
        if reads_source:
            # The path counts too: messages of the program name it.
            parts += [crate.root, checksum_of_folder(crate.sources)]
        parts += [f'{option} {file.name} {checksum(file)}' for option, file in inputs]
        folder = self.cache / 'steps' / hashlib.sha256('\n'.join(parts).encode()).hexdigest()[:32]
        if folder.exists():
            os.utime(folder)
        else:
            self.run(folder, crate, words, [*inputs, ('', crate.root)] if reads_source else inputs, outputs, fast)
        return {ending: folder / f'{crate.name}.{ending}' for ending in outputs.values()}

    def run(self, folder, crate, words, inputs, outputs, fast):
        new = pathlib.Path(tempfile.mkdtemp(prefix='new-', dir=folder.parent))
        try:
            command = [str(self.rattle), *words, '--threads', '4' if fast else '2']
            for option, ending in outputs.items():
                command += [option, str(new / f'{crate.name}.{ending}')]
            for option, source in inputs:
                command += [option, str(source)] if option else [str(source)]
            asked = time.monotonic()
            with self.turn():
                start = time.monotonic()
                done, seconds, memory = timed(command, STEP_SECONDS, self.limit(fast), {'GLIBC_TUNABLES': MALLOC}, crate.folder)
            took = time.monotonic() - start
            if os.environ.get('STEPS') == 'yes':
                print(f'{crate.name} {words[0]}: waited {start - asked:.2f} s, took {took:.2f} s, '
                      f'{seconds:.2f} s of processor time, {memory / 1e6:.0f} MB', file=sys.stderr)
            with self.lock:
                self.steps += 1
                self.memory = max(self.memory, memory)
            if done.returncode:
                how = '' if done.returncode == 1 else f'the step {words[0]} ended with {ending_of(done.returncode)} after {took:.1f} s\n'
                raise Failed(f'{crate.name}: {how}{done.stdout.decode(errors="replace").strip()}')
            with contextlib.suppress(OSError):  # somebody else was faster
                new.rename(folder)
        finally:
            shutil.rmtree(new, ignore_errors=True)

    # What the steps give: .rti and .rtc are what other crates are checked against, .rtb the code of the crate before
    # it becomes machine code, .rtg the part of it that others may copy, .rts machine code.

    def source(self, crate, step, outputs):
        """A step that reads the source. It waits for the interfaces of the crates that this one uses."""
        inputs = []
        for files in results(map(self.interface, crate.uses)):
            inputs += [('--interface', files['rti']), ('--codegen-interface', files['rtc'])]
        options = ['--tests'] * crate.tests
        for name, value in crate.env:
            options += ['--env', f'{crate.name}/{name}={value}']
        return self.step([step, *options], crate, inputs, outputs, reads_source=True)

    def interface(self, crate):
        return self.once(('interface', crate), lambda: self.source(
            crate, 'interface', {'--output': 'rti', '--codegen-output': 'rtc'}))

    def bodies(self, crate):
        return self.once(('bodies', crate), lambda: self.source(
            crate, 'bodies', {'--output': 'rtb', '--export-output': 'rtg'}))

    def test_list(self, crate):
        return self.once(('test-list', crate), lambda: self.source(crate, 'test-list', {'--output': 'tests'}))

    def code(self, crate):
        def work():
            own, *below = results(map(self.bodies, [crate, *everything(crate.uses)]))
            kind = 'rtb' if crate.fast else 'rtg'
            inputs = [('', own['rtb'])] + [('', it[kind]) for it in below]
            return self.step(['object', *['-O3'] * crate.fast], crate, inputs, {'--output': 'rts'}, fast=crate.fast)
        return self.once(('code', crate), work)

    def program(self, crate, file):
        """Links it with all that it uses and puts the program into `file`."""
        inputs = [('', it['rts']) for it in results(map(self.code, [*everything(crate.uses), crate]))]
        outputs = self.step(['link', '--unproved'], crate, inputs, {'--output': 'program'})
        file.parent.mkdir(parents=True, exist_ok=True)
        new = file.with_name(f'{file.name}.{os.getpid()}')
        shutil.copy2(outputs['program'], new)  # with its time: a program may ask what is older than it is
        new.chmod(0o755)
        new.replace(file)
        return file.resolve()


class Workspace:
    """The packages of the Cargo.toml in each of these folders, and those outside of them that they use."""

    def __init__(self, compiler, *folders, fast=False):
        self.compiler, self.fast, self.packages, self.names = compiler, fast, {}, []
        for folder in folders:
            for member in toml(folder / 'Cargo.toml')['workspace']['members']:
                self.names.append(self.add((folder / member).resolve()))
        self.library = {}
        for name, uses in LIBRARY.items():
            folder = compiler.toolchain / 'library' / name / 'src'
            self.library[name] = Crate(name, folder, str(folder / 'lib.rt'), tuple(self.library[it] for it in uses.split()),
                                       folder, fast=True)
        self.std = tuple(self.library[name] for name in ('core', 'std', 'alloc'))

    def add(self, folder):
        manifest = toml(folder / 'Cargo.toml')
        name = manifest['package']['name']
        if name not in self.packages:
            workspace = next(it for it in folder.parents if (it / 'Cargo.toml').exists() and 'workspace' in toml(it / 'Cargo.toml'))
            version = toml(workspace / 'Cargo.toml')['workspace']['package']['version']
            self.packages[name] = Package(name, folder, workspace, manifest, version)
            for section in ('dependencies', 'dev-dependencies'):
                for used, where in manifest.get(section, {}).items():
                    if not (folder / where['path'] / 'Cargo.toml').exists():
                        raise Failed(f'{name} uses {used} in {where["path"]}, which is not there')
                    self.add((folder / where['path']).resolve())
        return name

    def crate(self, package, name, root, uses, tests=False):
        """`root` is the first file, as a path in the folder of the package."""
        folder = package.folder / root.split('/')[0]
        # What cargo sets, as far as the source asks for it
        env = {'CARGO_PKG_VERSION': package.version, 'CARGO_MANIFEST_DIR': str(package.folder)}
        return self.compiler.gathered(Crate(
            name, package.workspace, str((package.folder / root).relative_to(package.workspace)), self.std + tuple(uses),
            folder, tests, tuple(pair for pair in env.items() if mentions(folder, pair[0])), self.fast))

    def uses(self, package, tests=False):
        found = package.manifest.get('dependencies', {}) | (package.manifest.get('dev-dependencies', {}) if tests else {})
        return [self.lib(name) for name in found]

    def own_lib(self, package):
        return [self.lib(package.name)] if (package.folder / 'src/lib.rs').exists() else []

    @functools.cache
    def lib(self, name, tests=False):
        # Another name with its tests: a crate that the tests use may use the crate itself.
        package = self.packages[name]
        return self.crate(package, f'{name}_inside' if tests else name, 'src/lib.rs', self.uses(package, tests), tests)

    @functools.cache
    def programs(self, name, examples=False):
        """The crate of its program and of each example, with the name of the file."""
        package, found = self.packages[name], []
        if (package.folder / 'src/main.rs').exists():
            file = package.manifest.get('bin', [{'name': name}])[0]['name']
            crate = file.replace('-', '_')
            found.append((self.crate(package, f'{name}_main' if crate == name else crate, 'src/main.rs',
                                     self.uses(package) + self.own_lib(package)), file))
        for root in sorted(package.folder.glob('examples/*.rs')) if examples else ():
            found.append((self.crate(package, f'example_{root.stem}', f'examples/{root.name}',
                                     self.uses(package, True) + self.own_lib(package)), f'{name}-{root.stem}'))
        return found

    @functools.cache
    def test_crates(self, name):
        """The library with the tests inside it, and each file of `tests`, which is a crate of its own as with cargo."""
        package = self.packages[name]
        folder = package.folder / 'tests'
        roots = sorted(str(file.relative_to(package.folder)) for file in [*folder.glob('*.rs'), *folder.glob('*/main.rs')])
        uses = self.uses(package, True) + self.own_lib(package)
        # Named t_FILE: a file may be called like a crate, or `use`.
        return [self.lib(name, True)] * bool(self.own_lib(package)) + [
            self.crate(package, f't_{root.removesuffix("/main.rs").removesuffix(".rs").split("/")[-1]}', root, uses, True) for root in roots]

    def harness(self, crates):
        """Rattle's own program that runs one test of these crates."""
        folder = self.compiler.toolchain / 'bazel/harness'
        return Crate('harness', folder, str(folder / 'plain.rt'), self.std + tuple(crates), folder, fast=self.fast)


def build(space, names, folder, with_tests=False):
    """Compiles all of them, and puts their programs into `folder`."""
    compiler, start = space.compiler, time.monotonic()
    programs = [program for name in names for program in space.programs(name, with_tests)]
    crates = [crate for name in names for crate in space.own_lib(space.packages[name])] + [crate for crate, _ in programs]
    if with_tests:
        crates += [crate for name in names for crate in space.test_crates(name)]
    problems = []
    for future in concurrent.futures.as_completed([step(crate) for crate in crates for step in (compiler.interface, compiler.code)]):
        if error := future.exception():
            if not isinstance(error, Failed):
                raise error
            if str(error) not in problems:
                problems.append(str(error))
    if problems:
        raise Failed('\n\n'.join(problems))
    files = [compiler.program(crate, folder / file) for crate, file in programs]
    print(f'built with Rattle, without proofs: {", ".join(names)}. {time.monotonic() - start:.1f} s, {compiler.steps} steps'
          + (f', at most {compiler.memory / 1e6:.0f} MB' if compiler.steps else ''), file=sys.stderr)
    return files


def ready(space, name, words, folder):
    """Builds the program of a crate, or the example that `words` begin with. Its file, and what is left of the words."""
    if words[:1] == ['--example'] and len(words) > 1:
        wanted, words = f'{name}-{words[1]}', words[2:]
        found = [program for program in space.programs(name, True) if program[1] == wanted]
    else:
        wanted, found = 'program', space.programs(name)
    if not found:
        raise Failed(f'{name} has no {wanted}')
    return space.compiler.program(found[0][0], folder / found[0][1]), words


def run(space, name, words, folder):
    """Builds such a program and becomes it."""
    file, words = ready(space, name, words, folder)
    print(f'built with Rattle, without proofs: {file.name}', file=sys.stderr, flush=True)
    os.execv(file, [str(file), *words])


Test = collections.namedtuple('Test', 'crate name command expected text')
Outcome = collections.namedtuple('Outcome', 'problem seconds output')


def names_of_tests(compiler, crate):
    try:
        return compiler.test_list(crate).result()['tests'].read_text().splitlines()
    except Failed as error:
        if str(error).endswith('has no tests'):
            return []
        raise


def tests_of(space, name, folder):
    """Builds its tests: one program for all of them."""
    lists = [(crate, lines) for crate in space.test_crates(name) if (lines := names_of_tests(space.compiler, crate))]
    if not lists:
        return []
    program = space.compiler.program(space.harness([crate for crate, _ in lists]), folder / f'{name}-tests')
    found = []
    for crate, lines in lists:
        where = 'src' if crate.name == f'{name}_inside' else crate.name.removeprefix('t_')
        for line in lines:
            number, path, *(expected, text) = (*line.split(' '), '', '')[:4]
            found.append(Test(where, path.removeprefix(f'{crate.name}::'), [str(program), number], expected, bytes.fromhex(text)))
    return found


def run_tests(package, tests, jobs, limit, passed=50):
    """The outcome of each test, by its file and name. `passed` is the status of a test that passes; 50 is Rattle's."""
    def run(test):
        done, seconds, _ = timed(test.command, TEST_SECONDS, limit, {'CARGO_MANIFEST_DIR': str(package.folder)}, package.folder)
        problem = None
        if done.returncode != (-signal.SIGILL if test.expected == 'panics' else passed):
            problem = {50: 'no panic', 51: 'an error'}.get(done.returncode) or ending_of(done.returncode)
        elif test.expected == 'panics' and test.text not in done.stdout:
            problem = 'a panic with another text'
        return Outcome(problem, seconds, done.stdout.decode(errors='replace'))
    chosen = [test for test in tests if test.expected != 'ignored']
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        return {(test.crate, test.name): outcome for test, outcome in zip(chosen, pool.map(run, chosen))}


def picked(tests, words):
    return [test for test in tests if not words or any(word in f'{test.crate}::{test.name}' for word in words)]


def failure(name, key, outcome, compiler='Rattle'):
    text = '\n'.join(f'    {line[:300]}' for line in outcome.output.strip().splitlines()[-12:])
    return f'{name}: {key[0]}::{key[1]} fails with {compiler}: {outcome.problem}\n{text}'


def table(titles, rows):
    widths = [max(len(str(row[i])) for row in [titles, *rows]) for i in range(len(titles))]
    for row in [titles, *rows]:
        print('  '.join(str(cell).ljust(width) for cell, width in zip(row, widths)).rstrip())


def test(space, names, words, folder):
    rows, problems = [], 0
    for name in names:
        tests = picked(tests_of(space, name, folder), words)
        found = run_tests(space.packages[name], tests, space.compiler.jobs, space.compiler.limit(False))
        failed = [failure(name, key, outcome) for key, outcome in found.items() if outcome.problem]
        problems += len(failed)
        print('\n'.join(failed), end='\n' if failed else '')
        rows.append((name, f'{len(found) - len(failed)} of {len(found)}', len(tests) - len(found),
                     f'{sum(it.seconds for it in found.values()):.2f}'))
    table(('crate', 'passed', 'ignored', 'seconds'), rows)
    print('Seconds are processor time, each test in a process of its own. Built with Rattle, without proofs.')
    return 1 if problems else 0


def start(main):
    """Ends the process with the status that `main` gives, without waiting for steps that nobody needs any more."""
    try:
        code = main()
    except Failed as error:
        print(error, file=sys.stderr)
        code = 1
    sys.stdout.flush()
    os._exit(code)


def main():
    task, crate, *words = [*sys.argv[1:], '', ''][:max(2, len(sys.argv) - 1)]
    if task not in ('build', 'check', 'test', 'run') or 'RATTLE' not in os.environ:
        print(__doc__)
        return 0 if task == 'help' else 2
    folder = pathlib.Path(__file__).resolve().parent
    out = folder / 'target/rattle'
    compiler = Compiler(pathlib.Path(os.environ['RATTLE']).resolve(), out, max(2, os.cpu_count() // 3))
    space = Workspace(compiler, folder, fast=os.environ.get('FAST') == 'yes')
    if (crate or task == 'run') and crate not in space.names:
        raise Failed(f'there is no crate {crate} here, only {", ".join(space.names)}')
    names = [crate] if crate else space.names
    if task == 'test':
        return test(space, names, words, out)
    if task == 'run':
        run(space, crate, words, out)
    build(space, names, out, with_tests=task == 'check')
    return 0


if __name__ == '__main__':
    start(main)
