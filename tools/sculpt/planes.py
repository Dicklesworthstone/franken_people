"""Sculpt the facial planes with smooth paired strokes in millimetres."""
from functools import lru_cache
from math import exp, hypot
from .engine import between

# Centre (absolute transverse distance, depth, height), half lengths,
# outward spread per side and projection towards the front.
STROKES=(
    (57,-10,1733,25,63,41,2.06,.48),  # parietal
    (65,-27,1693,21,40,28,.76,.75),   # temple
    (30,-75,1730,39,43,26,.58,-.54),
    (0,-82,1702,26,46,22,0,-2.83),
    (38,-77,1702,23,35,8,.62,-1.),
    (52,-55,1699,14,29,12,1.05,1.92),
    (0,-90,1688,15,35,13,0,-1.6),
    (0,-100,1667,9,39,14,0,.73),  # bridge
    (9,-89,1663,6,31,16,-.02,.77),
    (0,-108,1650,10,30,9,0,.65),
    (7,-103,1649,4.8,29,8,-.06,.69),
    (0,-98,1643,7,23,6.8,0,1.98),
    (15,-93,1647,8,23,10,.1,.31),
    (13,-94,1641,8,28,5,0,.42),
    (0,-90,1632,12,22,7.6,0,.94),  # philtrum
    (19,-86,1634,17,39,18,.16,.99),
    (24,-78,1671,18,22,8,-.32,-.58),
    (40,-75,1660,18,28,18,-1.88,-2.95),
    (58,-42,1661,22,49,24,3.15,-1.8),
    (63,0,1649,22,32,34,2.07,.04),
    (44,-67,1636,15,26,19,.28,-.29),
    (33,-82,1630,13,25,24,0,-.81),
    (25,-82,1618,14,29,13,.53,-2.58),  # commissure
    (0,-94,1619,23,30,16,0,-.09),
    (0,-96,1623,16,25,6,0,-.44),
    (0,-96,1613,16,25,6,0,-.2),
    (0,-90,1604,21,25,7,0,.8),
    (0,-87,1590,24,35,18,0,-.35),  # mental eminence
    (17,-88,1589,16,41,14,.66,-.01),
    (28,-84,1599,13,23,18,.45,-.35),
    (42,-61,1592,19,36,21,-.31,-.22),
    (49,-51,1616,17,46,22,.84,-.66),
    (53,-12,1606,25,40,24,-.43,.31), # angle and ramus
    (57,-9,1625,20,47,28,1.41,.16),
    (0,-76,1576,29,34,11,0,.57)
)


def sculpt(x,y,z):
    r=hypot(x,1.)
    active=between(z,1566.5,1579.)*between(z,1783.,1744.)
    # Give the eyelids their own chart around the corneal cap.
    socket=orbital_mask(r,y,z)
    w=active*(1.-socket)
    if not w:return finish(x,y,z)
    a=b=0.
    for u,v,h,dx,dy,dz,spread,depth in STROKES:
        if abs(z-h)>dz*3.9:continue
        d=exp(-((r-u)/dx)**2-((y-v)/dy)**2-((z-h)/dz)**2)
        a+=spread*d
        b+=depth*d
    return finish(x+x/hypot(x,7.)*a*w,y-b*w,z)

