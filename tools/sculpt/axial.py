"""Thoracolumbar curve, cervical transitions, vertebral arches and thoracic cage."""
from math import pi, sin, cos
from .engine import profile, bell, mix, loft
from .solids import sections, oval, pipe, triple, axis

# The disc below each vertebra shares its inferior vertebral level.
# Millimetres from the soles, posterior centre of the spinal canal.
CURVE=[(1015,51),(1061,39),(1146,33),(1250,56),
       (1357,71),(1420,66),(1491,51),(1536,34),(1604,28)]


def station(z):
    return profile(CURVE,z)[0]


def spine_joint(z):
    for i,upper in enumerate((1026,1090,1154,1220,1290,1358,1433,1512,1545,1581)):
        if z<upper:return 0 if i==0 else 40+i if i<8 else 92+i
    return 102


def vertebra(center,r,h,index):
    """Posterior process and paired transverse processes surround an open canal."""
    x,y,z=center
    neck=index.startswith('C')
    def section(level):
        pts=[]
        k=1-.094*(1-level*level)
        for i in range(64):
            a=i*pi/32
            u,v=cos(a),sin(a)
            sides=bell(v,.08,.185)*.838
            spinous=bell(u,0,.16)*(.62 if neck else .84)*max(0,v)
            width=1.+.11*max(0,-v)+sides
            depth=.76+1.08*max(0,-v)+spinous
            if index=='C1':depth=.84+.06*max(-v,0.)
            pts.append((r*width*k*u,r*v*depth*k))
        return pts
    solid=loft([(t*h/2,section(t)) for t in [-1,-.8,-.33,.33,.8,1]])
    canal='cyl(1, '+str(round(h+7,3))+',segs=24) | scale'+triple((r*.523,r*.46,1))
    return solid+' | cut('+canal+') | move'+triple((x,y,z))


def column(cat):
    cat.pair(None,'vertebra')
    start=1026
    levels={}
    for group,count,gap,step,r1,r2 in [('L',5,7.5,31,23,20.2),('T',12,4.2,25,20,16.4),
                                        ('C',7,3.7,17.5,15.9,15.1)]:
        for i in range(count,0,-1):
            index=group+str(i)
            r=r2+(r1-r2)*(i-1)/(count-1)
            pad=gap if index!='C1' else 2.3
            height=step-pad
            z=start+pad+height/2
            j=spine_joint(z)
            y=station(z)
            center=(0,y,z)
            if index!='C1':
                cat.add('disc_'+index,'disc below '+index,'disc',
                        oval((0,station(start)-.95*r,start+pad/2),(.83*r,.61*r,pad*.63),24),j,
                        ('intervertebral_discs',))
            label={'L':'lumbar','T':'thoracic','C':'cervical'}[group]
            title={'C1':' (atlas)','C2':' (axis)'}.get(index,'')
            cat.add(index,label+' vertebra '+index+title,'bone',vertebra(center,r,height,index),
                    j,('vertebrae',label+'_spine'))
            levels[index]=(j,z,y,r)
            start+=step
    cat.add('sacrum','sacrum','bone',sections([
        (912,0,79,10,8),(928,0,76,17,9),(949,0,69,26,12),
        (978,0,58,40,16),(1006,0,46,52,20),(1024,0,37,47,17)],28,5),0,('pelvic_ring',))
    cat.add('coccyx','coccyx','bone',sections([
        (880,0,66,2,2),(890,0,72,5,4),(906,0,79,8,5),(911,0,79,9,6)],16,3),0,('pelvic_ring',))
    return levels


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
        for i,w in enumerate([76,102,121,134,143,150,153,152,149,143,126,109],1):
            joint,z,y,r=levels['T'+str(i)]
            rear=min(89,y+15)
            front=[-59,-75,-83,-88,-91,-93,-93,-93,-92,-90,-75,-65][i-1]
            end=[2.58,2.63,2.54,2.48,2.40,2.34,2.245,2.204,2.172,2.021,1.625,1.189][i-1]
            length=[32,45,56,64,74,84,95,103,104,103,89,78][i-1]
            path=[(s*(r-.4),y-7,z),(s*29,y+2,z+1.1)]
            for k in range(25):
                f=k/24
                angle=.32+(end-.32)*f
                x=27+(w-27)*sin(angle)
                yy=(rear+front)*.5+(rear-front)*cos(angle)*.5
                path.append((s*x,yy,z-length*(f**1.28)+5*sin(f*pi)))
            cat.add(f'rib_{i}',f'rib {i}','bone',pipe(path,4.4,6.35,14),joint,
                    ('thoracic_cage','ribs','floating_ribs' if i>10 else 'fixed_ribs'))
            if i<11:
                if i<=7:
                    endp=(s*[21,16,14,15,16,17,17][i-1],
                          [-75,-86,-94,-98,-99,-101,-100][i-1],1450-(i-1)*24)
                else:
                    endp=(s*(42+(i-8)*19),-94+(i-8)*4,1294-(i-8)*20)
                x0,y0,z0=path[-1]
                middle=mix(path[-1],endp,.51)
                bend=(middle[0],middle[1]-7,middle[2]-14)
                cat.add(f'cartilage_{i}',f'costal cartilage {i}','cartilage',
                        pipe([(x0,y0,z0),bend,endp],4.6,5.6,14),joint,
                        ('thoracic_cage','costal_cartilages'))


def axial(cat):
    levels=column(cat)
    thorax(cat,levels)
