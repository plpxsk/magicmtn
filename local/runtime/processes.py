import os,time,json
def snap():
 r={}
 for p in os.listdir('/proc'):
  if not p.isdigit():continue
  try:
   s=open('/proc/%s/stat'%p).read();f=s[s.rfind(')')+2:].split()
   r[int(p)]=(int(f[11])+int(f[12]),int(f[19]),int(f[21]))
  except Exception:pass
 return r
def tick():return sum(map(int,open('/proc/stat').readline().split()[1:]))
a,ta=snap(),tick();time.sleep(.5);b,tb=snap(),tick()
n=os.cpu_count() or 1;hz=os.sysconf('SC_CLK_TCK');pg=os.sysconf('SC_PAGE_SIZE')
up=float(open('/proc/uptime').read().split()[0]);me=os.getpid();ps=[]
for p,(cpu,start,rss) in b.items():
 if p==me:continue
 try:cmd=open('/proc/%d/cmdline'%p,'rb').read().replace(b'\0',b' ').decode(errors='replace').strip()
 except Exception:continue
 if not cmd:
  try:cmd='['+open('/proc/%d/comm'%p).read().strip()+']'
  except Exception:cmd='?'
 ps.append({'pid':p,'cpu':round(100*n*(cpu-a.get(p,(cpu,))[0])/max(tb-ta,1),1),'memory':rss*pg,'age':max(0,int(up-start/hz)),'command':cmd[:160]})
ps.sort(key=lambda x:(-x['cpu'],-x['memory']))
m={}
for l in open('/proc/meminfo'):
 k,v=l.split(':',1);m[k]=int(v.split()[0])*1024
v=os.statvfs('/')
print(json.dumps({'count':len(ps),'processes':ps[:30],'load':os.getloadavg(),'cpus':n,'memory_total':m.get('MemTotal'),'memory_available':m.get('MemAvailable'),'disk_total':v.f_blocks*v.f_frsize,'disk_free':v.f_bavail*v.f_frsize}))