# Limits of each plane are defined in its own oblique coordinates.
# Column order is the same as STROKES with two extra slopes (dx/dz,
# dz/dx) before the two displacements.
PLANES=(
    (18.7,-93,1646,3.3,15,5,-0.14,0,0,-0.1655),  # alar furrow
    (12.7,-95,1642,5.1,19,3,-0.08,0.12,0,-0.74),  # base
    (20.1,-90,1642,8.2,18,9,0,0.2,0,-0.35),  # buttress
    (0,-104,1643,7,23,6.2,0,0,0,1.14),  # columella
    (2.7,-107,1651,8.3,24,7.4,0,0,0,-1.8),  # bulb
    (4.8,-105,1647,4.4,17,6,0,0,0,0.5261),  # bulb lower
    (8.6,-102,1650,4.8,19,6.8,0,0,0,1.72),  # dome
    (11.6,-94,1650,3.3,19,6,-0.29,0,0,0.87),  # crus
    (8.6,-97,1664,7.3,21,13,-0.14,0,0,1.06),  # nasal wall
    (1,-101,1667,8,24,15,0,0,0,-1.12),  # dorsum
    (0,-93,1683,9,27,14,0,0,0,1.42),  # root
    (15.7,-86,1660,6.4,19,13,-0.27,0,0,-1.78),  # insertion
    (0,-92,1631,6,18,8,0,0,0,1.58),  # philtrum
    (5.1,-91,1631,3.2,24,6.3,-0.1,0,0,0.17),  # columns
    (12,-93,1631,10,17,7,0,0,0,1.4),  # pillow
    (0,-96,1621.9,19,16,4,0,-0.06,0,0.96),  # upper lip
    (9.8,-92,1622,10,17,3.3,0,-0.1,0,1.07),  # vermilion
    (11,-90,1618.6,8.6,21,1.7,0,-0.09,0,-1.51),  # fissure
    (0,-95,1619,24,29,14,0,0,0,0.29),  # mouth
    (0,-96,1613.8,21,23,4.6,0,0,0,-2.08),  # lower lip
    (11,-94,1613,10,24,4.6,0,0.08,0,-0.73),  # lower pillows
    (2,-94,1611,16,19,3,0,0.05,0,2.5),  # lower roll
    (21,-88,1617,6.8,23,7,0,0,0,-2.36),  # lip wing
    (25.8,-85,1618,6,19,5,0,-0.14,0,0.35),  # corners
    (0,-92,1606,21,27,5.8,0,-0.09,0,0.21),  # chin furrow
    (0,-95,1592,21,28,14,0,0,0,0.64),  # chin peak
    (0,-95,1588,4,19,8.4,0,0,0,0.38),  # cleft
    (16,-89,1592,16,32,14,0,0.1,0,-2.35),  # mental plane
    (0,-79,1576,26,36,12,0,0.13,0,-1.12),  # under chin
    (20,-86,1608,9.4,23,9,-0.51,0,0,1.14),  # depressor
    (30,-79,1598,14,32,16,0.14,0,0,1.20),  # side chin
    (41,-69,1634,16,32,23,.21,.12,0,1.16),  # buccal fat pad
    (27,-82,1612,4.3,22,11,0.21,0,0,0.4902),  # dimple
    (33,-81,1634,10,26,15,-0.38,0,0,-2.14),  # cheek pad
    (25,-85,1640,4.6,26,13,-0.48,0,0,0.23),  # smile fold
    (32,-78,1622,4.4,28,13,-0.16,0,0,0.14),  # crease tail
    (35.4,-76,1609,5,29,14,0.16,0,0,1.46),  # lateral fold
    (18,-92,1636,14,23,17,0,-0.18,0,-1.93),  # muzzle
    (32,-84,1657,19,29,19,0,0.35,0,-7.42),  # cheek
    (48,-73,1668,14,28,18,0,0.34,0,-2.2),  # cheek rim
    (45,-72,1650,16,29,11,0,.51,0,1.48),  # lower malar slope
    (52,-56,1632,13,29,16,0,0.52,0,0.2797),  # hollow
    (32,-84,1676,15,24,7,0,0.02,0,-1.42),  # suborbital
    (31,-81,1681,12,19,2.7,0,-0.05,0,-0.68),  # under lid
    (26,-82,1675,12.3,22,3.7,0,-0.45,0,0.44),  # valley
    (47.5,-70,1684,8,20,8,0,0,0,-1.67),  # orbit outer
    (18,-89,1698,12,19,7,0,-0.11,0,.56),  # brow inner
    (35,-86,1700,16,23,8,0,0.09,0,1.51),  # brow arch
    (48,-74,1698,11,23,7,0,-0.34,0,1.49),  # brow tail
    (9,-90,1702,6.5,22,11,0.18,0,0,0.01),  # frown
    (22,-87,1720,32,39,26,0,0,0,2.18),  # forehead
    (51,-62,1721,16,32,21,0,0,0,1.97),  # lateral forehead
    (21,-88,1588,15,35,15,0,0.29,-0.63,0),  # chin corner
    (36,-74,1597,17,33,18,0,0,0.13,0),  # lower jaw
    (54,-15,1601,19,37,16,0,0,-2.43,0),  # jaw angle
    (49,-54,1614,17,37,23,0,0,-0.46,0),  # jaw edge
    (57,-31,1623,15,29,27,-0.06,0,-0.27,0),  # masseter
    (56,-48,1662,19,33,18,0,0,1.56,0),  # zygomatic
    (63,-10,1655,21,42,28,0,0,0.6157,0),  # lateral
    (62,-43,1698,19,38,22,0,0,1.69,0),  # temple
    (8.5,-104,1650,8,21,8,0,0,1.31,0),  # dome width
    (16.1,-98,1646,7,19,9,0,0,-0.18,0),  # wing width
    (58,-22,1732,28,54,39,0,0,0.59,0),  # forehead width
)
LAYERS=tuple((c-3.61*dz-abs(rise)*dx*4,c+3.61*dz+abs(rise)*dx*4,*row)
             for row in PLANES for _,_,c,dx,_,dz,_,rise,_,_ in (row,))


