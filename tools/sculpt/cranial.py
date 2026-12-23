"""Sections of the mandibular arch, temples, cranial vault and neck in mm."""
from functools import lru_cache
from math import sin, cos, pi
from .engine import between, bell, profile

# Station, half-width, back, plane of greatest breadth, fullness of
# the anterior quarter and centre of the facial plane before relief.
CRANIUM = (
    (1490,179.,85,10,.025,-65),(1506,161,79,12,.02,-54),
    (1523,105,74,15,.025,-44),(1544,63,71,15,.015,-41),
    (1555,56,70,15,.017,-40),(1565,54,70,14,.061,-44.6),
    (1569,53.6,70.4,13,.139,-54.2),(1576,54,70.8,12,.219,-78.2),
    (1585,54.7,73,10,.212,-90.05),(1596,56.7,77,8,.20,-91.4),
    (1607,59.7,80,6,.172,-89.2),(1619,61.,85,5,.146,-89.7),
    (1638,63.6,94,7,.175,-89.1),(1662,66.8,101,10,.221,-85.2),
    (1674,69.9,104,11,.229,-83.5),(1687,71.6,105,13,.223,-82.9),
    (1698,71.9,105.8,15,.239,-86.2),(1709,72.2,105.4,16,.228,-87.9),
    (1720,73.1,103.6,17,.198,-86.3),(1735,72.4,101,18,.178,-81.4),
    (1747,70.6,96,18,.158,-74.7),(1760,66.7,88.9,17,.143,-67.4),
    (1772,59.6,78.9,16,.099,-57.3),(1783,50.6,65.3,15,.076,-42.1),
    (1792,37.2,49.3,14,.029,-24.3),(1797,23.1,35.6,14,.011,-8.4),
    (1799,13.2,26,14,.006,1.8),
    (1799.8,5.6,19,14,.003,8.6),(1800,1.8,15.9,14,.001,12.3))


@lru_cache(maxsize=4096)
def dimensions(z):
    """Fair through short changes of slope, keeping the chin turn and crown."""
    w=4.8*between(z,1800,1775)*between(z,1564,1598)+.76*between(z,1799,1793)
    c=[0.]*5
    for t,wt in ((-1.5,1),(-1,6),(-.5,15),(0,20),(.5,15),(1,6),(1.5,1)):
        row=profile(CRANIUM,z+t*w)
        for i,value in enumerate(row):
            c[i]+=value*wt/64
    return c


def skull(a,z):
    """Angle is signed from anterior, positive toward anatomical left."""
    width,back,axis,k,front=dimensions(z)
    v=cos(a)
    x=width*sin(a)
    r=abs(x)
    if v<0:
        y=axis-(back-axis)*v
        x*=1-(.107*bell(z,1690,64)+.052*bell(z,1600,34))*v*(1+v)
        # The occipital ridge overhangs the upper attachments of the neck.
        y+=2.7*bell(z,1644,19)*bell(x,0,32)*v*v
    else:
        # The tip of the chin is below and well anterior to the angle.
        # Move the turn up and back around the ramus. Do not carry a
        # flat ring around the throat at the height of the menton.
        line=1569.5+34.5*(1-v**1.84)+.84*bell(v,.53,.29)
        along=between(z,line-14.3,line+14.6)
        throat=-41.+2.*bell(z,1585,24)
        throat-=3.6*bell(r,21+.34*(z-1480),9)*bell(z,1536,52)
        throat-=3.4*bell(r,0,10)*bell(z,1549,11)
        throat+=(front-throat)*between(z,1556,1524)
        ridge=along+(1-along)*bell(a,0,.53)
        f=throat+(front-throat)*ridge
        y=axis-(axis-f)*v*(1+k*(1-v*v))
        # Gonial angle and front edge of the masseter.
        y+=1.77*bell(r,48,10.5)*bell(z,1616,20)*between(v,.18,.70)
        x*=1.-.027*bell(z,1589+23*(1-v),17)*bell(a,0,1.11)
        # Round the lower corners of the jaw into the body of the
        # mandible. Keep the independent oral sheet's boundary fixed.
        x*=1.+(.076-.035*between(r,31.,49.))*bell(z,1607,19)*bell(v,.54,.31)
        jaw=1.-between(r,55.,34.)*between(z,1596.,1609.)
        x*=1.-jaw*(.051*bell(z,1598.,21.)*bell(v,.79,.32)
                     +.021*bell(z,1611.,25.)*bell(v,.54,.27))
    if 1530<z<1640:
        # The lower border of the jaw can be followed from the chin
        # back to the angle. Just inside it the side of the throat turns
        # inward. Keep the turn clear of the ear root and the mouth.
        t=max(0.,v)
        level=1574.+31.5*(1.-t**1.74)
        edge=between(r,17.,45.)*between(y,38.,3.)
        cut=between(z,1530.,1568.)*between(z,1639.,1610.)
        hollow=bell(z,level-14.,17.5)
        angle=bell(z,level+3.9,11.8)
        x+=sin(a)*edge*cut*(1.12*angle-4.2*hollow)
        y+=edge*cut*t*(2.54*hollow-.42*angle)
    # Paired oblique neck ridges wrap behind the jaw. Continue the
    # shallow depression between their heads towards the sternum.
    if z<1632:
        t=between(z,1490.,1632.)
        band=bell(abs(a),.17+1.54*t,.186+.065*t)
        relief=2.3*band*between(z,1490.,1518.)*between(z,1626.,1571.)*max(between(z,1606.,1576.),between(r,34.,52.))
        x+=sin(a)*relief
        y-=cos(a)*relief
        y+=2.36*bell(a,0.,.22)*bell(z,1519.,25.)*between(z,1577.,1530.)
    # Temporal hollow above the zygomatic arch and a small side difference.
    x*=1+(.021*bell(z,1615,21)-.05*bell(z,1694,22)
          -.026*bell(z,1721,29))*bell(y,-30,39)
    x+=(.76*bell(z,1661,31)-.55*bell(z,1604,27))*bell(y,-14,62)
    # Submerge the attachment beneath the concha. Leave the lower
    # masseter and the mastoid edge on either side of the ear root.
    x*=1.-.129*bell(z,1666.,21.4)*bell(y,10.,10.5)
    return x,y


def azimuth(i,n):
    t=i/n
    # Concentrate sections on the face, retain regular occipital samples.
    return -pi + (3*pi*t if t<1/6 else
                  pi*.5+(t-1/6)*1.5*pi if t<=5/6 else
                  1.5*pi+(t-5/6)*3*pi)
