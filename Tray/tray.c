#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0601
#include <windows.h>
#include <shellapi.h>
#include <strsafe.h>
#include <stdlib.h>
#include <wchar.h>

#define TRAY (WM_APP+1)
#define DATA (WM_APP+2)
#define EXITED (WM_APP+3)
#define AGAIN (WM_APP+4)
#define UPDATE_RESULT (WM_APP+5)
#define UPDATE_TIMER 3
#define CHECK_MINUTES 10
extern int tray_check_update(int busy);
extern int tray_update_ready(void);
extern int tray_update_finish(int install);
#define COUNT(x) (sizeof(x)/sizeof(*(x)))
static HWND wnd;
static UINT taskbar;
static NOTIFYICONDATAW ni;
static HICON lamp[5];
static HANDLE child,ctrl;
static wchar_t incoming[4096];
static SRWLOCK inlock=SRWLOCK_INIT;
static wchar_t exe[32768],text[2048],tip[128];
static const wchar_t *title=L"GPUSchlopf  ·  TENTAKEL 1.1";
static const wchar_t *labels[]={L"Deaktiviert",L"Bereit",L"Rechenauftrag läuft",L"Eingeschränkt",L"Störung"};
static const wchar_t run[]=L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
static const wchar_t pref[]=L"Software\\GPUSchlopf\\Tray";
static const wchar_t entry[]=L"GPUSchlopf-Tray";
static int state=3,closing,checking,known,visible,retries,waiting;
static int checking_update, trial, startup_failed;
static const wchar_t *version_text;
static const wchar_t *update_status=L"Updates · erste Suche nach 3 Minuten";
int tray_update_result(int code){
 return PostMessageW(wnd,UPDATE_RESULT,(WPARAM)(INT_PTR)code,0);
}
static void postpone(void){
 tray_update_finish(0);
 update_status=L"Update wartet auf Leerlauf";
}
static void info(const wchar_t *s,UINT flags){
 wchar_t copy[2048];StringCchCopyW(copy,COUNT(copy),s);
 MessageBoxW(wnd,copy,title,MB_OK|MB_SETFOREGROUND|flags);
}
static int startup(void){
 wchar_t command[1024],current[1024];DWORD len=sizeof(current);
 if(FAILED(StringCchPrintfW(command,COUNT(command),L"\"%ls\"",exe)))return 0;
 return RegGetValueW(HKEY_CURRENT_USER,run,entry,RRF_RT_REG_SZ,NULL,current,&len)==ERROR_SUCCESS&&!lstrcmpiW(current,command);
}
static int flag(const wchar_t *key){
 DWORD value=0,n=sizeof(value);
 return RegGetValueW(HKEY_CURRENT_USER,pref,key,RRF_RT_REG_DWORD,NULL,&value,&n)==ERROR_SUCCESS&&value;
}
static void save(const wchar_t *key,DWORD value){
 if(RegSetKeyValueW(HKEY_CURRENT_USER,pref,key,REG_DWORD,&value,sizeof(value))!=ERROR_SUCCESS)
  info(L"Einstellung konnte nicht dauerhaft gespeichert werden.",MB_ICONWARNING);
}
static void toggle(void){
 wchar_t command[262];LONG e;
 if(startup())e=RegDeleteKeyValueW(HKEY_CURRENT_USER,run,entry);
 else if(FAILED(StringCchPrintfW(command,260,L"\"%ls\"",exe)))e=ERROR_FILENAME_EXCED_RANGE;
 else e=RegSetKeyValueW(HKEY_CURRENT_USER,run,entry,REG_SZ,command,(DWORD)((wcslen(command)+1)*sizeof(*command)));
 if(e!=ERROR_SUCCESS)info(L"Autostart konnte nicht geändert werden. Bitte Pfadlänge und Benutzerrechte prüfen.",MB_ICONWARNING);
 else save(L"Konfiguriert",1);
}
static void setup(void){
 if(flag(L"Konfiguriert"))return;
 DWORD n=0;
 LONG e=RegGetValueW(HKEY_CURRENT_USER,run,entry,RRF_RT_ANY,NULL,NULL,&n);
 if(e==ERROR_FILE_NOT_FOUND||e==ERROR_PATH_NOT_FOUND)toggle();
 else if(e==ERROR_SUCCESS){
   save(L"Konfiguriert",1);
   if(!startup())info(L"Der Autostart verweist auf eine andere Datei. Bitte im Menü den aktuellen Pfad aktivieren.",MB_ICONWARNING);
 }else info(L"Autostart konnte nicht geprüft werden.",MB_ICONWARNING);
}
static void redraw(void){
 ni.hIcon=lamp[state];
 StringCchCopyW(ni.szTip,COUNT(ni.szTip),tip);
 if(visible && Shell_NotifyIconW(NIM_MODIFY,&ni))return;
 visible=Shell_NotifyIconW(NIM_ADD,&ni);
 if(visible){KillTimer(wnd,2);retries=0;}
 else if(retries++<10)SetTimer(wnd,2,1000,NULL);
 else {KillTimer(wnd,2);if(retries==11)info(L"Tray-Symbol nicht verfügbar. EXE erneut öffnen, um das Menü aufzurufen.",MB_ICONWARNING);}
}
static void note(int s,const wchar_t *msg){
 state=s;StringCchCopyW(text,COUNT(text),msg);
 StringCchPrintfW(tip,COUNT(tip),L"GPUSchlopf · %ls\n%.88ls",labels[s],msg);
 redraw();
}
static void render(wchar_t *msg){
 if(wcslen(msg)<5 || msg[1]<L'1'||msg[1]>L'4'||msg[2]!=L' ')return;
 wchar_t *end;
 ULONGLONG ms=wcstoull(msg+3,&end,10);
 if(*end!=L'|')return;
 wchar_t *gpu=end+1,*next=wcschr(gpu,L'|');
 if(next)*next=0;
 FILETIME now,local;SYSTEMTIME t;
 GetSystemTimeAsFileTime(&now);
 ULARGE_INTEGER stamp;stamp.LowPart=now.dwLowDateTime;stamp.HighPart=now.dwHighDateTime;
 stamp.QuadPart-=ms*10000;
 now.dwLowDateTime=stamp.LowPart;now.dwHighDateTime=stamp.HighPart;
 FileTimeToLocalFileTime(&now,&local);FileTimeToSystemTime(&local,&t);
 int first=!known;trial=0;
 state=msg[1]-L'0';known=1;
 int welcome=first&&!flag(L"Konfiguriert");
 if(first){if(flag(L"Pause"))save(L"Pause",0);setup();}
 wchar_t fresh[128];
 StringCchPrintfW(fresh,COUNT(fresh),L"GPUSchlopf · %ls\n%02u:%02u:%02u · %ls%ls",labels[state],t.wHour,t.wMinute,t.wSecond,gpu,next?L" +":L"");
 if(next)*next=L'|';
 for(wchar_t *p=gpu;*p;p++)if(*p==L'|')*p=L'\n';
 StringCchPrintfW(text,COUNT(text),L"%ls\n\nLetzte Messung am %02u.%02u. um %02u:%02u:%02u Uhr\nTemperatur · VRAM belegt / gesamt · PCI\n%ls\n\nDienstweite Anzeige · keine Startfreigabe",labels[state],t.wDay,t.wMonth,t.wHour,t.wMinute,t.wSecond,gpu);
 if(wcscmp(fresh,tip)){StringCchCopyW(tip,COUNT(tip),fresh);redraw();}
 if(welcome&&visible&&startup()){
   NOTIFYICONDATAW notice=ni;notice.uFlags=NIF_INFO;notice.dwInfoFlags=NIIF_INFO|NIIF_NOSOUND;
   StringCchCopyW(notice.szInfoTitle,COUNT(notice.szInfoTitle),L"GPUSchlopf · Autostart aktiviert");
   StringCchCopyW(notice.szInfo,COUNT(notice.szInfo),L"Rechtsklick auf die Krake für Status und Einstellungen. Das Symbol findest Du ggf. unter dem Pfeil neben der Uhr.");
   Shell_NotifyIconW(NIM_MODIFY,&notice);
 }
}
// One worker receives complete records. No timers for sensors or process status.
static DWORD WINAPI reader(void *arg){
 HANDLE pipe=(HANDLE)arg;
 char buf[2048],line[4096];int n=0;DWORD size=0,rc=1;
 while(ReadFile(pipe,buf,sizeof(buf),&size,NULL)&&size){
  for(DWORD i=0;i<size;i++){
   if(buf[i]=='\n'){
    wchar_t result[4096];line[n]=0;n=0;
    if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,line,-1,result,COUNT(result))){
     AcquireSRWLockExclusive(&inlock);StringCchCopyW(incoming,COUNT(incoming),result);ReleaseSRWLockExclusive(&inlock);
     SendMessageW(wnd,DATA,0,0);
    }
   }else if(buf[i]!='\r'&&n<4095)line[n++]=buf[i];
  }
 }
 CloseHandle(pipe);WaitForSingleObject(child,INFINITE);GetExitCodeProcess(child,&rc);
 PostMessageW(wnd,EXITED,rc,0);return 0;
}
static void release(HANDLE h){if(h&&h!=INVALID_HANDLE_VALUE)CloseHandle(h);}
static void start(void){
 if(child)return;
 SECURITY_ATTRIBUTES sa={sizeof(sa),NULL,TRUE};
 HANDLE input=NULL,output=NULL,listen=NULL,send=NULL,err=NULL,worker=NULL;
 STARTUPINFOW si={0};PROCESS_INFORMATION pi={0};wchar_t cmd[32768];
 known=0;note(3,L"Dienst startet …");
 if(FAILED(StringCchPrintfW(cmd,COUNT(cmd),L"\"%ls\" --host",exe)))goto fail;
 if(!CreatePipe(&input,&send,&sa,0)||!CreatePipe(&listen,&output,&sa,0)||
    !SetHandleInformation(send,HANDLE_FLAG_INHERIT,0)||!SetHandleInformation(listen,HANDLE_FLAG_INHERIT,0))goto fail;
 err=CreateFileW(L"NUL",GENERIC_WRITE,FILE_SHARE_READ|FILE_SHARE_WRITE,&sa,OPEN_EXISTING,0,NULL);
 if(err==INVALID_HANDLE_VALUE)goto fail;
 si.cb=sizeof(si);si.dwFlags=STARTF_USESTDHANDLES|STARTF_USESHOWWINDOW;
 si.wShowWindow=SW_HIDE;si.hStdInput=input;si.hStdOutput=output;si.hStdError=err;
 worker=CreateThread(NULL,0,reader,listen,CREATE_SUSPENDED,NULL);
 if(!worker)goto fail;
 if(!CreateProcessW(exe,cmd,NULL,NULL,TRUE,CREATE_NO_WINDOW,NULL,NULL,&si,&pi))goto fail;
 child=pi.hProcess;ctrl=send;release(pi.hThread);release(input);release(output);release(err);
 ResumeThread(worker);release(worker);return;
fail:
 if(worker){release(output);output=NULL;ResumeThread(worker);WaitForSingleObject(worker,INFINITE);release(worker);listen=NULL;}
 release(input);release(send);release(output);release(listen);release(err);
 if(trial){startup_failed=1;DestroyWindow(wnd);return;}
 note(4,L"Dienststart fehlgeschlagen. EXE und Zugriffsrechte prüfen.");
}
static void request(int action){
 if(closing||checking)return;
 if(waiting&&!action){info(L"Die vorherige Prüfung ist noch offen.",MB_ICONINFORMATION);return;}
 if(!child){
  if(action==2)DestroyWindow(wnd);
  else start();
  return;
 }
 if(!known){info(L"Der Dienst hat noch keine Bereitschaft gemeldet.",MB_ICONINFORMATION);return;}
 char c=action?'Q':'R';DWORD n;
 if(!WriteFile(ctrl,&c,1,&n,NULL)||n!=1){note(4,L"Verbindung zum Dienst gestört.");return;}
 if(action){closing=action;note(3,L"Prüfe das sichere Beenden …");}
 else {waiting=checking=1;SetTimer(wnd,1,7500,NULL);}
}
// Das geprüfte Paket ist vorbereitet. Nur der Host darf den Leerlauf
// bestätigen. Eine neue Zusage ist nach seinem erfolgreichen Q gesperrt.
static void offer_update(int status){
 if(!checking_update)return;
 checking_update=0;
 if(status==2){postpone();return;}
 if(status==-2){update_status=L"Update · lokalen Bau prüfen (Git, Rust, C++ und SDK)";return;}
 if(status==-3){update_status=L"Update wartet auf Windows-Prüfungen";return;}
 if(status!=1){
  update_status=status==0?L"Updates · auf aktuellem Stand":L"Updates · Prüfung fehlgeschlagen";
  return;
 }
 if(!tray_update_ready())return;
 if(closing||checking||waiting||trial){postpone();return;}
 if(!child){
  if(flag(L"Pause")&&tray_update_finish(1)){DestroyWindow(wnd);return;}
  postpone();return;
 }
 if(!known||state==2||state==4){postpone();return;}
 request(3);
 if(closing!=3)postpone();
}
static void menu(void){
 HMENU m=CreatePopupMenu(),settings=CreatePopupMenu();POINT p;GetCursorPos(&p);
 UINT lock=(checking||closing)?MF_GRAYED:0;
 AppendMenuW(m,MF_GRAYED,0,version_text);
 AppendMenuW(m,MF_GRAYED,0,update_status);
 AppendMenuW(m,MF_SEPARATOR,0,NULL);
 AppendMenuW(m,0,1,L"Status anzeigen");
 AppendMenuW(m,lock|((!child||!known)?MF_GRAYED:0),2,checking?L"Prüfung läuft …":L"Jetzt prüfen");
 AppendMenuW(settings,lock|(child?MF_CHECKED:0),3,L"Dienst aktiv");
 AppendMenuW(settings,startup()?MF_CHECKED:0,4,L"Mit Windows starten");
 AppendMenuW(m,MF_POPUP,(UINT_PTR)settings,L"Einstellungen");
 if(!child)AppendMenuW(m,0,3,L"Dienst starten");
 AppendMenuW(m,MF_SEPARATOR,0,NULL);
 AppendMenuW(m,lock,5,L"Kontrolliert beenden");
 SetForegroundWindow(wnd);
 int id=TrackPopupMenu(m,TPM_RETURNCMD|TPM_RIGHTBUTTON|TPM_NONOTIFY,p.x,p.y,0,wnd,NULL);
 DestroyMenu(m);PostMessageW(wnd,WM_NULL,0,0);
 switch(id){
 case 1:info(text,state==4?MB_ICONWARNING:MB_ICONINFORMATION);break;
 case 2:request(0);break;
 case 3:request(1);break;
 case 4:toggle();break;
 case 5:request(2);break;
 }
}
static LRESULT CALLBACK proc(HWND h,UINT msg,WPARAM wp,LPARAM lp){
 if(msg==taskbar&&taskbar){visible=0;redraw();return 0;}
 switch(msg){
 case AGAIN:menu();return 0;
 case TRAY:
  if(lp==WM_RBUTTONUP||lp==WM_CONTEXTMENU)menu();
  else if(lp==WM_LBUTTONUP)info(text,MB_ICONINFORMATION);
  return 0;
 case UPDATE_RESULT:offer_update((int)(INT_PTR)wp);return 0;
 case WM_TIMER:
  if(wp==UPDATE_TIMER){
   SetTimer(h,UPDATE_TIMER,CHECK_MINUTES*60000,NULL);
   if(!checking_update&&!closing&&!trial){
    int busy=checking||waiting||(child?(!known||state==2||state==4):!flag(L"Pause"));
    checking_update=tray_check_update(busy);
    update_status=checking_update?L"Updates · Suche läuft …":L"Updates · Suche nicht möglich";
   }
  }
  if(wp==1){KillTimer(h,1);checking=0;note(4,L"Keine rechtzeitige Antwort. Bitte erneut prüfen.");}
  if(wp==2)redraw();
  return 0;
 case DATA:{
  wchar_t s[4096];AcquireSRWLockExclusive(&inlock);
  StringCchCopyW(s,COUNT(s),incoming);incoming[0]=0;ReleaseSRWLockExclusive(&inlock);
  if(*s=='E'){known=0;note(4,s+1);}
  if(*s=='B'&&closing==3){closing=0;postpone();return 0;}
  if(*s=='B'){closing=0;note(3,L"Belegt. Zuerst laufende Aufträge und Modellprozesse abschließen.");info(text,MB_ICONWARNING);}
  if(*s=='F'){waiting=checking=0;KillTimer(h,1);note(4,s+1);info(text,MB_ICONWARNING);}
  if(*s=='A')waiting=0;
  if(!closing&&(*s=='S'||(*s=='A'&&checking))){
    render(s);
    if(*s=='A'){checking=0;KillTimer(h,1);info(text,MB_ICONINFORMATION);}
  }
  return 0;}
 case EXITED:{
  if(!child||WaitForSingleObject(child,0)!=WAIT_OBJECT_0)return 0;
  release(child);release(ctrl);child=NULL;ctrl=NULL;waiting=checking=0;KillTimer(h,1);
  int intent=closing;closing=0;
  if(trial){startup_failed=1;DestroyWindow(h);return 0;}
  if(intent==3){
   if(wp==0&&tray_update_finish(1)){DestroyWindow(h);return 0;}
   tray_update_finish(0);
   update_status=L"Update verschoben";
   if(wp==0){start();return 0;}
  }
  if((intent==1||intent==2)&&wp==0){
   if(intent==2)DestroyWindow(h);else {save(L"Pause",1);note(0,L"Dienst deaktiviert.");}
  }else{
   if(state!=4||known)note(4,L"Dienst unerwartet beendet. Bitte Status prüfen.");
   info(text,MB_ICONWARNING);
  }
  return 0;}
 case WM_CLOSE:request(2);return 0;
 case WM_DESTROY:KillTimer(h,UPDATE_TIMER);tray_update_finish(0);Shell_NotifyIconW(NIM_DELETE,&ni);PostQuitMessage(0);return 0;
 }
 return DefWindowProcW(h,msg,wp,lp);
}
int tray_main(int probe,const wchar_t *version){
 version_text=version;
 trial=probe;
 HINSTANCE inst=GetModuleHandleW(NULL);
 const wchar_t *cls=L"GPUSchlopf.Tray.r21.1";
 HANDLE guard=CreateMutexW(NULL,FALSE,L"Local\\GPUSchlopf.Tray.r21.1");
 if(!guard)return 1;
 if(GetLastError()==ERROR_ALREADY_EXISTS){
  HWND other=FindWindowW(cls,NULL);if(other){SetForegroundWindow(other);PostMessageW(other,AGAIN,0,0);}
  release(guard);return 0;
 }
 DWORD len=GetModuleFileNameW(NULL,exe,COUNT(exe));if(!len||len>=COUNT(exe))return 1;
 SetProcessDPIAware();
 for(int i=0;i<5;i++){
  lamp[i]=(HICON)LoadImageW(inst,MAKEINTRESOURCEW(100+i),IMAGE_ICON,GetSystemMetrics(SM_CXSMICON),GetSystemMetrics(SM_CYSMICON),LR_SHARED);
  if(!lamp[i])return 1;
 }
 WNDCLASSW wc={0};wc.lpfnWndProc=proc;wc.hInstance=inst;wc.lpszClassName=cls;wc.hIcon=lamp[1];
 if(!RegisterClassW(&wc))return 1;
 taskbar=RegisterWindowMessageW(L"TaskbarCreated");
 wnd=CreateWindowExW(WS_EX_TOOLWINDOW,cls,title,WS_POPUP,0,0,0,0,NULL,NULL,inst,NULL);
 if(!wnd)return 1;
 ni.cbSize=sizeof(ni);ni.hWnd=wnd;ni.uID=1;ni.uFlags=NIF_ICON|NIF_MESSAGE|NIF_TIP;ni.uCallbackMessage=TRAY;
 SetTimer(wnd,UPDATE_TIMER,3*60000,NULL);
 if(flag(L"Pause")){trial=0;note(0,L"Dienst deaktiviert.");}else start();
 MSG msg;
 while(GetMessageW(&msg,NULL,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}
 release(guard);return startup_failed?1:0;
}
