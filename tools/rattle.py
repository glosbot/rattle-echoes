# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Builds the programs of this repository with Rattle's own compiler, which lies in compiler/. With Rust, cargo does it.

    python3 tools/rattle.py run maker build hello_box       build a program and start it with the words behind it
    python3 tools/rattle.py run echoes --example test_box   build examples/test_box.rs of a crate and start it
    python3 tools/rattle.py build [CRATE]                   compile the crates
    python3 tools/rattle.py check [CRATE]                   the same with their tests and examples, without starting them
    python3 tools/rattle.py test CRATE [WORDS]              run its tests; WORDS pick those with one of them in the name

It needs Linux on x86-64 with AVX2 and Python 3.11.4 or newer, nothing else, and it downloads nothing. The first call unpacks the compiler into
target/. RATTLE=FOLDER takes a checkout of Rattle with a compiler that you built yourself instead.

`run` and `build` compile with all optimizations (-O3); FAST=no is quicker to compile and slower to run. The tests are not
optimized; FAST=yes changes that. JOBS=2 runs only two steps at a time and needs less memory. STEPS=yes shows each step.
None of this is a proof: kernel/prove.py is for that.
"""
import hashlib
import os
import pathlib
import platform
import shutil
import sys
import tarfile
import tempfile

TOP = pathlib.Path(__file__).resolve().parent.parent
PACKED = TOP / 'compiler/rattle-3237c149.tar.xz'
CHECKSUM = '48c1ea42efe68014cc4c9a49f0b489fc902a481c4105ff72115eddf19970aec8'
sys.path.insert(0, str(TOP / 'kernel'))


def compiler():
    """The folder with the compiler: your own, or the one in this repository, unpacked once."""
    if 'RATTLE' in os.environ:
        return pathlib.Path(os.environ['RATTLE']).resolve()
    if not fits(pathlib.Path('/proc/cpuinfo').read_text('utf-8', 'replace')):
        raise build.Failed("this processor has no AVX2, and the compiler in this repository needs it. With Rust, cargo builds everything: docs/start.md")
    into = TOP / 'target/compiler' / CHECKSUM[:12]
    if not into.is_dir():
        with PACKED.open('rb') as file:
            found = hashlib.file_digest(file, 'sha256').hexdigest()
        if found != CHECKSUM:
            raise build.Failed(f'{PACKED} is not the file that belongs here: its SHA-256 is {found}')
        print('unpacking the compiler', file=sys.stderr, flush=True)
        into.parent.mkdir(parents=True, exist_ok=True)
        new = pathlib.Path(tempfile.mkdtemp(prefix='new-', dir=into.parent))
        with tarfile.open(PACKED) as tar:
            tar.extractall(new, filter='data')
        try:
            new.rename(into)
        except OSError:     # somebody else was faster
            shutil.rmtree(new)
    return next(into.iterdir())


def fits(processor):
    """Whether the processor can run the packed compiler, by the text of /proc/cpuinfo."""
    return any('avx2' in line.split() for line in processor.splitlines() if line.startswith('flags'))


def main():
    task, crate, *words = [*sys.argv[1:], '', ''][:max(2, len(sys.argv) - 1)]
    if task not in ('build', 'check', 'test', 'run') or crate == '' and task in ('test', 'run'):
        print(__doc__)
        return 0 if task == 'help' else 2
    out = TOP / 'target/rattle'
    jobs = int(os.environ.get('JOBS', max(2, os.cpu_count() // 3)))
    fast = os.environ.get('FAST', 'yes' if task in ('build', 'run') else 'no') == 'yes'
    space = build.Workspace(build.Compiler(compiler(), out, jobs), TOP / 'kernel', TOP, fast=fast)
    if crate and crate not in space.names:
        raise build.Failed(f'there is no crate {crate} here, only {", ".join(space.names)}')
    names = [crate] if crate else space.names
    if task == 'test':
        return build.test(space, names, words, out)
    if task == 'run':
        build.run(space, crate, words, out)
    build.build(space, names, out, with_tests=task == 'check')
    return 0


if __name__ == '__main__':
    # Python unpacks without surprises since 3.11.4: `data_filter`.
    if (platform.system(), platform.machine()) != ('Linux', 'x86_64') or sys.version_info < (3, 11) or not hasattr(tarfile, 'data_filter'):
        sys.exit(f'Rattle needs Linux on x86-64, and this tool Python 3.11.4 or newer. This is {platform.system()} on {platform.machine()} with Python '
                 f'{platform.python_version()}. On Windows, Ubuntu in WSL is a Linux. With Rust, cargo builds everything: docs/start.md')
    import build
    build.start(main)
