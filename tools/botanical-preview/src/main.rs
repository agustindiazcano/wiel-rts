//! Isolated decorative mesh preview; does not compile or load game state or gameplay.
use glam::Vec3;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;
#[path = "../../../src/game/models/foliage_tree_art.rs"]
mod art;

// Same generic folded blade construction used by the game tree generator.
fn leaf(b: &mut MeshBuilder, p: Vec3, d: Vec3, len: f32, wide: f32, base: Rgb, tip: Rgb, bend: i8) {
    let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * wide * 0.5;
    let mid = p + d * len * 0.5 + Vec3::Y * len * 0.06;
    let end = p + d * len - Vec3::Y * len * 0.26;
    let n = (Vec3::Y + d * 0.35).normalize();
    b.blade(p, mid - side, mid + side, n, base, lerp_rgb(base, tip, 0.6), bend / 2);
    b.blade(mid + side, mid - side, end, n, lerp_rgb(base, tip, 0.6), tip, bend);
}
fn same(a: &MeshData, b: &MeshData) -> bool {
    a.indices == b.indices && a.vertices.len() == b.vertices.len()
        && a.vertices.iter().zip(&b.vertices).all(|(x,y)|x.position==y.position && x.normal==y.normal && x.color==y.color)
}
fn bounds(m:&MeshData)->([f32;3],[f32;3]){
    let mut lo=[f32::INFINITY;3]; let mut hi=[f32::NEG_INFINITY;3];
    for v in &m.vertices {for j in 0..3{lo[j]=lo[j].min(v.position[j]);hi[j]=hi[j].max(v.position[j]);}}
    (lo,hi)
}
fn dump(m:&MeshData,path:&Path)->std::io::Result<()> {
    let mut w=BufWriter::new(File::create(path)?);
    writeln!(w,"ply\nformat ascii 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar material\nelement face {}\nproperty list uchar int vertex_indices\nend_header",m.vertices.len(),m.indices.len()/3)?;
    // Coordinate conversion Y-up game → Z-up witness; preserve packed linear RGB.
    for v in &m.vertices {writeln!(w,"{} {} {} {} {} {} {}",v.position[0],-v.position[2],v.position[1],v.color[0],v.color[1],v.color[2],v.color[3])?;}
    for f in m.indices.chunks_exact(3) {writeln!(w,"3 {} {} {}",f[0],f[1],f[2])?;}
    Ok(())
}

/// Render the exact two meshes with the pinned renderer in a neutral garden specimen scene.
/// No game world, actions, UI, units, or gameplay are loaded.
fn render_pair(base:MeshData,trial:MeshData,dir:&Path)->Result<(),Box<dyn std::error::Error>>{
    use wiel_engine::camera::TacticalCamera;
    use wiel_engine::content::Content;
    use wiel_engine::glam::Mat4;
    use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
    use wiel_engine::mesh::{optimize,MeshKind,MeshTraits};
    use wiel_engine::mesh::grid::grid;
    use wiel_engine::renderer::{Options,Renderer};
    let ground=grid(36.0,MAT_TERRAIN,|_,_|0.0,|_,_,_,_|[0.16,0.19,0.12]);
    let meshes=vec![
        optimize(ground,MeshTraits{kind:MeshKind::Terrain,casts_shadow:false,..Default::default()}),
        optimize(base,MeshTraits{kind:MeshKind::Full,shadow_mesh:Some(MeshIndex(3)),..Default::default()}),
        optimize(trial,MeshTraits{kind:MeshKind::Full,shadow_mesh:Some(MeshIndex(3)),..Default::default()}),
        optimize(art::tree(2,false,leaf),MeshTraits{kind:MeshKind::Full,..Default::default()})];
    let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
    let opts=Options{size:(960,540),..Default::default()};
    let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));
    let look=SceneLook {
        lighting:Lighting{sun_dir:Vec3::new(-0.55,0.68,-0.48).normalize(),
            sun_color:[1.05,0.96,0.82],ambient:0.44,sky_color:[0.48,0.60,0.78],
            ground_color:[0.24,0.19,0.13],fog_color:[0.58,0.64,0.70],fog_start:40.0,fog_end:120.0,flashlight:0.0},
        sky:Sky::default(),clear_water:false,waves:0.0,sea:None,view:View::Eye,scene:0,
    };
    let mut cam=TacticalCamera::new(960.0/540.0);cam.fov_y=35.0_f32.to_radians();
    for (name,eye,target) in [
        ("whole",Vec3::new(19.0,12.0,19.0),Vec3::new(0.0,6.5,0.0)),
        ("crown",Vec3::new(10.5,11.0,10.5),Vec3::new(0.0,10.0,0.0))] {
        cam.target=target;cam.cinematic=Some((eye,target));
        for (tag,index) in [("baseline",1usize),("candidate",2)] {
            renderer.begin_frame(cam.eye_position(),cam.target,cam.view_proj(),cam.frustum(),GraphicsMode::Photoreal,&look,0.0,Vec3::ZERO,Vec3::Z,0.0);
            renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::IDENTITY,[1.0;4]),Vec3::ZERO,0.0);
            renderer.submit_static(MeshIndex(index),InstanceRaw::new(Mat4::IDENTITY,[1.0;4]),Vec3::new(0.0,6.5,0.0),10.0);
            renderer.screenshot_request=Some(dir.join(format!("engine-{name}-{tag}.png")));
            renderer.render();
        }
    }
    Ok(())
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    let dir=std::env::args().nth(1).unwrap_or("botanical-preview-output".into());std::fs::create_dir_all(&dir)?;
    for level in 0..3 {
        let start=std::time::Instant::now();let base=art::tree(level,false,leaf);let t0=start.elapsed();
        let start=std::time::Instant::now();let trial=art::tree(level,true,leaf);let t1=start.elapsed();
        if level!=0 {assert!(same(&base,&trial),"distant visual LOD must remain identical");}
        let (lo,hi)=bounds(&base);let (lo2,hi2)=bounds(&trial);
        for j in 0..3 {assert!((lo[j]-lo2[j]).abs()<1.5 && (hi[j]-hi2[j]).abs()<1.5);}
        assert!(trial.indices.iter().all(|i|(*i as usize)<trial.vertices.len()));
        assert!(trial.indices.len()/3<=5600);
        println!("LOD {level}: triangles {} -> {}, vertices {} -> {}, one build {:?} -> {:?}; actual bounds {:?} {:?} -> {:?} {:?}",base.indices.len()/3,trial.indices.len()/3,base.vertices.len(),trial.vertices.len(),t0,t1,lo,hi,lo2,hi2);
        if level==0 {dump(&base,&Path::new(&dir).join("baseline.ply"))?;dump(&trial,&Path::new(&dir).join("candidate.ply"))?;}
    }
    if std::env::args().any(|a|a=="--render"){render_pair(art::tree(0,false,leaf),art::tree(0,true,leaf),Path::new(&dir))?;}
    Ok(())
}
