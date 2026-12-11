"""Check ANIM 2.0/2.1 string-pointer alignment; --fix preserves animation payload bytes.
Usage: python align_animation_strings.py <animation-folder> [--fix]
The game reserves relative-string bit 0 for a runtime pointer tag.
"""
from pathlib import Path
import argparse, struct

def fields(data):
    if data[:4]!=b'HBSS' or data[16:20]!=b'MINA' or data[20:24] not in [b'\x02\0\0\0', b'\x02\0\x01\0']:
        raise ValueError('Unsupported ANIM format')
    def u(at):
        if not 0<=at<=len(data)-8: raise ValueError('Invalid array/pointer field')
        return struct.unpack_from('<Q',data,at)[0]
    result=[0x20]; groups=0x28+u(0x28)
    if u(0x30)>64: raise ValueError('Invalid group count')
    for i in range(u(0x30)):
        g=groups+i*24; nodes=g+8+u(g+8)
        if u(g+16)>10000: raise ValueError('Invalid node count')
        for j in range(u(g+16)):
            n=nodes+j*24; result.append(n); tracks=n+8+u(n+8)
            if u(n+16)>1024: raise ValueError('Invalid track count')
            result.extend(tracks+k*32 for k in range(u(n+16)))
    return result

def repair(data):
    out=bytearray(data); changed=[]
    for field in fields(data):
        offset=struct.unpack_from('<Q',data,field)[0]
        if not offset&1: continue
        start=field+offset
        if not 0<=start<len(data): raise ValueError('Invalid string offset')
        end=data.index(0,start); text=data[start:end+1]
        out.extend(b'\0'*((-len(out))%4)); at=len(out); out.extend(text)
        struct.pack_into('<Q',out,field,at-field); changed.append(field)
    allowed={f+k for f in changed for k in range(8)}
    assert all(a==b or i in allowed for i,(a,b) in enumerate(zip(data,out)))
    return bytes(out),changed

if __name__=='__main__':
    ap=argparse.ArgumentParser();ap.add_argument('folder',type=Path);ap.add_argument('--fix',action='store_true');a=ap.parse_args()
    affected=0
    for p in sorted(a.folder.glob('*.nuanmb')):
        data,changes=repair(p.read_bytes())
        if changes:
            affected+=1; print(p.name,len(changes),'unaligned strings')
            if a.fix: p.write_bytes(data)
    print('Affected clips:',affected)
    raise SystemExit(1 if affected and not a.fix else 0)
