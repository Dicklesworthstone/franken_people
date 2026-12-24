"""Hip bones around the rig's hip joints, with the socket, both pelvic joints and named sites."""
from math import atan2, cos, degrees, hypot, pi, sin
from .engine import between, loft, number, profile
from .skeleton import HIP, mirror
from .solids import axis, oval, pipe, sections, triple

# The femoral head has a radius of 23.8 mm. The rest of the gap is cartilage.
SOCKET=26.
WALL=6.5
# The socket opens to the side, forwards and mostly down, along the femoral neck.
OPENING=(.618,-.362,-.698)
GAP=1.6
SACRUM=[(924,0,79,10,8),(940,0,76,17,9),(961,0,69,26,12),
        (990,0,58,40,16),(1018,0,46,52,20),(1036,0,37,47,17)]

# Where muscles start on the left hip bone. A test holds every one to the bone.
SITES={
    'back of the ilium':(48.5,66.8,1006.8),
    'outer face of the ilium':(108.2,27.7,1032.6),
    'front of the iliac crest':(121.1,-26.,1028.1),
    'front upper iliac spine':(120.2,-48.6,1019.1),
    'front lower iliac spine':(101.6,-39.4,977.7),
    'body of the pubis':(16.6,-51.,908.5),
    'lower branch of the pubis':(25.5,-23.1,895.3),
    'inner side of the sitting bone':(53.6,33.9,875.7),
    'back of the sitting bone':(59.6,42.7,879.4),
    'outer side of the sitting bone':(69.5,41.5,888.2)}

# Horizontal slices from the sitting bone to the crest: height, then the front
# end, middle and back end of the slice, then its half thickness at each.
BLADE=[
    (853,60,20,59,28,57,36,3,4,3),(858,62,16,60,28,57,40,6.5,8,6.5),
    (866,65,14,62,28,58,43,9,11,9),(878,68,13,65,28,60,43,9.5,12,9.5),
    (892,71,12,68,27,62,42,9,11.5,9),(906,75,8,71,24,65,40,9,11,8.5),
    (920,79,0,75,19,67,39,9.5,11,8),(935,83,-12,78,12,69,38,11,13,8),
    (950,90,-25,82,7,71,38,13,15,8.5),(964,94,-34,88,5,71,42,12,14,9),
    (976,98,-39,92,4,68,48,9,10,9.5),(986,100,-41,97,4,61,57,7,7,10.5),
    (996,104,-42,102,4,54,65,5.5,5,11),(1007,111,-46,107,5,49,71,5.8,4,10.5),
    (1018,118,-49,112,6,47,73,7,3.4,9.5),(1030,122,-43,116,7,55,70,6,3.1,8),
    (1042,125.5,-34,120,9,68,64,5.6,3.1,6.8),(1053,128,-22,123,11,86,54,5.4,3.6,6),
    (1062,129.5,-9,126.5,13,104,41,5.2,4.6,5.4),(1068,129.5,2,127.5,14,117,29,4,4.6,4.2),
    (1071,129,8,127,15,123,22,2,3,2)]


# The lip of the crest, from the front spine over the top to the back spine.
RIM=[(115,-43,1014),(120.5,-42,1025),(124,-34,1038),(127.5,-22,1051),(129,-9,1060),
     (129,3,1066),(126,14,1068),(117,27.5,1066),(104.5,38.5,1060),(87,52.5,1051),
     (69,62.5,1040),(56,69,1028),(48.5,71.5,1016)]

# The thick ridge around the pelvic inlet, from the upper branch of the pubis to the sacrum.
BRIM=[(34,-40,931),(50,-29,942),(66,-14,954),(74.5,2,966),(74.5,17,977),(69.5,31,988),(62,44,1000)]


def slice_ring(row,s,n=56):
    """Closed outline around the curved centre line of one slice."""
    fx,fy,mx,my,bx,by,tf,tm,tb=row
    def spot(t):
        a,b,c=2*(t-.5)*(t-1),4*t*(1-t),2*t*(t-.5)
        dx=(4*t-3)*fx+(4-8*t)*mx+(4*t-1)*bx
        dy=(4*t-3)*fy+(4-8*t)*my+(4*t-1)*by
        size=(dx*dx+dy*dy)**.5
        width=tm+(tf-tm)*between(t,.42,.06)+(tb-tm)*between(t,.5,.86)
        return a*fx+b*mx+c*bx,a*fy+b*my+c*by,-dy/size,dx/size,width
    out=[]
    for i in range(n):
        angle=2*pi*i/n
        # Equal angles crowd the points where the outline turns around an end.
        x,y,u,v,w=spot((1-cos(angle))/2)
        h=w*min(1,abs(sin(angle))**.62)*(1 if sin(angle)>0 else -1)
        out.append((s*(x-u*h),y-v*h))
    return out if s==1 else out[::-1]


def blade(s):
    levels=[]
    for (a,*_),(b,*_) in zip(BLADE,BLADE[1:]):
        k=max(1,round((b-a)/(4 if a<986 else 1.8)))
        levels+=[a+(b-a)*i/k for i in range(k)]
    return loft([(z,slice_ring(profile(BLADE,z),s)) for z in levels+[BLADE[-1][0]]])


def beyond(d):
    return tuple(p+d*q for p,q in zip(HIP,OPENING))


def aim(expr,d,s):
    """Turn a shape drawn around +Z to face the way a socket opens, d mm out from its centre."""
    x,y,z=mirror(OPENING,s)
    return (expr+' | rot'+triple((0,degrees(atan2(hypot(x,y),z)),0))+
            ' | rot'+triple((0,0,degrees(atan2(y,x))))+' | move'+triple(mirror(beyond(d),s)))


