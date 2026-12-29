"""Optional neutral gallery preview for the six PLYs exported by main.rs."""
import bpy, sys
from pathlib import Path
from mathutils import Vector
root=Path(sys.argv[sys.argv.index('--')+1])
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
scene=bpy.context.scene
scene.render.engine='CYCLES';scene.cycles.samples=96;scene.cycles.use_denoising=False
scene.render.resolution_x=960;scene.render.resolution_y=540;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX'
scene.world.color=(.16,.18,.20)
def material(name,base):
    m=bpy.data.materials.new(name);m.use_nodes=True
    p=m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value=(*base,1)
    p.inputs['Roughness'].default_value=.76
    return m
stage=material('Matte gallery floor',(.055,.065,.07))
bpy.ops.mesh.primitive_plane_add(size=200);bpy.context.object.data.materials.append(stage)
def light(name,loc,power,size,color):
    bpy.ops.object.light_add(type='AREA',location=loc)
    o=bpy.context.object;o.name=name;o.data.energy=power;o.data.shape='DISK';o.data.size=size;o.data.color=color
    o.rotation_euler=(Vector((0,0,3))-o.location).to_track_quat('-Z','Y').to_euler()
light('Key',(-10,-12,20),3500,16,(1,.91,.76))
light('Rim',(8,12,18),4500,12,(.72,.84,1))
bpy.ops.object.camera_add(location=(0,-35,10.2))
cam=bpy.context.object;scene.camera=cam;cam.data.type='ORTHO'
def show(kind,spacing,scale,center):
    meshes=[]
    for lod in range(3):
        bpy.ops.wm.ply_import(filepath=str(root/f'{kind}-{lod}.ply'))
        o=bpy.context.object;meshes.append(o);o.location.x=(lod-1)*spacing
        m=material(f'{kind} vertex colors {lod}',(.25,.35,.15));o.data.materials.append(m)
        if o.data.color_attributes:
            a=m.node_tree.nodes.new('ShaderNodeVertexColor');a.layer_name=o.data.color_attributes[0].name
            m.node_tree.links.new(a.outputs['Color'],m.node_tree.nodes.get('Principled BSDF').inputs['Base Color'])
    cam.rotation_euler=(Vector((0,0,center))-cam.location).to_track_quat('-Z','Y').to_euler()
    cam.data.ortho_scale=scale
    scene.render.filepath=str(root/f'{kind}-gallery.png');bpy.ops.render.render(write_still=True)
    for o in meshes:bpy.data.objects.remove(o,do_unlink=True)
show('tree',9.2,31.8,6.1)
show('palm',5.5,19.5,3.1)
