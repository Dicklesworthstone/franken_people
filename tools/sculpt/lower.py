"""Original thigh, knee, lower leg and foot sections, SI +X toward the left."""
from math import pi, sin, cos
from .engine import bell, mix
from .solids import sections, axis, pipe, oval, SHAFT
from .skeleton import mirror, DIGITS
from .pelvis import SITES

# Knee flexion axis is superior to the tibial plateau. The shaft bows
# forward in the middle third. Distally, medial and lateral condyles have
# separate articular surfaces and an intervening fossa posteriorly.
FEMUR=[
    (499,96,-27,10,3,.94),(501,96,-27,22,7,.80),
    (508,96,-24,31,14,.79),(520,96,-18,38,22,.81),
    (532,97,-13,37,24,.84),(546,98,-12,31,22,.88),
    (562,99,-12,24,21,.94),(591,101,-13,18,17,1),
    (648,106,-18,14.3,15.1,1),(728,113,-20,14,15,1),
    (798,120,-15,14.1,15.5,1),(859,126,-6,15.8,17,1),
    (886,129,-1,18,20,.93),(902,131,1,20,23,.9),
    (917,134,4,20,21,.87),(927,140,5,15.7,16,.94),
    (936,142,6,10,10,1),(939,143,6,4,4,1)]
TIBIA=[
    (62,83,5,5,9,.92),(69,83,4,8,12,.88),(77,89,4,15,15,.88),
    (83,96,4,21,18,.89),(96,97,4,20,17,.93),
    (124,97,5,15.8,15,.97),(170,97,4,12.8,13.5,1),
    (246,96,-2,12.7,14.7,1),(319,95,-7,13.5,16,1),
    (386,93,-12,14.8,17.6,.99),(432,93,-14,18,19,.9),
    (454,93,-13,22,22,.87),(470,94,-11,29,23.5,.84),
    (480,95,-10,35.4,24.3,.82),(485,95,-9,35.2,24.5,.83),(487,95,-9,31,22,.9)]
FIBULA=[
    (53,126,11,2,3),(58,126,11,6,10),(67,124.2,11,8,11),
    (87,124,11,6.9,8),(134,124,12,5.5,6.4),(205,123,15,5.1,6.4),
    (291,124,12,5.5,6.5),(381,125,8,5.8,7),(434,126,4,6.7,7.6),
    (454,128,4,9,10.5),(464,129,5,9,11.5),(470,128,5,6,9),(473,128,5,2,3)]
PATELLA=[
    (490,96,-47,3,3),(495,96,-47,9,6.8),(504,96,-48,15,8.7),
    (516,96,-49,20,10.3),(525,96,-49,19,9),(531,96,-48,15,6),(533,96,-48,9,3)]


def long_bones(cat,s):
    leg=0 if s==1 else 20
    def place(table):return [(z,s*x,*v) for z,x,*v in table]
    def femoral(z,u,v):
        ridge=bell(u,0,.25)*max(0,v)*bell(z,726,133)
        groove=bell(u,0,.23)*max(0,-v)*bell(z,516,15)
        return u,v+.129*ridge+.195*groove
    def tibial(z,u,v):
        crest=bell(u,-s*.21,.28)*max(0,-v)*bell(z,336,119)
        return u,v-.273*crest-.16*bell(z,448,16)*bell(u,0,.5)*max(0,-v)
    def union(base,*parts):
        return base+''.join(' | add('+p+')' for p in parts)
    a=cat.add
    femur=union(sections(place(FEMUR),32,6,femoral),
                oval((s*76.3,-7.1,513.2),(17.9,26.7,19.8),28,(4.7,0,3*s)),
                oval((s*115.2,-8.3,514.3),(17.2,25.8,19.7),28,(6,0,-2*s)),
                oval((s*112,1,919.6),(15.6,14.4,38),28,(0,-48*s,0)),
                oval((s*91,4,940),(23.2,23.8,23.8),32))
    a('femur','femur','bone',femur,2+leg,('thigh','knee'))
    a('tibia','tibia','bone',sections(place(TIBIA),32,6,tibial),4+leg,('lower_leg','knee'))
    a('fibula','fibula','bone',sections(place(FIBULA),20,6),4+leg,('lower_leg','knee'))
    a('patella','patella','bone',sections(place(PATELLA),28,3),2+leg,('knee',))


