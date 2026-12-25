"""Independent botanical gallery asset, seeded and shared leaf geometry.
Not registered in the game. Blender 4.3+; CPU/offline. Example:
blender -b --factory-startup --disable-autoexec -t 3 -P detailed_tree.py -- /tmp/tree-detail
"""
import bpy, math, random, sys, json
from pathlib import Path
from mathutils import Vector, Quaternion
seed=451; rng=random.Random(seed); out=Path(sys.argv[sys.argv.index('--')+1]);out.mkdir(parents=True,exist_ok=True)
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.samples=80;scene.cycles.use_denoising=False;scene.cycles.max_bounces=5
scene.render.resolution_x=900;scene.render.resolution_y=900;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX';scene.world.color=(.42,.46,.52)
def material(name,c,rough):
    m=bpy.data.materials.new(name);m.use_nodes=True
    p=m.node_tree.nodes.get('Principled BSDF');p.inputs['Base Color'].default_value=(*c,1);p.inputs['Roughness'].default_value=rough
    return m,p
bark,bp=material('Longitudinal bark',(.13,.081,.044),.81)
n=bark.node_tree.nodes;l=bark.node_tree.links
uv=n.new('ShaderNodeTexCoord');scale=n.new('ShaderNodeVectorMath');scale.operation='MULTIPLY';scale.inputs[1].default_value=(7,7,.55);l.new(uv.outputs['Generated'],scale.inputs[0])
noise=n.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=6;noise.inputs['Detail'].default_value=4;l.new(scale.outputs[0],noise.inputs['Vector'])
ramp=n.new('ShaderNodeValToRGB');ramp.color_ramp.elements[0].position=.18;ramp.color_ramp.elements[0].color=(.029,.017,.010,1);ramp.color_ramp.elements[1].position=.85;ramp.color_ramp.elements[1].color=(.22,.134,.075,1);l.new(noise.outputs['Fac'],ramp.inputs[0]);l.new(ramp.outputs[0],bp.inputs['Base Color'])
bump=n.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.32;bump.inputs['Distance'].default_value=.045;l.new(noise.outputs['Fac'],bump.inputs['Height']);l.new(bump.outputs[0],bp.inputs['Normal'])
leaves,lp=material('Leaf cuticle and transmitted light',(.06,.18,.035),.52);lp.inputs['Specular IOR Level'].default_value=.25
n=leaves.node_tree.nodes;l=leaves.node_tree.links;uv=n.new('ShaderNodeTexCoord')
noise=n.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=11;noise.inputs['Detail'].default_value=2.3;l.new(uv.outputs['Generated'],noise.inputs['Vector'])
r=n.new('ShaderNodeValToRGB');r.color_ramp.elements[0].position=.2;r.color_ramp.elements[0].color=(.018,.064,.011,1);r.color_ramp.elements[1].position=.8;r.color_ramp.elements[1].color=(.13,.31,.045,1);l.new(noise.outputs['Fac'],r.inputs[0]);l.new(r.outputs[0],lp.inputs['Base Color'])
tr=n.new('ShaderNodeBsdfTranslucent');l.new(r.outputs[0],tr.inputs[0]);mix=n.new('ShaderNodeMixShader');mix.inputs[0].default_value=.27;l.new(lp.outputs[0],mix.inputs[1]);l.new(tr.outputs[0],mix.inputs[2]);l.new(mix.outputs[0],n.get('Material Output').inputs['Surface'])
# Geometry is a curved 6x3 blade. All instances share this 20-triangle mesh.
v=[];f=[]
for i in range(6):
    u=i/5;w=.24*max(.035,math.sin(math.pi*u)**.86)
    for j in range(3):
        t=j-1;v.append((u,w*t,.075*(1-t*t)*math.sin(math.pi*u)-.052*u*u))
for i in range(5):
    for j in range(2):
        a=i*3+j;f.append((a,a+1,a+4,a+3))
leafdata=bpy.data.meshes.new('Shared curved leaf');leafdata.from_pydata(v,[],f);leafdata.materials.append(leaves);leafdata.update()
for p in leafdata.polygons:p.use_smooth=True
count=0;branches=0
def tube(points,radii):
    global branches
    c=bpy.data.curves.new('Tapered woody branch','CURVE');c.dimensions='3D';c.resolution_u=5;c.bevel_depth=1;c.bevel_resolution=2
    spl=c.splines.new('POLY');spl.points.add(len(points)-1)
    for p,co,rad in zip(spl.points,points,radii):p.co=(*co,1);p.radius=rad
    o=bpy.data.objects.new('Branch',c);bpy.context.collection.objects.link(o);c.materials.append(bark);branches+=1
def leaf(p,d,scale,roll):
    global count
    if d.length<1e-6:return
    o=bpy.data.objects.new('Shared foliage',leafdata);bpy.context.collection.objects.link(o)
    o.location=p;o.rotation_mode='QUATERNION';o.rotation_quaternion=d.normalized().rotation_difference(Vector((1,0,0))).inverted()@Quaternion((1,0,0),roll)
    o.scale=(scale,scale,scale);count+=1
