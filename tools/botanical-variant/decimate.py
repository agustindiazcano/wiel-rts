import bpy, json, pathlib, math
from mathutils import Vector
import sys
ROOT=pathlib.Path(sys.argv[sys.argv.index('--')+1]).resolve()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(ROOT/'potted_plant_02_1k.gltf'))
objs=[o for o in bpy.context.scene.objects if o.type=='MESH']
for o in objs: print('SOURCE',o.name,len(o.data.polygons),[m.name for m in o.data.materials],tuple(o.dimensions))
# Camera-independent geometry, not runtime material. Sample all triangle UV corners after simplification.
for tag,budget in [('medium',(300,1200,150)),('high',(600,2600,280))]:
 out=[]
 for original in objs:
  o=original.copy();o.data=original.data.copy();bpy.context.collection.objects.link(o)
  leaf='leaves' in o.data.materials[0].name
  kind='leaf' if leaf else ('soil' if len(o.data.polygons)>20000 else 'pot')
  target=budget[{'pot':0,'leaf':1,'soil':2}[kind]]
  m=o.modifiers.new('Controlled collapse','DECIMATE');m.ratio=min(1.0,target/len(o.data.polygons));m.use_collapse_triangulate=True
  bpy.context.view_layer.objects.active=o;bpy.ops.object.modifier_apply(modifier=m.name)
  me=o.data;me.calc_loop_triangles();uv=me.uv_layers.active.data
  # use world position, convert Blender Z-up to engine Y-up
  mat=o.matrix_world;nm=mat.to_3x3().inverted().transposed()
  def trans(v):return [v.x,v.z,-v.y]
  tris=[]
  for tri in me.loop_triangles:
   vs=[]
   for li,vi in zip(tri.loops,tri.vertices):
    v=me.vertices[vi];pos=trans(mat@v.co);nor=trans((nm@v.normal).normalized());u=uv[li].uv
    vs.append([*pos,*nor,u.x,1-u.y])
   tris.append(vs)
  out.append({'kind':kind,'triangles':tris})
  print(tag,kind,'tri',len(tris))
  bpy.data.objects.remove(o,do_unlink=True)
 (ROOT/f'{tag}.json').write_text(json.dumps(out,separators=(',',':')))
