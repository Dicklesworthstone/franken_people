"""Visible anterior crown forms for the portrait, in rest millimetres.

Three per side in each arch. These are closed external forms without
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


def crown(upper,side,index):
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
            distal=max(0.,u)
            inset=(.072+.035*index)*distal*between(t,.182,.0)
            if index==1:inset+=.045*between(t,.135,0.)
            cusp=max(0.,1.-t/.253)**1.58 if index==2 else 0.
            r=centre+(u*(1.-.74*cusp)-.092*cusp)*(hi-lo)*.5*width*(1.-inset)
            # Three shallow lobes merge on the way up to the neck.
            # The canine has one much stronger ridge down the front.
            face=max(0.,-v)
            ridge=.038*bell(u,-.08,.28)+.044*bell(abs(u),.61,.2)
            if index==2:ridge=.114*bell(u,.08,.4)
            relief=face*between(t,0.,.079)*(.056*u*side-ridge*between(t,.77,.045))
            # Turn the line angles back into the arch. At the contact
            # itself the wall sits close to its neighbour in depth too.
            # The short blade follows the tangent of the arch. Carry
            # its curvature and the two facets up the labial surface.
            arc=curvature*(centre*(2.*r-centre)+bend*(r-centre)**2)
            y=(offset+arc+depth*.5*thickness*v+shift+
               .12*u*u*bend*(1.+face)+relief-.115*side*(.6-t))
            row.append((side*r,y))
        z=edge+axis*height*t+side*(.08-.12*index)
        rows.append((z,row))
    return loft(rows if upper else rows[::-1])


def crowns():
    return {f'{arch}_{index+1}_{side}':crown(arch=='upper',s,index)
            for arch in ('lower','upper') for index in range(3)
            for side,s in [('L',1),('R',-1)]}