def orbital_mask(r,y,z):
    # The socket fades along the arc of the malar pad. A fixed height
    # cutoff would score a horizontal channel below both lower lids.
    u=r-32.1
    v=z-1688.3-.13*u
    return between(hypot(u*.43,v),14.1,7.6)*between(y,-33.,-60.)


def finish(x,y,z):
    r=hypot(x,1.)
    w=between(z,1566.5,1579.)*between(z,1783.,1744.)
    w*=1.-orbital_mask(r,y,z)
    if not w:return x,midface(abs(x),y,z)
    a=b=0.
    for low,high,cx,cy,cz,dx,dy,dz,lean,rise,spread,depth in LAYERS:
        if z<low or z>high:continue
        u=r-cx
        v=z-cz
        d=((u-v*lean)/dx)**2+((y-cy)/dy)**2+((v-u*rise)/dz)**2
        if d>=13.:continue
        h=exp(-d)
        a+=h*spread
        b+=h*depth
    x+=x/hypot(x,7.)*a*w
    # Let the leading edge of the masseter turn back into the angle.
    # The lip's own chart begins and ends on the fixed oral plane.
    y=midface(abs(x),y-b*w,z)
    jaw=between(z,1569.,1582.)*between(z,1645.,1621.)*between(y,-4.,-45.)
    if jaw:
        plane=1.-between(r,46.,31.)*between(z,1596.,1607.)
        chin=between(z,1608.,1596.)*exp(-((z-1590.)/17.)**2)
        y+=jaw*(1.47*chin*exp(-(x/18.)**2)
                +.82*plane*exp(-((r-44.)/17.)**2-((z-1602.)/21.)**2))
        x-=x/hypot(x,6.)*jaw*plane*(1.46*exp(-((r-24.)/17.)**2-((z-1597.)/22.)**2)
               +.84*exp(-((r-46.)/19.)**2-((z-1607.)/19.)**2))
    return x,y


# Uniform cubic B-spline control lattice, in mm. One section every 8 mm
# from z=1616, one spoke every 8 mm from x=10. Values are anterior
# depths. The high point passes outwards and upwards along the cheekbone.
# The cheek pad falls off over the lower, narrower part of the maxilla.
MALAR=(
    (96,93,87,81,73,62,46,17),
    (95,93,86,81,73,62,47,18),
    (94,91,87,82,74,63,49,20),
    (95,92,88,83,75,64,51,23),
    (97,94,89,84,76,66,54,28),
    (96,92,89,84,77,68,58,34),
    (95,91,88,85,80,71,61,40),
    (91,86,85,84,80,72,62,43),
    (87,80,81,81.4,77.5,70.5,61,43),
    (85,78,78,78,74,67,59,42),
    (92,89,87,84,79,69,60,43),
    (94,94,92,89,83,75,64,44),
    (92,92,90,87,81,73,61,41),
    (89,89,87,84,78,69,57,38),
    (87,86,84,81,75,67,55,35))


def spline(values,distance):
    u=distance/8
    i=int(u)
    t=u-i
    a,b,c,d=values[i-1:i+3]
    return (a*(1-t)**3+b*(4-6*t*t+3*t**3)+c*(1+3*t+3*t*t-3*t**3)+d*t**3)/6


@lru_cache(maxsize=2048)
def malar_section(z):
    row=tuple(spline(column,z-1616.) for column in zip(*MALAR,strict=True))
    # End tangents for the feathered margins at nose and temple.
    return (2*row[0]-row[1],*row,2*row[-1]-row[-2],3*row[-1]-2*row[-2])


def midface(r,y,z):
    # Leave the muzzle, nose, free eyelids and corneal support on their
    # own charts. Fade over the temple before the meridians turn back.
    inner=16.+5.*between(z,1665.,1639.)
    w=between(r,inner,inner+12.)*between(r,69.,56.)*between(y,-12.,-37.)
    w*=between(z,1628.,1647.)*between(z,1720.,1703.)
    if not w:return y
    u=r-32.1
    v=z-1688.3-.067*u
    orbit=hypot(.34*u,v)
    lower=between(v,2.,-3.)
    # End the crease around the eye at the outer corner. Further out,
    # continue the cheekbone into the temple on a single smooth section.
    tail=between(r,46.86,53.1)
    w*=tail+(1.-tail)*between(orbit,7.6-1.23*lower,17.4-5.41*lower)
    if not w:return y
    row=malar_section(z)
    depth=spline(row,r-2.)
    return y-w*(y+depth)