def knee(cat,s):
    leg=0 if s==1 else 20
    h,k=leg+2,leg+4
    # The open ends of the two horns face the intercondylar region.
    for outer,name in [(-1,'medial'),(1,'lateral')]:
        cx=95.6+outer*17.8
        ry=19.1 if outer<0 else 16.1
        rx=13.1 if outer<0 else 13.9
        center=.822 if outer<0 else .507
        path=[]
        for i in range(39):
            t=(pi-center)*(2*i/38-1)
            path.append((s*(cx+outer*rx*cos(t)),-9+ry*sin(t),490.5+.7*cos(t)))
        expr=pipe(path,3.27,3.8,14)
        cat.add(name+'_meniscus',name+' meniscus','cartilage',expr,k,('knee','menisci'))
        cat.add(name+'_tibial_cartilage',name+' tibial articular cartilage',
                'cartilage',oval((s*cx,-9,487.8),(15.1,21.3,1.6)),k,('knee',))
    # Origin and insertion are distinct data. End points are the same stations
    # used for geometry and animation. The intermediate deformation is geometric.
    def band(name,layer,j1,j2,table,groups=('knee',)):
        table=[(z,s*x,y,rx,ry) for z,x,y,rx,ry in table]
        def pt(row):return (row[1],row[2],row[0])
        span=None if j2==j1 else (j2,pt(table[0]),pt(table[-1]))
        cat.add(name,name.replace('_',' '),layer,sections(table,18,2.7),j1,groups,span)
    band('anterior_cruciate_ligament','ligament',k,h,[
        (485,94,-22,4.8,6),(491,95,-19,3.9,5),(500,98,-10,3.8,5),
        (512,100,0,3.6,5),(518,103,5,4.5,6)])
    band('posterior_cruciate_ligament','ligament',k,h,[
        (481,94,12,5,6),(488,95,10,5,6),(497,94,5,4.1,5),
        (510,91,-4,4,6),(519,88,-10,4.7,7)])
    band('medial_collateral_ligament','ligament',k,h,[
        (432,76,-17,1.6,5),(448,70,-15,1.7,9),(480,57,-10,2,10),
        (499,57,-8,2.2,10),(513,56,-7,2,9),(525,60,-7,1.8,6)])
    band('lateral_collateral_ligament','ligament',k,h,[
        (462,135,6,2.2,3.1),(471,137,4,2.3,3.1),(496,137,0,2.7,3.1),
        (512,135,-5,2.7,3.5),(523,132,-6,2.5,3.4)])
    band('patellar_ligament','ligament',k,h,[
        (443,94,-36,9,3.2),(456,95,-41,12,3),(481,96,-45,12,3.1),
        (493,96,-48,11,3.3),(500,96,-50,10,3.5)])
    band('quadriceps_tendon','tendon',h,h,[
        (524,96,-53,14,4),(535,96,-52,17,4.1),(552,97,-51,18,4),
        (580,100,-52,21,3.6),(604,101,-54,22,3.1)],('knee','quadriceps'))


def ankle_foot(cat,s):
    j=6+(0 if s==1 else 20)
    def p(a):return mirror(a,s)
    def add(key,name,expr,rig=j):
        cat.add(key,name,'bone',expr,rig,('foot_skeleton',))
    for key,location,radii,angle in [
        ('calcaneus',(100,24,30),(20,34,19),(-12,1,0)),
        ('talus',(100,-1,61),(19,25,16),(21,0,0)),
        ('navicular',(86,-31,49),(18,11,13),(12,4,-8)),
        ('cuboid',(122,-38,32),(15,21,12),(14,-11,6)),
        ('medial_cuneiform',(78,-51,39.5),(8.4,15,12),(8,-8,-5)),
        ('intermediate_cuneiform',(93,-50,47),(8.1,11,11),(14,0,-1)),
        ('lateral_cuneiform',(109,-55,42),(9,14,12),(11,7,5))]:
        a,b,c=angle
        add(key,key.replace('_',' '),oval(p(location),radii,24,(a,b*s,c*s)))
    joint=j+1
    roots=[(75,-62,39),(93,-60,45),(108,-65,41),(123,-55,36),(133,-56,27)]
    for i,(x,y,tip) in enumerate(DIGITS):
        base=cat.rig[joint][2]
        width=[10.3,7.5,6.9,6.7,6.9][i]
        add(f'metatarsal_{i+1}',f'metatarsal {i+1}',
            axis(p(roots[i]),mix(base,p(roots[i]),.026),width,width*.9,SHAFT,offset=(-2,1.2)))
        for k,label in enumerate(('proximal','distal') if i==0 else ('proximal','middle','distal')):
            a,b=cat.rig[joint][2:]
            r=width*(.79-.095*k)
            end=.79 if label=='distal' else .968
            add(f'toe_{i+1}_{label}',f'toe {i+1} {label} phalanx',
                axis(mix(a,b,.04),mix(a,b,end),r,r*.8,SHAFT,n=12),joint)
            joint+=1


