/* Erfundene Karten zum Testen, kein NVIDIA-Code. */
#ifdef _WIN32
#define X __declspec(dllexport)
#else
#define X
#endif
typedef void* D;
X int nvmlInit_v2(){return 0;}
X int nvmlShutdown(){return 0;}
X int nvmlDeviceGetCount_v2(unsigned*n){*n=2;return 0;}
X int nvmlDeviceGetHandleByIndex_v2(unsigned i,D*h){*h=(D)(long long)(i+1);return 0;}
X int nvmlDeviceGetTemperature(D h,unsigned s,unsigned*t){*t=60+(unsigned)(long long)h;return 0;}
