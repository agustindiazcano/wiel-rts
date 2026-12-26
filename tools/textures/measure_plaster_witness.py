"""Measure matched native neutral wall stills, not photorealism or GPU timing."""
from pathlib import Path
import argparse
import json
import numpy as np
from PIL import Image

def measure(directory):
    def rgb(view,tag):
        return np.asarray(Image.open(directory/f"{view}-{tag}.png").convert("RGB"),dtype=float)
    period=.25*540/(2*2.6*np.tan(np.deg2rad(36)/2))
    def stripe(profile):
        x=np.arange(len(profile),dtype=float);z=x/max(len(x)-1,1)*2-1
        design=np.column_stack([np.ones_like(z),z,z*z]+[
            f(2*np.pi*x*k/period) for k in range(1,7) for f in [np.sin,np.cos]])
        coefficient=np.linalg.lstsq(design,profile,rcond=None)[0]
        return float(np.sqrt(np.mean((design[:,3:]@coefficient[3:])**2)))
    stripes={}
    for tag in ["procedural","current-hd-wall","white-crop-matte-final"]:
        lum=rgb("repeat",tag)@[.2126,.7152,.0722]
        roi=lum[100:440,160:800]
        stripes[tag]=[stripe(roi.mean(0)),stripe(roi.mean(1))]
    error={}
    for view in ["repeat","room","macro","grazing","heldout"]:
        raw=rgb(view,"white-crop-matte-raw")
        def rmse(tag):
            return float(np.sqrt(np.mean((rgb(view,tag)-raw)**2)))
        error[view]={"stock":rmse("white-crop-matte-original"),"optimized":rmse("white-crop-matte-final"),
                     "restored":bool(np.array_equal(rgb(view,"procedural"),rgb(view,"restore")))}
    ca=rgb("room","current-hd-wall")[505:535,450:600]
    cb=rgb("room","white-crop-matte-final")[505:535,450:600]
    return {"projected_tile_period_pixels":period,"repeat_harmonic_rms_codes":stripes,
            "native_rgb_rmse_vs_raw":error,"floor_control_roi_exact":bool(np.array_equal(ca,cb))}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("native_dir",type=Path)
    print(json.dumps(measure(p.parse_args().native_dir),indent=2))
