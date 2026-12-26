"""Run the actual configuration functions against a temporary in-memory test double."""
from pathlib import Path
import tempfile,subprocess
s=Path("tray.c").read_text()
api=s[s.index("static int startup"):s.index("static void redraw")]
code=r'''
#include <assert.h>
#include <wchar.h>
#include <stdio.h>
#include <string.h>
typedef unsigned DWORD;
typedef int LONG;
#define ERROR_SUCCESS 0
#define ERROR_FILE_NOT_FOUND 2
#define ERROR_PATH_NOT_FOUND 3
#define ERROR_FILENAME_EXCED_RANGE 206
#define RRF_RT_ANY 0
#define RRF_RT_REG_SZ 1
#define RRF_RT_REG_DWORD 2
#define REG_DWORD 2
#define REG_SZ 1
#define HKEY_CURRENT_USER 0
#define MB_ICONWARNING 1
#define COUNT(x) (sizeof(x)/sizeof(*(x)))
#define FAILED(x) ((x)<0)
#define StringCchPrintfW swprintf
#define lstrcmpiW wcscasecmp
static wchar_t exe[1024]=L"C:\\Programme mit Leerzeichen\\Krake.exe",reg[1024];
static int warnings=0,deny=0;
static DWORD configured,paused;
static const wchar_t *entry=L"GPUSchlopf-Tray",*pref=L"Preferences",*run=L"Run";
#define info(a,b) (++warnings)
#define RegGetValueW(a,b,c,d,e,f,g) get(b,c,f,g)
#define RegSetKeyValueW(a,b,c,d,e,f) put(b,c,e,f)
#define RegDeleteKeyValueW(a,b,c) (reg[0]=0,0)
static DWORD *slot(const wchar_t*k){return !wcscmp(k,L"Pause")?&paused:&configured;}
static int get(const wchar_t*b,const wchar_t*k,void*out,DWORD*n){
 if(b==pref){memcpy(out,slot(k),4);return 0;}
 if(!reg[0])return 2;
 if(out){assert(*n>=(wcslen(reg)+1)*sizeof(*reg));wcscpy(out,reg);}return 0;
}
static int put(const wchar_t*b,const wchar_t*k,const void*input,DWORD n){
 if(deny)return 5;
 if(b==pref)memcpy(slot(k),input,4);else{assert(n<sizeof(reg));memcpy(reg,input,n);}return 0;
}
'''+api+r'''
int main(void){
 assert(!startup());setup();assert(startup()&&configured&&warnings==0);
 assert(!wcscmp(reg,L"\"C:\\Programme mit Leerzeichen\\Krake.exe\""));
 toggle();assert(!startup());setup();assert(!startup());
 toggle();setup();assert(startup());
 save(L"Pause",1);assert(flag(L"Pause"));save(L"Pause",0);assert(!flag(L"Pause"));
 configured=0;wcscpy(reg,L"anderer Pfad");setup();assert(warnings==1&&!wcscmp(reg,L"anderer Pfad"));
 configured=0;reg[0]=0;deny=1;setup();assert(!configured&&!startup()&&warnings==2);
 deny=0;setup();assert(startup());puts("OK: default, quotes, off, reboot, on, pause, other path, denied, retry");
}
'''
with tempfile.TemporaryDirectory() as d:
 p=Path(d)/'check.c';p.write_text(code)
 subprocess.run(['gcc',str(p),'-o',d+'/check'],check=True)
 subprocess.run([d+'/check'],check=True)
