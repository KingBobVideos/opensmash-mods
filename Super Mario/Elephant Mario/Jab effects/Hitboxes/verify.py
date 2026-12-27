import re,subprocess as sp,os,pathlib,sys,tempfile
p=pathlib.Path(__file__).resolve().parent
text=(p/'src/lib.rs').read_text(encoding='utf-8-sig')
consts=sorted(set(re.findall(r'\*([A-Z][A-Z_]+)',text)))
body=text[text.index('// Inclusive'):].replace('#[skyline::main(name="elephant_attacks")]','')
body=body[:body.index('unsafe fn stock')]+body[body.index('// Dispatch'):]
body=body.replace('println!','eprintln!').replace('flight::register();','').replace('unsafe {pipe::register();}', '')
stub=(p/'harness.rs').read_text(encoding='utf-8-sig')
with tempfile.TemporaryDirectory() as tmp:
 f=pathlib.Path(tmp)/'events.rs'
 f.write_text(stub+'\n'+'\n'.join(f'const {s}:&i32=&{i};' for i,s in enumerate(consts))+'\n'+body)
 sp.run(['rustc','--edition=2021','-C','linker=lld-link.exe',str(f),'-o',str(f.with_suffix('.exe'))],check=True)
 trace=sp.check_output([str(f.with_suffix('.exe'))],text=True)
(p/'trace.txt').write_text(trace)
events={}
for line in trace.splitlines():
 typ,*args=line.split()
 if typ=='move':
  name=args[0][5:];seq=events[name]=[];time=0;active=False
 elif typ=='frame':
  assert int(args[0])>time
  time=int(args[0])
 else:
  if typ=='hit':
   assert args[2]==('handl' if name in ('specialairhi','specialhi') else 'top') and args[0]=='0' and args[9]=='0' and args[27]=='true'
   if name.startswith('attack1') or name=='attacklw3':assert float(args[11])>0 and float(args[14])>float(args[11])
   active=True
  if typ=='clear':assert active;active=False
  if typ in ['on','off']:args=[consts[int(args[0])]]
  seq.append([time,typ,args])
expected={'attacklw4':[],'attackhi4':[(9,11),(12,22)],'specialhi':[(6,18)],'specialairhi':[(6,18)],'specialhidrop':[],'attack11':[(5,8)],'attack12':[(6,10)],'attack13':[(7,11)],'attacklw3':[(5,9),(17,21),(32,38)],'attackdash':[(7,14),(15,18)],'attackairn':[(4,7),(8,23)],'attackairhi':[(9,19)],'attackairlw':[(16,31)],'landingairlw':[(1,3)]}
assert set(events)==set(expected)
import json
result={}
for name,seq in events.items():
 phases=result[name]=[]
 for f,k,a in seq:
  if k=='hit':
   for v in phases:
    if not v['last'] and v['first']<f:v['last']=f-1
   phases.append(dict(first=f,last=None,damage=float(a[3]),angle=int(a[4]),growth=int(a[5]),base=int(a[7]),radius=float(a[8]),height=float(a[10]),near=float(a[11]),far=float(a[14] if a[14]!='nil' else a[11]),bone=a[2]))
  if k=='clear':
   for v in phases:
    if not v['last']:v['last']=f-1
 if name=='attacklw4':
  assert [(f,a[0]) for f,k,a in seq if k=='on']==[(13,'FIGHTER_STATUS_ATTACK_FLAG_START_SMASH_HOLD')]
  assert [f for f,k,a in seq if k=='articles']==[18]
  assert not phases
 assert [(v['first'],v['last']) for v in phases]==expected[name]
 assert sum(k=='clear' for f,k,a in seq)==(3 if name=='attacklw3' else int(name not in ('attacklw4','specialhidrop')))
 if name=='attackhi4':assert [(f,a[0]) for f,k,a in seq if k=='on']==[(6,'FIGHTER_STATUS_ATTACK_FLAG_START_SMASH_HOLD')]
 if name in ('attack11','attack12'):assert any('FIGHTER_STATUS_ATTACK_FLAG_ENABLE_COMBO' in a for _,k,a in seq if k=='on')
 if name in ('attackairlw','attackairn','attackairhi'):assert [k for _,k,a in seq if k in ('on','off') and 'ENABLE_LANDING' in a[0]]==['on','off']
 assert [(f,a) for f,k,a in seq if k=='lift']==([(8,['0','1.35','0'])] if name=='attackairhi' else [])
 if name=='attackairhi':assert [f for f,k,a in seq if k in ('on','off')]==[3,38]
 rates=[(f,float(a[0])) for f,k,a in seq if k=='rate']
 assert not rates
 if name=='attackairlw':assert [f for f,k,a in seq if k=='off' and 'ENABLE_LANDING' in a[0]]==[33]
 assert [f for f,k,a in seq if k=='trans']==([1] if name=='attackdash' else [])
 if name in ['attack11','attack12']:
  assert [f for f,k,a in seq if k=='on']==[15 if name=='attack11' else 16]*2
 speeds=[(f,a) for f,k,a in seq if k=='speed']
 assert speeds==([(3,['0','0.65']),(16,['0','-3.8'])] if name=='attackairlw' else [])
 for i,(f,k,a) in enumerate(seq):
  if k=='speed':
   flag=['FIGHTER_INSTANCE_WORK_ID_FLAG_NO_SPEED_OPERATION_CHK']
   assert seq[i-1]==[f,'on',flag] and seq[i+1]==[f,'off',flag]
 print(name,expected[name],speeds)
(p/'hitboxes.json').write_text(json.dumps(result,indent=2))