def lining(s):
    """Horseshoe of cartilage. The floor of the socket and the gap below stay bare."""
    floor=pipe([mirror(p,s) for p in (beyond(-27),(66,5,942),(71.7,-2,925),(80,-6,913))],11,11,20)
    shell=(f'sphere({number(SOCKET-.15)},segs=48,rings=24) | cut(sphere({number(SOCKET-1.9)},segs=48,rings=24))'
           ' | move'+triple(mirror(HIP,s)))
    return f"{shell} | cut({aim('cyl(40,40,segs=48)',18.5,s)}) | cut({floor})"


def hip_bone(s):
    def ball(p,radii,turn=(0,0,0)):
        return oval(mirror(p,s),radii,24,(turn[0],turn[1]*s,turn[2]*s))
    def limb(a,b,width,depth,curve,bow=(0,0)):
        return axis(mirror(a,s),mirror(b,s),width,depth,
                    [(t,r,q,0,0) for t,r,q in curve],(bow[0],bow[1]*s),n=20)
    cup=f'sphere({number(SOCKET+WALL)},segs=40,rings=20) | move'+triple(mirror(HIP,s))
    parts=[
        blade(s),
        # The inner wall of the cup is flat where it faces the pelvic cavity.
        cup+f' | cut(box(60,90,90) | move({s*(HIP[0]-59)},4,940))',
        # Thick pillar from the socket roof to the crest, on the outside.
        limb((106.5,2,957),(126.5,-9,1052),8,10.5,[(0,1.7,1.7),(.3,.95,1),(.75,.6,.7),(1,.4,.5)]),
        pipe([mirror(p,s) for p in RIM],4.3,4.7,14),
        pipe([mirror(p,s) for p in BRIM],7.4,8.6,16),
        ball((115,-44,1016),(6,7.5,10),(24,0,0)),
        ball((96,-34,976),(7,8.5,14),(20,0,0)),
        ball((58,53,1005),(9,18,20),(-30,0,-22)),
        limb((76,28,934),(48,43,921),11,9,[(0,1,1),(.5,.8,.8),(.82,.42,.45),(1,.2,.2)]),
        # Upper branch, body of the pubis and the lower branch below the foramen.
        limb((86,-14,946),(14,-47,919),15,11,
             [(0,1.1,1.25),(.2,.92,1.05),(.45,.66,.78),(.7,.66,.72),(.88,.86,.8),(1,.7,.7)],(-4,0)),
        ball((25,-49,928),(7,6,6.5)),
        ball((13,-43.5,910),(12.5,8.2,21),(12,0,0)),
        limb((13,-41,905),(37,-10,867),8.4,6.6,[(0,1.3,1.2),(.3,1.05,1),(.7,.95,1),(1,.6,.65)],(0,2)),
        pipe([mirror(p,s) for p in ((30,-20,875),(37,-10,867),(44,0,862.5),(51,11,862),(58,22,866),(63,30,873))],
             7,7.4,16),
        ball((60,26,866),(9,14,11),(-20,0,0)),
    ]
    # The cup is half a ball and ends in a rounded lip. In front of it the opening flares to clear a raised thigh.
    mouth=axis(mirror(beyond(-2.5),s),mirror(beyond(52),s),SOCKET,None,
               [(0,1,1,0,0),(.057,1,1,0,0),(.095,1.24,1.24,0,0),(.5,1.6,1.6,0,0),(1,2.1,2.1,0,0)],n=48)
    lip=aim(f'torus({number(SOCKET+3.3)},3.2,segs=64,rings=16)',-1.4,s)   # any further out and the neck of a raised thigh meets it before 90 degrees
    head=f'sphere({number(SOCKET)},segs=48,rings=24) | move'+triple(mirror(HIP,s))
    sacrum=sections([(z,x,y,rx+GAP,ry+GAP) for z,x,y,rx,ry in SACRUM],28,5)
    # A gap in the lower rim, where the ligament of the head enters.
    notch=oval(mirror((74,-6,916),s),(9,8,10),24,(20,0,0))
    midline='box(4.4,80,90) | move(0,-40,910)'
    return ('union(['+', '.join(parts)+']) | remesh(voxel_size=3.4) | subsurf(1) | decimate(faces=11000)'
            f' | cut({mouth}) | add({lip}) | cut({head}) | cut({notch}) | cut({sacrum}) | cut({midline})')


def pelvis(cat):
    for s,side in [(1,'L'),(-1,'R')]:
        cat.pair(side,'pelvis')
        cat.add('hip_bone','hip bone','bone',hip_bone(s),0,('pelvic_ring','hip'))
        cat.add('acetabular_cartilage','socket cartilage of the hip','cartilage',lining(s),0,('hip',))
        cat.add('acetabular_labrum','socket rim of the hip','cartilage',
                aim('torus(27.6,2.3,segs=48,rings=12)',0,s),0,('hip',))
        wide,narrow=(sections([(z,x,y,rx+d,ry+d) for z,x,y,rx,ry in SACRUM],28,5) for d in (GAP-.25,.25))
        cat.add('sacroiliac_cartilage','sacroiliac cartilage','cartilage',
                f'{wide} | cut({narrow}) | intersect({oval((s*53,47,1009),(13,13,18))})',0,('pelvic_ring',))
    cat.pair(None,'pelvis')
    cat.add('pubic_symphysis','pubic symphysis','cartilage',
            oval((0,-43.5,909),(2,7.4,18),24,(12,0,0)),0,('pelvic_ring',))
