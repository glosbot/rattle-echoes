# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sketch, a point on a curve: the curve is held, the point comes onto it by the shortest way."""
from math import cos, radians, sin

from judge import Case
from occt import Refused
from OCP.Geom import Geom_BSplineCurve, Geom_Ellipse
from OCP.GeomAPI import GeomAPI_Interpolate, GeomAPI_ProjectPointOnCurve
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_HArray1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

NO = 'OpenSCAD measures nothing but volumes and has no splines'


def pnt(p):
    return gp_Pnt(p[0], p[1], 0)


def spline(poles, degree, knots, times, closed=False):
    """A spline with these knots, each with how often it counts."""
    points = TColgp_Array1OfPnt(1, len(poles))
    for i, p in enumerate(poles):
        points.SetValue(i + 1, pnt(p))
    ks, ms = TColStd_Array1OfReal(1, len(knots)), TColStd_Array1OfInteger(1, len(knots))
    for i, (k, m) in enumerate(zip(knots, times)):
        ks.SetValue(i + 1, k)
        ms.SetValue(i + 1, m)
    return Geom_BSplineCurve(points, ks, ms, degree, closed)


def curve(p):
    if p.kind == 'ellipse':
        a = radians(p.angle)
        return Geom_Ellipse(gp_Ax2(pnt(p.centre), gp_Dir(0, 0, 1), gp_Dir(cos(a), sin(a), 0)), *p.radii)
    if p.kind == 'fitted':
        knots = sorted(set(p.knots))
        return spline(p.poles, 5, knots, [p.knots.count(k) for k in knots])
    n, d = len(p.poles), p.degree
    if p.kind == 'closed':
        return spline(p.poles, d, list(range(n + 1)), [1] * (n + 1), True)
    return spline(p.poles, d, list(range(n - d + 1)), [d + 1] + [1] * (n - d - 1) + [d + 1])


def nearest(c, at):
    found = GeomAPI_ProjectPointOnCurve(pnt(at), c)
    places = [found.Point(i + 1) for i in range(found.NbPoints())]
    places += [c.Value(c.FirstParameter()), c.Value(c.LastParameter())]
    return min(places, key=lambda q: q.Distance(pnt(at)))


def on(p):
    place = nearest(curve(p), p.at)
    return {'x': place.X(), 'y': place.Y(), 'way': place.Distance(pnt(p.at))}


def through(p):
    points = TColgp_HArray1OfPnt(1, len(p.points))
    for i, q in enumerate(p.points):
        points.SetValue(i + 1, pnt(q))
    try:
        made = GeomAPI_Interpolate(points, False, 1e-7)
        made.Perform()
    except Exception as error:
        raise Refused('Interpolate: %s' % error) from None
    if not made.IsDone():
        raise Refused('Interpolate finds no curve')
    return made.Curve()


WAVE = [[0, 0], [8, 12], [17, -9], [26, 14], [35, 1]]
RING = [[20, 0], [11, 14], [-9, 13], [-21, 1], [-10, -12], [12, -13]]


def case(name, why, **given):
    return Case(name, why, given, occt=on, no_scad=NO)


