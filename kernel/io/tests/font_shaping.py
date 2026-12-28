# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What HarfBuzz makes of lines of text, for `the_same_as_harfbuzz` in tests/font_shaping.rs.

    PYTHON io/tests/font_shaping.py io/out/shaped.txt      (a Python with uharfbuzz)

HarfBuzz is used as a finished program. The fonts are free ones; those that this computer doesn't have are left out:
Liberation, DejaVu, FreeFont, Carlito, Inter, Noto, Amiri, Loma, IPA, JetBrains Mono.
"""
import os
import random
import sys

import uharfbuzz as hb

T = '/usr/share/fonts/truetype/'
O = '/usr/share/fonts/opentype/'
LATIN = ['Avenue AVAVA To. fi ffi ffl flow Wave', 'e\u0301a\u0308A\u030A o\u0302\u0301 q\u0307\u0323 x\u0302', 'Tr\u00FCgerisch \u00C5ngstr\u00F6m \u01C4',
         'L\u2019\u00E9t\u00E9 1/2 (0) - -> => != :: www', 'n\u0303\u0301 j\u0301 i\u0307\u0301', 'f\u200Cfi f\u200Dfi Te\u00ADst']
GREEK = ['\u0391\u0392 \u03A4\u03BF \u1F04 \u03B1\u0313\u0301', '\u0413\u0410\u0423\u0414 \u0438\u0306 \u0423\u0306']
ARABIC = ['\u0627\u0644\u0633\u0644\u0627\u0645 \u0639\u0644\u064A\u0643\u0645', '\u0628\u0650\u0633\u0652\u0645\u0650 \u0627\u0644\u0644\u0651\u064E\u0647\u0650',
          '\u0645\u062D\u0645\u0651\u064E\u062F \u0644\u0622 \u0644\u0627\u064E', '\u0647\u200D \u0647\u200C\u0647 \u062A\u0640\u0640\u0645', '\u067E\u0686\u06AF\u06CC \u0623\u0647\u0644\u0627\u064B',
          '\u0627\u064E\u0651 \u0628\u0651\u064E\u0628\u0654 (\u0627\u0628\u062C)', '\u0641\u064A \u0644\u0645\u062D \u0633\u0645\u064A \u0646\u062C\u0645']
HEBREW = ['\u05E9\u05DC\u05D5\u05DD \u05E2\u05D5\u05DC\u05DD', '\u05E9\u05C1\u05B8\u05DC\u05D5\u05B9\u05DD', '\u05D1\u05BC\u05B0\u05E8\u05B5\u05D0\u05E9\u05C1\u05B4\u05D9\u05EA (\u05D0)', '\uFB2A\u05B8']
THAI = ['\u0E20\u0E32\u0E29\u0E32\u0E44\u0E17\u0E22', '\u0E19\u0E49\u0E33 \u0E01\u0E33 \u0E1B\u0E39\u0E48 \u0E17\u0E35\u0E48', '\u0E0D\u0E39 \u0E10\u0E38 \u0E1F\u0E49\u0E32']
SYRIAC = ['\u0710\u0712\u0713 \u0712\u0710 \u0715\u0710 \u0715\u0710\u0712 \u0718\u0710 \u0718\u0710\u0712 \u0710\u0710 \u0710\u0710\u0712', '\u072B\u0720\u0721\u0710 \u0725\u0720\u071D\u071F\u0718\u0722']
HANGUL = ['\uD55C\uAE00', '\u1112\u1161\u11AB\u1100\u1173\u11AF', '\u1100\u119E\u11AB']
FONTS = [
    (T + 'liberation/LiberationSans-Regular.ttf', LATIN + GREEK + HEBREW), (T + 'liberation/LiberationSerif-Italic.ttf', LATIN + GREEK + HEBREW),
    (T + 'dejavu/DejaVuSans.ttf', LATIN + GREEK + ARABIC + HEBREW), (T + 'dejavu/DejaVuSerif.ttf', LATIN + GREEK),
    (T + 'dejavu/DejaVuSansMono.ttf', LATIN[2:4] + ARABIC[:1]),
    (T + 'freefont/FreeSans.ttf', LATIN + GREEK + HEBREW + ARABIC), (T + 'freefont/FreeSerif.ttf', LATIN + GREEK + HEBREW + ARABIC + THAI),
    (T + 'crosextra/Carlito-Regular.ttf', LATIN + GREEK), (T + 'crosextra/Caladea-Regular.ttf', LATIN[:1] + LATIN[2:4]),
    (T + 'jetbrains-mono/JetBrainsMono-Regular.ttf', LATIN), (O + 'inter/Inter-Regular.otf', LATIN + GREEK),
    (O + 'inter/InterDisplay-BlackItalic.otf', LATIN + GREEK), (O + 'cantarell/Cantarell-Regular.otf', LATIN),
    (O + 'fonts-hosny-amiri/Amiri-Regular.ttf', ARABIC + LATIN[:1]), (O + 'fonts-hosny-amiri/Amiri-BoldItalic.ttf', ARABIC),
    (T + 'noto/NotoNaskhArabic-Regular.ttf', ARABIC), (T + 'noto/NotoSansArabic-Bold.ttf', ARABIC),
    (T + 'noto/NotoKufiArabic-Regular.ttf', ARABIC), (T + 'noto/NotoNastaliqUrdu-Regular.ttf', ARABIC),
    (T + 'noto/NotoSansHebrew-Regular.ttf', HEBREW), (T + 'noto/NotoSerifHebrew-Bold.ttf', HEBREW), (T + 'noto/NotoRashiHebrew-Regular.ttf', HEBREW),
    (T + 'noto/NotoSansThai-Regular.ttf', THAI), (T + 'noto/NotoSerifThai-Regular.ttf', THAI), (O + 'tlwg/Loma.otf', THAI + LATIN[:1]),
    (T + 'noto/NotoSans-Regular.ttf', LATIN + GREEK), (T + 'noto/NotoSerif-Italic.ttf', LATIN + GREEK),
    (T + 'noto/NotoSansSyriac-Regular.ttf', SYRIAC), (T + 'noto/NotoSansNKo-Regular.ttf', ['\u07D2\u07DE\u07CF \u07CA\u07EB\u07D3\u07F2\u07DC']),
    (T + 'noto/NotoSansAdlam-Regular.ttf', ['\U0001E900\U0001E92D\U0001E924\U0001E922\U0001E925 \U0001E92B\U0001E944\U0001E925']),
    (T + 'noto/NotoSansMongolian-Regular.ttf', ['\u182E\u1823\u1829\u182D\u1823\u182F']),
    (T + 'noto/NotoSansThaana-Regular.ttf', ['\u078B\u07A8\u0788\u07AC\u0780\u07A8']),
    (T + 'noto/NotoSansLao-Regular.ttf', ['\u0E9E\u0EB2\u0EAA\u0EB2\u0EA5\u0EB2\u0EA7 \u0E99\u0EC9\u0EB3']),
    (O + 'ipafont-gothic/ipagp.ttf', ['\u65E5\u672C\u8A9E AVA fi', '\u304B\u3099\u304D']),
    (T + 'wqy/wqy-zenhei.ttc', ['\u4E2D\u6587 AV']), (O + 'unifont/unifont.otf', HANGUL[:1]),
]


def lines(out, path, words, features=None, language=None, down=False, place=None):
    face = hb.Face(hb.Blob.from_file_path(path))
    font = hb.Font(face)
    font.scale = (face.upem * 64, face.upem * 64)
    font.set_variations(place or {})
    for word in words:
        b = hb.Buffer()
        b.add_str(word)
        b.guess_segment_properties()
        if down:
            b.direction = 'ttb'
        if language:
            b.language = language
        b.flags = hb.BufferFlags.REMOVE_DEFAULT_IGNORABLES
        hb.shape(font, b, features or {})
        x, y, row = 0, 0, []
        for info, p in zip(b.glyph_infos, b.glyph_positions):
            row.append('%d %g %g' % (info.codepoint, (x + p.x_offset) / 64, (y + p.y_offset) / 64))
            x, y = x + p.x_advance, y + p.y_advance
        said = ','.join('%s=%d' % x for x in (features or {}).items()) or '-'
        out.write('%s|%s|%s|%s|%s|%g|%s|%s\n' % (path, ' '.join('%x' % ord(c) for c in word), b.direction, said, language or '-',
                                             (y if down else x) / 64, ' '.join(row),
                                             ','.join('%s=%g' % x for x in (place or {}).items()) or '-'))


def made_up(seed, alphabet, count):
    r = random.Random(seed)
    return [''.join(r.choice(alphabet) for _ in range(r.randint(2, 9))) for _ in range(count)]


with open(sys.argv[1], 'w', encoding='utf-8') as out:
    for path, words in FONTS:
        if not os.path.exists(path):
            print('left out:', path)
            continue
        lines(out, path, words)
        name = os.path.basename(path)
        known = set(hb.Face(hb.Blob.from_file_path(path)).unicodes)
        letters = [c for c in map(chr, sorted(known)) if c.isalpha() or c in "'-.,()/"]
        latin = [c for c in letters if ord(c) < 0x250]
        if any(w in words for w in LATIN):
            lines(out, path, made_up(name, latin, 60))
        if ARABIC[0] in words and len(words) > 3:
            arabic = [c for c in map(chr, range(0x621, 0x64B)) if ord(c) in known] + ['\u064E', '\u0650', '\u0651', '\u0652']
            lines(out, path, made_up(name + 'a', arabic, 80))
        if HEBREW[0] in words:
            hebrew = [chr(c) for c in range(0x5D0, 0x5EB)] + [chr(c) for c in range(0x5B0, 0x5BD) if c in known]
            lines(out, path, made_up(name + 'h', hebrew, 60))
        if SYRIAC[0] in words:
            lines(out, path, made_up(name + 's', [chr(c) for c in range(0x710, 0x72D) if c in known], 80))
        if THAI[0] in words:
            lines(out, path, made_up(name + 't', [chr(c) for c in range(0xE01, 0xE31)] + ['\u0E34', '\u0E48', '\u0E38'], 40))
    inter = O + 'inter/Inter-Regular.otf'
    for features in ({'kern': 0}, {'calt': 0}, {'ss01': 1}, {'cv05': 1}, {'case': 1}, {'frac': 1}, {'tnum': 1, 'zero': 1}, {'sups': 1}):
        lines(out, inter, ['(A-B) 1/2 100 -> llI', 'Avenue 0123'], features)
    lines(out, T + 'liberation/LiberationSans-Regular.ttf', LATIN[:1], {'liga': 0})
    lines(out, T + 'dejavu/DejaVuSans.ttf', ['\u0431\u0433\u0434 \u0442'], None, 'sr')
    for path in (O + 'ipafont-gothic/ipag.ttf', O + 'ipafont-gothic/ipagp.ttf'):
        lines(out, path, ['\u65E5\u672C\u8A9E', '\u3001\u300C\u30FC\u300D\u3002', '\u304B\u3099\u3041'], None, None, True)
    lines(out, T + 'liberation/LiberationSans-Regular.ttf', LATIN[:1] + LATIN[3:4], None, None, True)
    for path, places in ((T + 'inter-vf/InterVariable.ttf', ({'wght': 250}, {'wght': 830, 'opsz': 20}, {'opsz': 32, 'wght': 555})),
                         (O + 'cantarell/Cantarell-VF.otf', ({'wght': 150}, {'wght': 777}))):
        if os.path.exists(path):
            for place in places:
                lines(out, path, LATIN + made_up('v', 'AVTWYaeov.,-', 30), None, None, False, place)
