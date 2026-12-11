from pathlib import Path
import hashlib,struct,sys
source=Path(sys.argv[1]);destination=Path(sys.argv[2])
b=bytearray(source.read_bytes())
assert hashlib.sha256(b).hexdigest()=='10db27493e734b30487dcb315d4634136aeec1730d0189d60a21d022dbf40562'
assert b[0x178ac:0x178b8].hex()=='888d00b008911f91087976b8'
# OpenSmash pre-applies the official Smashline patch listed in skyline_seed/patches.txt.
# Preserve the entire safeguard and change only this expected word in its signature data.
struct.pack_into('<I',b,0x178b4,0xd503201f)
destination.write_bytes(b)
