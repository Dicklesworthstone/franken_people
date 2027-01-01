"""Visible crown forms for the portrait, in rest millimetres.

Four per side in each arch. These are closed external forms without
roots, occlusal contact, gum attachments or a developmental age model.
"""
from math import sin,cos,tau
from .engine import bell,between,loft,power

# From incisal edge or cusp to gingival end. Relative height, width,
# thickness and displacement of the centre towards the tongue.
CROWN=(
    (0.,.57,.176,.035),(.008,.829,.291,.021),(.025,.944,.419,0.),
    (.055,.985,.515,0.),(.10,.998,.609,0.),(.16,1.,.686,0.),
    (.24,1.,.75,0.),(.32,1.,.81,.015),(.40,.999,.865,.04),
    (.48,.992,.92,.079),(.57,.971,.96,.124),(.72,.917,1.,.25),
    (.84,.85,.99,.43),(.93,.77,.91,.64),(.98,.60,.75,.76),(1.,.43,.52,.81))
# Keep a small positive clearance on the flats between adjacent teeth.
# The upper incisors approach one another over several rows. The lateral
# incisor ends higher and leaves a more open notch beside the canine.
UPPER=((.018,8.316,1615.13,11.38,4.29),
       (8.354,14.467,1616.07,10.14,4.53),
       (14.52,19.12,1615.48,10.87,5.31))
LOWER=((.021,5.512,1614.86,7.2,3.63),
       (5.55,11.254,1614.55,6.89,4.01),
       (11.3,16.48,1614.91,7.07,4.62))


def crown(upper,side,index,*,portrait=False):
    # The rooted atlas uses the original incisal edges. On the exposed
    # portrait, round off the distal corner and lift the labial ridges.
    if portrait:
        bevel=(.48,.61,.36)[index]+.027*side
        extent=(.25,.265,.273)[index]
        taper,lean=.57,.16
        central,lateral,canine=.072,.093,.156
    else:
        bevel,extent=.072+.035*index,.182
        taper,lean=.74,.092
        central,lateral,canine=.038,.044,.114
    lo,hi,edge,height,depth=(UPPER if upper else LOWER)[index]
    centre=(lo+hi)*.5
    offset=-85.05 if upper else -79.86
    curvature=.0242 if upper else .0291
    axis=1. if upper else -1.
    rows=[]
    for t,width,thickness,shift in CROWN:
        row=[]
        for j in range(32):
            a=tau*j/32
            # Keep the incisal cut convex for the cap triangulation, even
            # after rounding to micrometres. Fan diagonals on a concave
            # rim can run back through the blade of the incisor.
            bend=between(t,0.,.065)
            u=side*power(cos(a),.91-.33*bend)
            v=power(sin(a),.98-.30*bend)
            # Flatter towards the midline. Round the far corner earlier,
            # leaving a triangular opening between two incisal edges.
            # Carry the contact up the mesial and distal walls. Bring the
            # line angles forward so the gap doesn't read as a deep slot.
            contact=between(t,.045,.217)*between(t,.944,.645) if portrait else 0.
            if index==2:
                contact*=between(u,.27,-.45)
            angle=contact*between(abs(u),.68,.965)
            u+=angle*(side*power(cos(a),.26)-u)
            v+=angle*(power(sin(a),.37)-v)
            if portrait:
                # Let the distal edge turn in a long quarter ellipse.
                # A shorter return on the mesial side keeps the cutting
                # edge asymmetric. The cusp leans towards the incisors.
                inner=(.173,.321,.142)[index]
                turn=max(0.,1.-t/extent)
                back=max(0.,1.-t/(.13+.046*index))
                distal=bevel*(1.-(1.-turn*turn)**.5)
                mesial=inner*(1.-(1.-back*back)**.5)
                inset=.5*(distal+mesial)
                drift=.5*(mesial-distal)
            else:
                drift=0.
                inset=bevel*max(0.,u)*between(t,extent,.0)
                if index==1:inset+=.045*between(t,.135,0.)
            cusp=max(0.,1.-t/.253)**1.58 if index==2 else 0.
            span=width+.76*(1.-width)*contact
            r=centre+(u*(1.-taper*cusp)-lean*cusp)*(hi-lo)*.5*span*(1.-inset)
            r+=.008*u*contact+.5*(hi-lo)*span*drift*(1.-taper*cusp)
            # Three shallow lobes merge on the way up to the neck.
            # The canine has one much stronger ridge down the front.
            face=max(0.,-v)
            ridge=central*bell(u,-.08,.28)+lateral*bell(abs(u),.61,.2)
            if index==2:ridge=canine*bell(u,.08,.4)
            relief=face*between(t,0.,.079)*(.056*u*side-ridge*between(t,.77,.045))
            # Turn the line angles back into the arch. At the contact
            # itself the wall sits close to its neighbour in depth too.
            # The short blade follows the tangent of the arch. Carry
            # its curvature and the two facets up the labial surface.
            arc=curvature*(centre*(2.*r-centre)+bend*(r-centre)**2)
            y=(offset+arc+depth*.5*thickness*v+shift+
               (.12-.061*angle)*u*u*bend*(1.+face)+relief-.115*side*(.6-t))
            row.append((side*r,y))
        z=edge+axis*height*t+side*(.08-.12*index)
        if portrait:
            z+=axis*side*(.045,-.092,.09)[index]*between(t,.61,0.)
        rows.append((z,row))
    return loft(rows if upper else rows[::-1])


