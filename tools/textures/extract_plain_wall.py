"""Extract only an optional neutral layer-4 WTX1 fixture; no changes to original."""
from pathlib import Path
import argparse
import struct

HEADER=struct.Struct("<4sHHII")
ENTRY=4+2*512*512
def extract(data):
    if len(data)<HEADER.size:raise ValueError("Truncated header")
    magic,dim,count,flags,reserved=HEADER.unpack_from(data)
    if (magic,dim,flags,reserved)!=(b"WTX1",512,1,0) or len(data)!=HEADER.size+count*ENTRY:
        raise ValueError("Expected exact 512x512 compressed WTX1")
    found=[data[i:i+ENTRY] for i in range(HEADER.size,len(data),ENTRY) if data[i]==4]
    if len(found)!=1 or found[0][1:4]!=b"\0\0\0":
        raise ValueError("Missing or duplicate neutral wall entry")
    return HEADER.pack(b"WTX1",512,1,1,0)+found[0]

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("base",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    result=extract(a.base.read_bytes())
    with a.output.open("xb") as f:
        f.write(result)
