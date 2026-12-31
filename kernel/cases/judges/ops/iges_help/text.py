# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes IGES files entry by entry, for the kinds that OpenCascade does not write. The numbers stand as they are in the
standard, IGES 5.3, so that a file says what its case means and not what a program makes of it."""


def number(value):
    if isinstance(value, str):
        return '%dH%s' % (len(value), value)
    return str(value) if isinstance(value, int) else repr(float(value)).replace('e', 'E')


class File:
    def __init__(self, unit=2, name='MM', scale=1.0):
        self.entries, self.words = [], []
        self.about = ['', '', 'case', 'case.igs', 'cases', 'cases', 32, 38, 6, 308, 15, 'case', scale, unit, name, 1, 0.1,
                      '20260101.120000', 1e-7, 1000.0, '', '', 11, 0]

    def add(self, kind, *words, form=0, place=0, inner=False):
        """Adds an entry and gives back its number. `inner` says that it is a part of others and no shape of its own."""
        self.entries.append((kind, form, place, '00010000' if inner else '00000000'))
        self.words.append(','.join([str(kind)] + [number(w) for w in words]) + ';')
        return 2 * len(self.entries) - 1

    def matrix(self, rows):
        """Three rows of four numbers."""
        return self.add(124, *[x for row in rows for x in row], inner=True)

    def text(self):
        def cut(text, width):
            # A word is not divided between two lines, only a text may be
            lines, line = [], ''
            for word in text.replace(',', ',\0').replace(';', ';\0').split('\0'):
                if len(line) + len(word) > width:
                    lines.append(line)
                    line = ''
                line += word
            return lines + [line] if line else lines
        out = ['%-72sS%7d' % ('Made by hand', 1)]
        head = '1H,,1H;,' + ','.join(number(w) if w != '' else '' for w in self.about[2:]) + ';'
        head = cut(head, 72)
        out += ['%-72sG%7d' % (line, i + 1) for i, line in enumerate(head)]
        records, at = [], 1
        for i, words in enumerate(self.words):
            lines = cut(words, 64)
            records += [(line, 2 * i + 1) for line in lines]
            kind, form, place, status = self.entries[i]
            first = [kind, at, 0, 0, 0, 0, place, 0]
            out.append(''.join('%8d' % x for x in first) + '%8s' % status + 'D%7d' % (2 * i + 1))
            out.append(''.join('%8d' % x for x in (kind, 0, 0, len(lines), form)) + ' ' * 32 + 'D%7d' % (2 * i + 2))
            at += len(lines)
        out += ['%-64s%8dP%7d' % (line, owner, i + 1) for i, (line, owner) in enumerate(records)]
        out.append('S%7dG%7dD%7dP%7d' % (1, len(head), 2 * len(self.entries), len(records)) + ' ' * 40 + 'T%7d' % 1)
        return '\n'.join(out) + '\n'
