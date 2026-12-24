const {createCanvas,loadImage,GlobalFonts}=require('@napi-rs/canvas'),fs=require('fs');
GlobalFonts.registerFromPath('C:/Windows/Fonts/msyhbd.ttc','Heavy');
GlobalFonts.registerFromPath('C:/Windows/Fonts/msyh.ttc','Normal');
let c,g;const bg='#1d1d20',paper='#29292d',ink='#f3f3f7',sub='#b5b5bd';
function start(w,h,b=bg){c=createCanvas(w*2,h*2);g=c.getContext('2d');g.scale(2,2);g.fillStyle=b;g.fillRect(0,0,w,h)}
function rect(x,y,w,h,r,col){g.fillStyle=col;g.beginPath();g.roundRect(x,y,w,h,r);g.fill()}
function text(s,x,y,size=14,col=ink,bold=false,align='left'){g.font=size+'px '+(bold?'Heavy':'Normal');g.fillStyle=col;g.textBaseline='middle';g.textAlign=align;g.fillText(s,x,y)}
function save(id){let w=c.width,h=c.height,len=w*h*3,b=Buffer.alloc(len+54),p=c.data();b.write('BM');for(let [k,v] of [[2,b.length],[10,54],[14,40],[18,w],[22,h],[26,1+24*65536],[34,len]])b.writeUInt32LE(v,k);
for(let y=0;y<h;y++)for(let x=0;x<w;x++){let a=((h-y-1)*w+x)*4,i=54+(y*w+x)*3;b[i]=p[a+2];b[i+1]=p[a+1];b[i+2]=p[a]}
fs.writeFileSync('ui/'+id+'.bmp',b)}
;(async()=>{let logo=await loadImage('../素材/海浪笔触 WaverDock 标志.png');
start(600,400);g.clearRect(0,0,600,400);g.drawImage(logo,20,12,170,66);g.globalCompositeOperation='source-in';rect(0,0,600,400,0,ink);g.globalCompositeOperation='destination-over';rect(0,0,600,400,0,bg);g.globalCompositeOperation='source-over';
rect(1,92,598,1,0,'#37373b');save('base');
start(520,180);text('安装位置',0,18,17,ink,true);rect(0,44,520,56,13,'#434348');rect(1,45,518,54,12,paper);text('创建桌面快捷方式',1,142,15);save('options');
for(let k=0;k<2;k++){start(48,32);rect(2,3,44,26,13,k?'#eeeef4':'#505057');rect(k?22:4,5,22,22,11,k?'#19191d':'#f7f7f8');save('switch'+k)}
for(let [id,s,w,h,b] of [['install','安装 WaverDock',192,44,bg],['finish','完成',192,44,bg],['open','打开 WaverDock',192,44,bg],['browse','浏览…',74,34,paper],['close','×',36,36,bg],['min','−',36,36,bg]]){
start(w,h,b);let main=w>100;rect(0,0,w,h,main?13:9,main?'#f1f1f6':w>40?'#404044':bg);text(s,w/2,h/2,w<40?21:main?15:14,main?bg:w<40?sub:ink,main,'center');save(id)}
})()
