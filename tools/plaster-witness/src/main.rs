//! Neutral architectural plaster material witness, no game state.
use glam::{Mat4,Vec3};
use std::path::Path;
use wiel_engine::{camera::TacticalCamera,content::Content,lighting::{Lighting,SceneLook,Sky,View},mesh::{MeshKind,MeshTraits,optimize,builder::*},renderer::{Renderer,Options},textures::TexturePack,types::*};
fn main()->Result<(),Box<dyn std::error::Error>> {
 let root=std::env::args().nth(1).ok_or("Usage: neutral_plaster_witness <fixture_directory> <pack_name> ...")?;let root=Path::new(&root);let dir=root.join("native");std::fs::create_dir_all(&dir)?;
 let tags=std::env::args().skip(2).collect::<Vec<_>>();
 let packs:Vec<_>=tags.iter().map(|t|std::fs::read(root.join(format!("{t}.wtx"))).unwrap()).collect();
 let parsed:Vec<_>=packs.iter().map(|p|TexturePack::parse(p).unwrap()).collect();assert!(parsed.iter().all(|p|p.layer_count()==1));
 // Neutral room: only plaster wall panels use MAT_PLAIN. Floor and trim are separate controls.
 let mut wall=MeshBuilder::new(MAT_PLAIN);
 let tinted=srgb(0.72,0.70,0.66);
 wall.bx(v3(0.,1.35,-1.2),v3(4.6,2.7,0.10),tinted);
 wall.bx(v3(-2.35,1.35,0.),v3(0.1,2.7,2.5),tinted);
 let mut floor=MeshBuilder::new(MAT_WOOD);floor.bx(v3(0.,-0.04,0.7),v3(4.8,0.08,4.1),srgb(0.56,0.49,0.42));
 let mut trim=MeshBuilder::new(MAT_WOOD);
 trim.rbox(v3(0.,0.055,-1.135),v3(4.6,0.11,0.032),0.004,srgb(0.35,0.28,0.18));
 trim.rbox(v3(-2.29,0.055,0.),v3(0.032,0.11,2.4),0.004,srgb(0.35,0.28,0.18));
 let meshes=vec![optimize(wall.finish(),MeshTraits{kind:MeshKind::Full,..Default::default()}),optimize(floor.finish(),MeshTraits{kind:MeshKind::Full,..Default::default()}),optimize(trim.finish(),MeshTraits{kind:MeshKind::Full,..Default::default()})];
 let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};let opts=Options{size:(960,540),..Default::default()};let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));let mut cam=TacticalCamera::new(960.0/540.0);cam.fov_y=36.0_f32.to_radians();
 for (view,eye,target,sun) in [
 ("repeat",Vec3::new(0.,1.35,1.45),Vec3::new(0.,1.35,-1.15),Vec3::new(-0.4,0.52,0.76)),
 ("room",Vec3::new(1.8,1.55,3.15),Vec3::new(0.,1.25,-1.10),Vec3::new(-0.4,0.52,0.76)),
 ("macro",Vec3::new(0.22,1.42,-0.20),Vec3::new(0.,1.35,-1.15),Vec3::new(-0.4,0.52,0.76)),
 ("grazing",Vec3::new(1.55,1.36,-0.70),Vec3::new(0.,1.33,-1.15),Vec3::new(0.92,0.34,0.10)),
 ("heldout",Vec3::new(-0.8,1.55,0.45),Vec3::new(-0.15,1.28,-1.15),Vec3::new(0.75,0.38,0.54))] {
  let look=SceneLook{lighting:Lighting{sun_dir:sun.normalize(),sun_color:[1.,0.94,0.85],ambient:0.52,sky_color:[0.58,0.65,0.73],ground_color:[0.32,0.28,0.24],fog_color:[0.58,0.64,0.70],fog_start:40.,fog_end:120.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
  cam.target=target;cam.cinematic=Some((eye,target));
  for tag in std::iter::once("procedural").chain(tags.iter().map(String::as_str)).chain(std::iter::once("restore")) {
   renderer.set_texture_pack(None);
   if let Some(i)=tags.iter().position(|a|a==tag){renderer.set_texture_pack(Some(&parsed[i]));}
   renderer.begin_frame(cam.eye_position(),cam.target,cam.view_proj(),cam.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
   for i in 0..3usize{renderer.submit_static(MeshIndex(i),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,4.0);}
   renderer.screenshot_request=Some(dir.join(format!("{view}-{tag}.png")));
   let t=std::time::Instant::now();let st=renderer.render();println!("{view} {tag} DRAW={} TRI={} WALL_MS={:.3}",st.draw_calls,st.triangles,t.elapsed().as_secs_f64()*1000.);
  }
 }
 Ok(())
}
