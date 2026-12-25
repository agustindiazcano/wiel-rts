//! Offline ornamental tree and palm meshes; no runtime registration.
mod mesh;
use std::io::{BufWriter,Write};
use std::path::Path;
use wiel_engine::types::{MeshData,MAT_FOLIAGE};

fn write_ply(path: &Path, data: &MeshData) -> std::io::Result<()> {
    let mut out=BufWriter::new(std::fs::File::create(path)?);
    writeln!(out,"ply\nformat ascii 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face {}\nproperty list uchar int vertex_indices\nend_header",data.vertices.len(),data.indices.len()/3)?;
    for v in &data.vertices {
        // PLY RGB is display-encoded. Convert the engine's linear UNORM colour.
        let rgb=v.color[..3].iter().map(|&x| {let t=x as f32/255.;(255.*if t<=0.0031308 {12.92*t} else {1.055*t.powf(1./2.4)-0.055}).round() as u8}).collect::<Vec<_>>();
        writeln!(out,"{} {} {} {} {} {}",v.position[0],v.position[2],v.position[1],rgb[0],rgb[1],rgb[2])?;
    }
    for t in data.indices.chunks_exact(3) { writeln!(out,"3 {} {} {}",t[0],t[2],t[1])?; }
    Ok(())
}

fn main() -> std::io::Result<()> {
    let target=std::env::args_os().nth(1).expect("output folder");
    let dir=Path::new(&target);std::fs::create_dir_all(dir)?;
    for (name,make) in [("tree",mesh::tree_lod as fn(usize)->MeshData),("palm",mesh::palm_lod)] {
        for lod in 0..3 {
            let data=make(lod);
            println!("{} LOD{}: {} vertices, {} triangles, {} leaf vertices",name,lod,data.vertices.len(),data.indices.len()/3,data.vertices.iter().filter(|v|v.color[3]==MAT_FOLIAGE).count());
            write_ply(&dir.join(format!("{name}-{lod}.ply")),&data)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_visual_levels_have_finite_valid_geometry(){
        for (make,cap) in [(mesh::tree_lod as fn(usize)->MeshData,784),(mesh::palm_lod,336)]{
            let mut previous=usize::MAX;
            for lod in 0..3{
                let v=make(lod);let count=v.indices.len()/3;
                assert!(count<=cap && count<previous && count>0);
                assert_eq!(v.indices.len()%3,0);
                assert!(v.indices.iter().all(|&i| (i as usize)<v.vertices.len()));
                assert!(v.vertices.iter().all(|p|p.position.iter().all(|x|x.is_finite())));
                assert!(v.vertices.iter().any(|p|p.color[3]==MAT_FOLIAGE));
                previous=count;
            }
        }
    }
    #[test]
    fn palms_have_fixed_deterministic_detail_counts(){
        for (lod,count) in [336,218,154].into_iter().enumerate() {
            let a=mesh::palm_lod(lod);let b=mesh::palm_lod(lod);
            assert_eq!(a.indices.len()/3,count);assert_eq!(a.indices,b.indices);
            assert_eq!(a.vertices.iter().map(|v|(v.position.map(f32::to_bits),v.color)).collect::<Vec<_>>(),b.vertices.iter().map(|v|(v.position.map(f32::to_bits),v.color)).collect::<Vec<_>>());
        }
    }
}
