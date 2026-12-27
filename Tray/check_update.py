"""Run the actual update decision with an in-memory tray/host double."""
import subprocess
import tempfile
from pathlib import Path

src = Path(__file__).with_name("tray.c").read_text(encoding="utf-8")
postpone = src[src.index("static void postpone"):src.index("static void info")]
offer = src[src.index("static void offer_update"):src.index("static void menu")]
code = r'''
#include <assert.h>
#include <wchar.h>
static int checking_update,closing,checking,waiting,trial,child,known,state;
static int ready,paused,broken,requested,decision,destroyed,wnd;
static const wchar_t *update_status;
static int tray_update_ready(void){return ready;}
static int tray_update_finish(int install){assert(ready);ready=0;decision=install;return !broken;}
static int flag(const wchar_t *name){assert(!wcscmp(name,L"Pause"));return paused;}
static void DestroyWindow(int h){assert(h==wnd);destroyed=1;}
static void request(int action){requested=action;if(!broken)closing=action;}
static void init(void){
 checking_update=known=child=state=ready=1;
 closing=checking=waiting=trial=paused=broken=requested=destroyed=0;
 decision=-1;
}
''' + postpone + offer + r'''
int main(void){
 init();offer_update(1);assert(requested==3&&decision==-1&&!destroyed);
 init();broken=1;offer_update(1);assert(requested==3&&decision==0);
 init();ready=0;offer_update(1);assert(!requested&&decision==-1);
 init();child=0;paused=1;offer_update(1);assert(!requested&&decision==1&&destroyed);
 init();offer_update(0);assert(!requested&&!destroyed);
 init();offer_update(-1);assert(!requested&&!destroyed);
 for(int i=0;i<8;i++){
   init();
   switch(i){
    case 0:closing=2;break;
    case 1:checking=1;break;
    case 2:waiting=1;break;
    case 3:trial=1;break;
    case 4:child=0;break;
    case 5:known=0;break;
    case 6:state=2;break;
    case 7:state=4;break;
   }
   offer_update(1);
   assert(!requested&&decision==0&&!destroyed);
 }
}
'''
with tempfile.TemporaryDirectory() as work:
    test = Path(work) / "probe.c"
    exe = Path(work) / "probe"
    test.write_text(code, encoding="utf-8")
    subprocess.run(["cc", "-std=c11", "-Wall", "-Wextra", "-Werror", str(test), "-o", str(exe)], check=True)
    subprocess.run([str(exe)], check=True)
print("Tray-Freigabe OK")