# What our kernel makes of these points: the curve itself is compared elsewhere, here only the place on it.
FITTED = {
    'open': dict(
        kind='fitted', closed=0, points=[[0.0, 0.0], [8.0, 7.0], [17.0, -2.0], [25.0, 6.0], [33.0, 1.0]],
        poles=[[0.0, 0.0], [0.31032022325208825, 0.9210783611418856], [0.9340903694139567, 2.63058617680308],
            [1.879134765895019, 4.796898694065652], [3.1580482868692132, 6.886190069078292], [4.787776409894275,
            8.173927074652445], [6.446763942838436, 8.196065270666182], [8.130735729535484, 7.095513409478118],
            [9.83185510818618, 5.1395998164301435], [11.537829897079854, 2.752739181192554],
            [13.234698072053956, 0.42587444529348684], [14.909273136694644, -1.3625249475614591],
            [16.551867352268847, -2.2339500994718677], [18.158639805667654, -1.9855134492869067],
            [19.735054475858522, -0.6996171581994721], [21.294165460363306, 1.305168130085637],
            [22.853097488177923, 3.5786643351076877], [24.430093632292852, 5.625656826799766],
            [26.041639258419835, 6.990607018294741], [27.698837027726448, 7.362888949555018],
            [29.407458522319054, 6.5780005369119054], [30.81742728137081, 4.966888859128313],
            [31.899273648690027, 3.199867719251994], [32.63129317614735, 1.7745111909195135], [33.0, 1.0]],
        knots=[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6,
            0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
    'ring': dict(
        kind='fitted', closed=1, points=[[20.0, 0.0], [11.0, 14.0], [-9.0, 13.0], [-21.0, 1.0], [-10.0, -12.0], [12.0, -13.0]],
        poles=[[20.0, 0.0], [19.980505250127553, 0.7008994894507347], [19.856103768338414, 2.1083139844964283],
            [19.41513645990585, 4.217649360830946], [18.33917442553096, 6.947444749839541], [16.27855529296614,
            10.021777354361632], [13.625286082470149, 12.576325819272176], [10.508549998334773,
            14.467275865800433], [7.042107047908809, 15.611631017804203], [3.310012104392065,
            16.002569282974914], [-0.6112656976421889, 15.686484102256927], [-4.635832757972093,
            14.745666894740118], [-8.648629618325963, 13.278958549614446], [-12.488188713030155,
            11.384275644505403], [-15.923859240479224, 9.138626411976581], [-18.694097873051973,
            6.605736541369344], [-20.55112425862218, 3.8464866576177896], [-21.303116289234723,
            0.9282919790080446], [-20.85871397926578, -2.0648062160221383], [-19.269346254909273,
            -5.0227194557715436], [-16.68901881683005, -7.8201322848122565], [-13.336522662921752,
            -10.326834477826731], [-9.458435520979052, -12.418003862870693], [-5.290132750850013,
            -13.98504805325645], [-1.02412468728215, -14.945017789871986], [3.1774122175004784,
            -15.240821763376944], [7.1757285503738295, -14.842713591976823], [10.846033232472648,
            -13.749756323961755], [14.070615986421606, -11.991370358454205], [16.72763305400182,
            -9.629972259849925], [18.69788841658229, -6.759996461396957], [19.645331737607517,
            -4.155878683244492], [19.97307226757311, -2.0970829522079844], [20.01949474987245,
            -0.700899489450738], [20.0, 0.0]],
        knots=[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.03333333333333333, 0.06666666666666667, 0.1, 0.13333333333333333,
            0.16666666666666666, 0.2, 0.23333333333333334, 0.26666666666666666, 0.3, 0.3333333333333333,
            0.36666666666666664, 0.4, 0.43333333333333335, 0.4666666666666667, 0.5, 0.5333333333333333,
            0.5666666666666667, 0.6, 0.6333333333333333, 0.6666666666666666, 0.7, 0.7333333333333333,
            0.7666666666666667, 0.8, 0.8333333333333334, 0.8666666666666667, 0.9, 0.9333333333333333,
            0.9666666666666667, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
}


CASES = [
    case('cubic', 'A point beside the middle of a spline that five points pull.',
         kind='open', degree=3, poles=WAVE, at=[15, 6]),
    case('behind_the_end', 'The nearest place is the end of the spline: the point may not run on beyond it.',
         kind='open', degree=3, poles=WAVE, at=[43, 5]),
    case('before_the_start', 'The same at its beginning, from a slant.',
         kind='open', degree=3, poles=WAVE, at=[-6, 3]),
    case('parabolas', 'Degree 2: the curve bends in jumps.', kind='open', degree=2, poles=WAVE, at=[20, 9]),
    case('degree_five', 'Degree 5 without inner knots besides one.',
         kind='open', degree=5, poles=WAVE + [[44, 9], [50, 0]], at=[31, 0]),
    case('straight', 'Degree 1 is a polyline: the nearest place lies on a piece of it.',
         kind='open', degree=1, poles=WAVE, at=[5, 14]),
    case('closed_ring', 'A closed spline has no ends, and its seam is a place like any other.',
         kind='closed', degree=3, poles=RING, at=[24, 1]),
    case('inside_a_ring', 'From inside, where several places are nearly as near.',
         kind='closed', degree=3, poles=RING, at=[0.5, 0.2]),
    case('far_away', 'A hundred metres from the origin, where numbers lose digits.',
         kind='open', degree=3, poles=[[x + 100000, y - 70000] for x, y in WAVE], at=[100015, -69994]),
    case('tiny', 'A spline of a hundredth of a millimetre.',
         kind='open', degree=3, poles=[[x / 4000, y / 4000] for x, y in WAVE], at=[0.004, 0.002]),
    case('huge', 'A spline of 350 metres and a point a hundredth of a millimetre beside its start.',
         kind='open', degree=3, poles=[[x * 10000, y * 10000] for x, y in WAVE], at=[0.01, 0]),
    case('already_there', 'The point lies in the start already: nothing moves.',
         kind='open', degree=3, poles=WAVE, at=[0, 0]),
    case('ellipse', 'The nearest place on an ellipse that stands aslant.',
         kind='ellipse', centre=[3, 4], angle=25, radii=[15, 6], at=[14, 17]),
    case('fitted', 'A curve through points, between two of them.', at=[13, 10], **FITTED['open']),
    case('fitted_behind_the_end', 'Beyond the last point of a curve through points.', at=[41, 3], **FITTED['open']),
    case('fitted_ring', 'A closed curve through points.', at=[-18, 14], **FITTED['ring']),
    Case('doubled_point', 'A curve through points of which two lie on one another does not exist.',
         dict(kind='doubled', points=[[0, 0], [10, 5], [10, 5], [20, 0]], at=[5, 5]), occt=through, refused=True),
]
