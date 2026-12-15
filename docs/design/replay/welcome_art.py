"""Editable sample cover for Night Shift. Artwork is local to the #103 draft."""
from random import Random


def path(clone, at, parent, name, loops, *, outline=False):
    """One FigCraft vector can contain several paths sharing a paint."""
    xs, ys = zip(*(point for loop in loops for point in loop))
    x, y = min(xs), min(ys)
    obj = at(clone(39361 if outline else 4158, parent), x, y)
    obj.update(name=name, width=max(xs)-x, height=max(ys)-y)
    verts, edges, rings = [], [], []
    for loop in loops:
        # Keep overlapping silhouettes filled where their edges cross.
        if not outline and sum(x*y2-x2*y for (x,y),(x2,y2) in zip(loop,loop[1:]+loop[:1])) < 0:
            loop = loop[::-1]
        start = len(verts)
        ids = []
        for px, py in loop:
            verts.append(dict(x=px-x, y=py-y, radius=0.0))
        for i in range(len(loop)-int(outline)):
            ids.append(len(edges))
            edges.append(dict(a=start+i, b=start+(i+1) % len(loop), ta=[0, 0], tb=[0, 0]))
        rings.append(ids)
    regions = [] if outline else [dict(loops=rings, winding="nonZero")]
    obj["network"] = dict(vertices=verts, segments=edges, regions=regions)
    return obj


def cover(clone, at, parent, width):
    # Fixed aspect ratio. Keep the image separate from the admin's editable copy.
    scale = width / 920
    rng = Random(103)
    frame = at(clone(43874, parent, empty=True), 0, 0)
    frame.update(name="Cover image · Night Shift radio at dusk", width=width, height=232*scale)
    frame["corners"]["radii"] = [12]*4

    def fill(obj, color):
        obj.pop("bound", None)
        obj["fills"] = [dict(type="solid", visible=True, opacity=1, blend="normal",
                             color=dict(zip("rgb", (int(color[i:i+2], 16)/255 for i in (0, 2, 4))), a=1))]

    def shape(title, color, *loops):
        scaled = [[(round(x*scale, 2), round(y*scale, 2)) for x, y in loop] for loop in loops]
        fill(path(clone, at, frame, title, scaled), color)

    def rect(x, y, w, h):
        return [(x,y), (x+w,y), (x+w,y+h), (x,y+h)]

    def disc(name, color, x, y, r):
        obj = at(clone(43845, frame), (x-r)*scale, (y-r)*scale)
        obj.update(name=name, width=2*r*scale, height=2*r*scale)
        fill(obj, color)

    def star(x, y, r):
        return [(x,y-r), (x+.2*r,y-.2*r), (x+.8*r,y), (x+.2*r,y+.2*r),
                (x,y+r), (x-.2*r,y+.2*r), (x-.8*r,y), (x-.2*r,y-.2*r)]

    fill(frame, "202645")
    for y, color in [(18,"2a2d52"), (36,"38375e"), (50,"514065"), (63,"714968"),
                     (75,"93536b"), (87,"be606f"), (99,"e47975"), (112,"fb9878"),
                     (126,"ffb589"), (149,"655379"), (166,"4a4b6f"), (197,"303b5c")]:
        shape("Twilight", color, rect(0, y, 920, 232-y))
    shape("Starlight", "ffe3c1", *[star(rng.randint(15,905), rng.randint(5,71), rng.choice((1,1,2))) for _ in range(55)],
          star(361,22,5), star(738,33,4), star(112,41,4))
    shape("Meteor", "ffd4b4", [(425,46), (481,22), (427,48)])
    disc("Sun", "ffdb9b", 589, 104, 60)
    shape("Low clouds", "fc947c", [(463,110),(557,106),(625,108),(675,110)],
          [(530,118),(648,115),(707,119)], [(551,125),(648,123),(649,126)])
    shape("Far shore", "8e5375", [(0,117),(211,71),(335,110),(395,83),(445,109),(467,101),(550,134),
          (613,142),(679,120),(705,115),(775,73),(920,121),(920,150),(0,150)])
    shape("Peaks", "594770", [(0,109),(93,57),(217,108),(278,80),(298,93),(308,89),(390,123),
          (427,119),(496,144),(537,151),(0,151)],
          [(641,149),(720,115),(744,117),(826,57),(852,68),(920,36),(920,151)])
    shape("Afterglow", "ba697f", [(278,80),(300,92),(308,89),(390,123),(327,106),(315,108)],
          [(826,57),(802,90),(800,81),(744,117)])
    shape("Inlet", "34395d", [(0,54),(115,110),(145,104),(297,142),(338,139),(466,157),(0,157)],
          [(920,67),(752,135),(727,131),(666,155),(920,155)])
    shape("Sun on water", "ffa781", *[rect(589+rng.randint(-18,18)-w/2,y,w,2)
          for y,w in [(151,74),(155,51),(159,85),(165,35),(170,67),(174,24),(181,43),(189,18),(194,55),(202,24),(213,14)]])
    shape("Ripples", "88729a", *[rect(rng.randrange(410,750),rng.randrange(155,228),rng.randrange(7,53),1) for _ in range(32)])
    night = "151f38"
    shape("Headlands", night, [(0,90),(110,132),(143,136),(226,133),(317,157),(352,158),
          (402,175),(421,176),(462,192),(522,208),(545,232),(0,232)],
          [(920,118),(790,156),(734,173),(693,176),(766,182),(815,195),(920,207)])
    # Studio, lit windows, aerial and guy wires.
    shape("Radio studio", night, rect(211,107,91,44),[(192,113),(225,87),(293,87),(318,113)],
          rect(283,81,8,19),[(165,136),(184,38),(196,136),(190,136),(183,58),(171,136)],
          [(115,140),(184,45),(120,139)],[(184,45),(228,119),(223,117)])
    shape("Studio roof", "865070", [(225,88),(292,88),(313,110),(246,110)])
    shape("Window light", "ffce8c", *[rect(x,116,9,14) for x in [216,229,251,263,279,291]])
    disc("Beacon", "ff805e", 184, 37, 5)
    disc("Lamp", "ffe0b2", 184, 37, 2)
    shape("Signal", "ffb395", *[[(184+d*r,37-r*.65),(184+d*(r+3),37-r*.45),
          (184+d*(r+5),37),(184+d*(r+3),37+r*.45),(184+d*r,37+r*.65),
          (184+d*(r+1),37+r*.4),(184+d*(r+2),37),(184+d*(r+1),37-r*.4)]
          for d in [-1,1] for r in [10,19]])
    def fir(x, y, h):
        half = [(x+sign*h*f,y-h*j) for sign in (1,-1) for f,j in
                ([(.10,.52),(.05,.56),(.15,.26),(.08,.31),(.20,0)] if sign>0 else
                 [(.20,0),(.08,.31),(.15,.26),(.05,.56),(.10,.52)])]
        return [(x,y-h)]+half
    shape("Pines", night, *[fir(x,y,h) for x,y,h in [
        (8,158,142),(49,151,99),(86,151,73),(130,158,52),(155,157,35),(339,175,58),
        (365,172,30),(807,173,62),(824,172,42),(856,177,94),(904,170,129)]])
    shape("Near shore", "10192c", [(0,154),(122,165),(171,190),(261,192),(318,204),(437,232),(0,232)],
          [(920,154),(841,173),(797,201),(709,211),(635,232),(920,232)],
          fir(895,221,129),fir(770,221,61),fir(824,214,95),fir(43,213,130),fir(104,203,87))
    return frame
