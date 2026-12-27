"""Generate a private build tree. Never writes to the original r21 directory."""
from pathlib import Path
import shutil,sys,subprocess as sp,os,hashlib
here=Path(__file__).resolve().parent
os.chdir(here)
base=Path(sys.argv[1]).resolve() if Path(sys.argv[1]).is_absolute() else here/ sys.argv[1]
out=here/'build'
for ln in Path('r21.sha256').read_text().splitlines():
 h,f=ln.split('  ',1)
 if hashlib.sha256((base/f).read_bytes()).hexdigest()!=h:raise RuntimeError('Abweichender r21-Stand: '+f)
shutil.copytree(base/'src',out/'src',dirs_exist_ok=True)
for f in ['Cargo.toml','Cargo.lock']:shutil.copyfile(base/f,out/f)
s=out/'src'
def append(f,more):
 with (s/f).open('a') as h:h.write('\n'+more+'\n')
def tap(needle,value):
 p=s/'lib.rs';x=p.read_text();assert x.count(needle)==1,needle
 p.write_text(x.replace(needle,value))
# Only observer taps, private state accessors and a separate entry point.
tap('    for () in requests {','    if !cfg!(test){tray::attach(&state);}\n    for () in requests {')
tap('        let result = {\n            let mut c = core.lock()', '        let _reply = tray::Reply::begin();\n        let result = {\n            let mut c = core.lock()')
tap('        Ok(r)\n    }\n    fn request','        tray::changed();\n        Ok(r)\n    }\n    fn request')
tap('        if let Err(e) = core.measured(stamp, start, cards) {','        tray::sample(&cards);\n        if let Err(e) = core.measured(stamp, start, cards) {')
tap('            return Err(e);\n        }\n    }\n    Err(io::Error::other("Planer beendet"))','            return Err(e);\n        }\n        tray::changed();\n    }\n    Err(io::Error::other("Planer beendet"))')
append('lib.rs','mod tray;')
append('tentakel/tests.rs',Path('tray_tests.rs').read_text())
append('ledger/tentakel.rs',Path('view.rs').read_text())
shutil.copyfile('host.rs',s/'tray.rs')
for file in ('main.rs','update.rs','update.ps1','build-windows.ps1','VERSION'):
 shutil.copyfile(file,s/file)
if 'test' in sys.argv:
 sp.run(['cargo','test','--offline','--locked','--lib'],cwd=out,check=True)
 sys.exit()
target='x86_64-pc-windows-gnu'
pre='x86_64-w64-mingw32-'
sp.run([pre+'gcc','-std=gnu11','-Wall','-Wextra','-Werror','-Os','-c','tray.c','-o','build/tray.o'],check=True)
sp.run([pre+'windres','--preprocessor='+os.environ.get('WINDCPP',pre+'cpp'),'-i','tray.rc','-o','build/icons.o'],check=True)
os.environ['RUSTFLAGS']='-C target-cpu=x86-64 -C strip=symbols'
os.environ['CARGO_TARGET_DIR']=str(out/'target')
sp.run(['cargo','rustc','--locked','--offline','--release','--target',target,'--bin','gpuschlopf','--','-C','link-arg='+str(out/'tray.o'),'-C','link-arg='+str(out/'icons.o'),*sum([['-C','link-arg=-l'+k] for k in ['shell32','user32','gdi32','advapi32','ole32','kernel32','mingwex','msvcrt','kernel32']],[])],cwd=out,check=True)
shutil.copyfile(out/'target'/target/'release/gpuschlopf.exe','GPUSchlopf-Tray.exe')