def leg_soft(cat,s):
    u=2 if s==1 else 22
    l=u+2
    def p(a):return mirror(a,s)
    # Centreline stations, transverse section, bow in the local shaft frame.
    # A muscle of the hip starts at a named site on the hip bone.
    for key,j,k,a,b,r,d,c in [
        ('gluteus_maximus',0,u,'back of the ilium',(144,32,849),55,30,(12,8)),
        ('gluteus_medius',0,u,'outer face of the ilium',(138,9,922),36,19,(-2,19)),
        ('tensor_fasciae_latae',0,u,'front of the iliac crest',(156,-32,808),17,13,(9,-3)),
        ('adductor_longus',0,u,'body of the pubis',(85,5,663),24,16,(6,-8)),
        ('adductor_magnus',0,u,'inner side of the sitting bone',(78,8,545),28,22,(8,3)),
        ('gracilis',0,l,'lower branch of the pubis',(67,-30,455),11,7,(-4,15)),
        ('sartorius',0,l,'front upper iliac spine',(72,-36,440),8,7,(-29,9)),
        ('rectus_femoris',0,u,'front lower iliac spine',(97,-52,566),22,17,(-20,0)),
        ('vastus_lateralis',u,u,(145,-4,903),(115,-47,535),33,20,(12,12)),
        ('vastus_medialis',u,u,(117,-13,828),(80,-41,528),22,20,(24,-8)),
        ('vastus_intermedius',u,u,(124,-26,878),(96,-42,554),20,12,(7,-2)),
        ('biceps_femoris_long_head',0,l,'back of the sitting bone',(130,5,462),20,18,(6,18)),
        ('biceps_femoris_short_head',u,l,(127,8,766),(132,7,465),14,11,(-9,6)),
        ('semitendinosus',0,l,'back of the sitting bone',(75,-23,447),15,13,(22,14)),
        ('semimembranosus',0,l,'outer side of the sitting bone',(74,6,480),17,18,(9,12)),
        ('popliteus',u,l,(127,6,521),(79,7,438),10,5,(3,-5)),
        ('gastrocnemius_medial_head',u,l,(77,17,525),(95,49,248),22,19,(8,5)),
        ('gastrocnemius_lateral_head',u,l,(117,16,527),(115,47,279),16,16,(5,-2)),
        ('soleus',l,l,(109,12,437),(101,42,157),21,28,(5,2)),
        ('tibialis_anterior',l,l,(112,-24,478),(115,-18,151),14,11,(-5,3)),
        ('tibialis_posterior',l,l,(111,4,430),(83,13,135),12,11,(2,4)),
        ('fibularis_longus',l,l,(130,2,461),(130,15,188),12,10,(0,6)),
        ('fibularis_brevis',l,l,(134,16,356),(128,19,109),9,7,(-2,5)),
        ('extensor_digitorum_longus',l,l,(129,-10,453),(116,-12,126),10,9,(5,0)),
        ('flexor_digitorum_longus',l,l,(88,8,404),(86,20,122),9,8,(7,2)),
        ('flexor_hallucis_longus',l,l,(123,13,355),(105,26,122),12,10,(6,2))]:
        groups=['leg_muscles']
        site=a if isinstance(a,str) else None
        a=SITES.get(site,a)
        if key.startswith(('vastus','rectus_f')):groups.append('quadriceps')
        if key.startswith(('semim','semit','biceps')):groups.append('hamstrings')
        if key.startswith(('gastrocnemius','soleus')):groups.append('triceps_surae')
        cat.add(key,key.replace('_',' '),'muscle',axis(p(a),p(b),r,d,offset=(c[0],c[1]*s),n=20),
                j,groups,None if k==j else (k,p(a),p(b)),site)
    for key,points,width,depth,j,k in [
        ('calcaneal_tendon',[(101,53,258),(100,53,192),(101,47,151),(100,44,105),(99,51,45)],6.6,4.2,l,l+2),
        ('tibialis_anterior_tendon',[(115,-20,182),(101,-23,104),(89,-25,78),(72,-48,59)],2.6,2.9,l,l+2),
        ('biceps_femoris_tendon',[(123,25,556),(127,19,520),(133,13,491),(132,8,464)],4.1,3,u,l),
        ('semitendinosus_tendon',[(65,26,573),(59,12,520),(60,2,493),(69,-24,447)],3.5,2.9,u,l)]:
        path=list(map(p,points))
        name=key.replace('_',' ')+(' (Achilles)' if key=='calcaneal_tendon' else '')
        cat.add(key,name,'tendon',pipe(path,width,depth),j,('leg_tendons',),(k,path[0],path[-1]))


def lower(cat):
    for s,side in [(1,'L'),(-1,'R')]:
        cat.pair(side,'knee')
        long_bones(cat,s)
        knee(cat,s)
        cat.pair(side,'foot')
        ankle_foot(cat,s)
        cat.pair(side,'leg')
        leg_soft(cat,s)