# Both distances are in the horizontal plane of the arch. The outer
# cusp rises first. Give the lingual half less height and round out the
# two sides before the neck narrows again.
BICUSPID=(
    (0.,.245,.116,-.555),(.018,.411,.215,-.524),
    (.076,.634,.388,-.434),(.124,.76,.597,-.27),
    (.183,.818,.825,-.077),(.25,.901,.936,-.008),
    (.36,.968,.985,.021),(.5,1.,1.,.054),
    (.64,.989,.986,.086),(.8,.952,.944,.106),
    (.925,.894,.86,.122),(.985,.709,.688,.124),(1.,.55,.5,.124))


def premolar(upper,side):
    if upper:
        x,y,z,height,along,across=20.46,-72.16,1616.46,8.75,2.859,3.39
    else:
        x,y,z,height,along,across=18.392,-68.927,1614.58,-6.62,2.607,2.804
    rows=[]
    for t,width,thickness,shift in BICUSPID:
        row=[]
        blend=between(t,.02,.275)
        for j in range(32):
            a=tau*side*j/32
            u=power(cos(a),1.-.264*blend)
            v=power(sin(a),1.-.302*blend)
            relief=.13*bell(u,.05,.43)*min(v,0.)*blend*between(t,.84,.38)
            # Local tangent towards the back, normal towards the tongue.
            distal=along*width*u
            # Leave the canine contact in place but taper the outside
            # of the upper cheek wall behind it. At a pucker this face
            # passes the lining near the widest section of the crown.
            cut=.36*thickness*min(v,0.)**2 if upper else 0.
            medial=across*(shift+thickness*v)+relief+cut
            row.append((side*(x+.6*distal-.8*medial),y+.8*distal+.6*medial))
        # The base of a lower premolar sits just above the returning
        # wall of the mouth. Shorten the neck without raising its cusp
        # or changing the widest section that meets the canine.
        neck=.28*between(t,.64,1.) if not upper else 0.
        rows.append((z+height*t+neck-.087*side,row))
    return loft(rows if upper else rows[::-1])


def crowns():
    return {f'{arch}_{index+1}_{side}': (crown(arch=='upper',s,index,portrait=True) if index<3
                                         else premolar(arch=='upper',s))
            for arch in ('lower','upper') for index in range(4)
            for side,s in [('L',1),('R',-1)]}
