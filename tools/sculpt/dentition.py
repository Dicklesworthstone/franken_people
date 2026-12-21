"""Visible anterior crown forms for the portrait, in rest millimetres.

Three per side in each arch. These are closed external forms without
roots, occlusal contact, gum attachments or a developmental age model.
"""
from math import sin,cos,tau
from .engine import loft,power

# From incisal edge or cusp to gingival end. Relative height, width,
# thickness and displacement of the centre towards the tongue.
CROWN=(
    (0.,.61,.28,.16),(.013,.78,.40,.09),(.048,.91,.52,.035),
    (.11,.97,.61,.02),(.24,1.,.75,0.),(.39,.995,.86,.04),
    (.57,.971,.96,.124),(.72,.919,1.,.25),(.84,.87,.99,.43),
    (.93,.78,.91,.64),(.98,.60,.75,.76),(1.,.43,.52,.81))
# Mesial and distal limits in frontal projection, height of the visible
# edge, length and maximum depth. The lower arch sits behind the upper.
UPPER=((.105,8.26,1615.13,11.38,4.29),
       (8.41,14.43,1615.85,10.36,4.53),
       (14.57,19.12,1615.48,10.87,5.31))
LOWER=((.092,5.47,1614.86,7.2,3.63),
       (5.61,11.19,1614.67,7.01,4.01),
       (11.35,16.48,1614.91,7.07,4.62))


def crown(upper,side,index):
    lo,hi,edge,height,depth=(UPPER if upper else LOWER)[index]
    centre=(lo+hi)*.5
    offset=-85.05 if upper else -79.86
    curvature=.0242 if upper else .0291
    axis=1. if upper else -1.
    rows=[]
    for t,width,thickness,shift in CROWN:
        # A short central cusp on the canine. Round the distoincisal
        # angle more than the mesial one along the whole arch.
        if index==2:width*=1.-.67*max(0.,1.-t/.26)**2
        breadth=(hi-lo)*.5*width
        row=[]
        for j in range(32):
            a=tau*j/32
            u=side*power(cos(a),.66)
            v=power(sin(a),.74)
            r=centre+(u-.025*max(0.,u)*(1-t))*breadth
            x=side*r
            y=(offset+curvature*r*r+depth*.5*thickness*v+shift+
               .18*u*u-.16*side*(.6-t))
            row.append((x,y))
        z=edge+axis*height*t+side*(.08-.12*index)
        rows.append((z,row))
    return loft(rows if upper else rows[::-1])


def crowns():
    return {f'{arch}_{index+1}_{side}':crown(arch=='upper',s,index)
            for arch in ('lower','upper') for index in range(3)
            for side,s in [('L',1),('R',-1)]}
