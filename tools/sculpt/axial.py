"""Thoracic cage and tail bone. The vertebrae, their discs and the sacrum are in spine.py."""
from math import pi, sin, cos, dist
from .engine import mix
from .solids import sections
from .spine import between, bar, cross, rib_shape, seat, smooth, spine
from .upper import minus, plus, unit

# Half breadth of the cage at each rib, and the front end of its bone: how far forward it lies, how far
# round it reaches, and its height from the soles.
RIBS=[(76,-59,2.58,1438.6),(102,-75,2.63,1400.6),(120,-83,2.54,1364.6),(132,-88,2.48,1331.6),
      (140,-91,2.40,1296.6),(145,-93,2.34,1261.6),(147,-93,2.245,1225.6),(145,-93,2.204,1192.6),
      (141,-92,2.172,1166.6),(134,-90,2.021,1142.6),(118,-75,1.625,1131.6),(102,-65,1.189,1117.6)]


def thorax(cat,levels):
    cat.pair(None,'thorax')
    cat.add('sternum','sternum','bone',sections([
        (1262,0,-95,2,2),(1287,0,-99,7,3),(1308,0,-101,16,6),
        (1356,0,-100,14,6),(1407,0,-90,12,5),(1427,0,-84,21,6),
        (1448,0,-74,26,7),(1459,0,-69,17,6)],24,6),46,('thoracic_cage',))
    for side,s in [('L',1),('R',-1)]:
        cat.pair(side,'thorax')
        # Posterior ends articulate by level. The first seven pairs return
        # to the sternum, the next three join the arch and the last two end free.
        for i,(w,front,end,low) in enumerate(RIBS,1):
            joint,frame,q=levels['T'+str(i)]
            top,knob=(frame.at(p) for p in seat(q,i,s))
            # The shaft goes on backwards to the angle and turns forward there.
            # The shoulder blade lies on the fifth to the seventh.
            rear=min(92,knob[1]+{1:2,5:3.6,6:3.4,7:4.2,11:2,12:2}.get(i,6))
            drop=knob[2]-low
            def height(f):return knob[2]-drop*(f**1.22)+4*sin(f*pi)
            path=[top,mix(top,knob,.55),knob,(knob[0]+(s*w-knob[0])*.36,rear,height(.1))]
            for k in range(6 if i>10 else 4,17):
                f=k/16
                angle=.17+(end-.17)*f
                path.append((s*(27+(w-27)*sin(angle)),(rear+front)*.5+(rear-front)*cos(angle)*.5,height(f)))
            path=smooth(path)
            long=sum(dist(a,b) for a,b in zip(path,path[1:]))
            tip=(5.6,3.7) if i==1 else (3.9,6.1)
            shape,lean=rib_shape(i,long,dist(top,knob),tip)
            cat.add(f'rib_{i}',f'rib {i}','bone',bar(path,shape,s,extra=[1.2,3.,5.,7.6,*(11.+3.2*k for k in range(12))]),joint,
                    ('thoracic_cage','ribs','floating_ribs' if i>10 else 'fixed_ribs'))
            if i<11:
                if i<=7:
                    endp=(s*[27.,21.,14,16,16,18.2,17][i-1],
                          [-76,-86,-94,-98,-99,-101,-100][i-1],
                          # The first one ends below the joint of the collarbone.
                          1450-(i-1)*24-(9 if i==1 else 0))
                else:
                    # Each of these ends at the lower edge of the cartilage above and comes up to it at a slant.
                    at=[11,10,9][i-8]
                    m,along=above[at],unit(minus(above[at+1],above[at-1]))
                    down=unit(cross(along,unit((m[0]/140**2,m[1]/90**2,0))))
                    if down[2]>0:down=tuple(-v for v in down)
                    endp=plus(m,down,8.6)
                    home=unit(plus(along,down,-.5))
                # Cartilage goes on in the direction of the rib and with its outline, then turns up to the
                # breastbone or to the cartilage above.
                ahead=unit(minus(path[-1],path[-2]))
                start=plus(path[-1],ahead,.25)
                far=dist(start,endp)
                a,b=plus(start,ahead,.36*far),plus(endp,(s*.92,-.05,-.38) if i<8 else home,.3*far*(1 if i<8 else -1))
                curve=[tuple((1-t)**3*p+3*(1-t)**2*t*q+3*(1-t)*t*t*r+t**3*w for p,q,r,w in zip(start,a,b,endp))
                       for t in (k/20 for k in range(21))]
                above=curve
                full=sum(dist(a,b) for a,b in zip(curve,curve[1:]))
                def outline(d,first=shape(long)):
                    k=1-.16*d/full
                    if i>7:k*=1-.5*between(d,full-8,full)**2
                    return [(x*k,y*k) for x,y in first]
                cat.add(f'cartilage_{i}',f'costal cartilage {i}','cartilage',bar(curve,outline,s),joint,
                        ('thoracic_cage','costal_cartilages'))


def axial(cat):
    levels=spine(cat)
    cat.add('coccyx','coccyx','bone',sections([
        (892,0,66,2,2),(902,0,72,5,4),(918,0,79,8,5),(923,0,79,9,6)],16,3),0,('pelvic_ring',))
    thorax(cat,levels)