def trunk(z):
    u=z/11.7;return Vector((.23*math.sin(u*2.8),.16*math.sin(u*3.2),z))
zs=[i*11.7/18 for i in range(19)];tube([trunk(z) for z in zs],[.35*(1-z/12.1)**.8+.012 for z in zs])
for j in range(6):
    a=j*math.tau/6+rng.uniform(-.2,.2);d=Vector((math.cos(a),math.sin(a),0));tube([d*.9+Vector((0,0,.035)),d*.4+Vector((0,0,.16)),trunk(.65)],[.035,.11,.16])
for i in range(26):
    t=(i+.6)/26;z=3.9+7.25*t+rng.uniform(-.22,.22);a=i*2.399963+rng.uniform(-.13,.13)
    radial=Vector((math.cos(a),math.sin(a),0));side=Vector((-radial.y,radial.x,0))
    radius=(4.3*math.sin(math.pi*(.17+.83*t))**.7+.48)*rng.uniform(.72,1.21)
    root=trunk(z);mid=root+.48*radius*radial+Vector((0,0,.65));tip=root+radius*radial+Vector((0,0,1.05+.2*rng.random()))
    tube([root,mid,tip],[.13*(1-.6*t),.067*(1-.5*t),.014])
    for k in range(9):
        u=.22+.76*(k+.3)/9
        anchor=root.lerp(mid,u*2) if u<.5 else mid.lerp(tip,2*u-1)
        sgn=(-1)**k;d=(radial*.55+side*sgn*.7+Vector((0,0,.27))).normalized()
        branch_len=(1.05+.5*rng.random())*(1-.35*t)
        end=anchor+d*branch_len;center=anchor.lerp(end,.5)+Vector((0,0,.14))
        tube([anchor,center,end],[.027,.014,.004])
        for j in range(16):
            h=(j+.4)/16;po=anchor.lerp(center,h*2) if h<.5 else center.lerp(end,(h-.5)*2)
            phi=j*2.399963+rng.uniform(-.4,.4);tangent=d.cross(Vector((0,0,1))).normalized()
            direction=(d*.4+tangent*math.sin(phi)*.85+Vector((0,0,.22+.48*math.cos(phi)))).normalized()
            leaf(po+direction*.05,direction,rng.uniform(.20,.43),rng.uniform(-.8,.8))
        # Twig bifurcations fill the crown in depth, not merely along a fan.
        tangent=d.cross(Vector((0,0,1))).normalized()
        for q in range(2):
            start=center.lerp(end,.2+.5*q)
            td=(d*.36+tangent*((-1)**q)*.72+Vector((0,0,rng.uniform(-.25,.72)))).normalized()
            length=rng.uniform(.40,.76)*(1-.18*t)
            twig_tip=start+td*length
            tube([start,start.lerp(twig_tip,.55)+Vector((0,0,.04)),twig_tip],[.011,.006,.002])
            for j in range(10):
                u=(j+.4)/10
                po=start.lerp(twig_tip,u)
                phi=j*2.399963+rng.uniform(-.35,.35)
                sideways=td.cross(Vector((0,0,1))).normalized()
                direction=(td*.47+sideways*.8*math.sin(phi)+Vector((0,0,.25+.4*math.cos(phi)))).normalized()
                leaf(po+direction*.035,direction,rng.uniform(.17,.36),rng.uniform(-.7,.7))

# Modest ground and photographic daylight; no game or scene changes.
ground,gp=material('Neutral warm earth',(.085,.075,.055),.92)
bpy.ops.mesh.primitive_plane_add(size=1600);bpy.context.object.data.materials.append(ground)
bpy.ops.object.light_add(type='SUN',location=(0,0,15));sun=bpy.context.object;sun.data.energy=3.0;sun.data.angle=.15;sun.rotation_euler=(.55,-.42,-.6)
bpy.ops.object.light_add(type='AREA',location=(-12,-15,18));light=bpy.context.object;light.data.energy=7500;light.data.size=14;light.rotation_euler=(Vector((0,0,6))-light.location).to_track_quat('-Z','Y').to_euler()
bpy.ops.object.camera_add(location=(14,-24,8.4));cam=bpy.context.object;scene.camera=cam;cam.data.type='ORTHO';cam.data.ortho_scale=15.4;cam.rotation_euler=(Vector((0,0,6.0))-cam.location).to_track_quat('-Z','Y').to_euler()
scene.render.filepath=str(out/'detailed-tree.png');bpy.ops.render.render(write_still=True)
(out/'detailed-tree.json').write_text(json.dumps({'seed':seed,'leaf_instances':count,'shared_leaf_faces':len(leafdata.polygons),'leaf_triangles':count*len(leafdata.polygons)*2,'branches':branches,'samples':scene.cycles.samples,'engine':'Cycles CPU','scope':'offline decorative asset, not game runtime'},indent=2))
