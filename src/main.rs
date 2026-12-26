#![cfg_attr(windows, windows_subsystem = "windows")]
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

slint::slint! {
import {AboutSlint} from "std-widgets.slint";
component Label inherits Text { color:#f4f7fc; font-size:17px; vertical-alignment:center; }
component Glyph inherits Image {
 width:21px;height:21px;in property<color> stroke:#b6c4d4; colorize:stroke;
}
// Hay un diálogo abierto: solo responden sus controles.
// En los diálogos, `at` es la opción marcada, `count` cuántas hay y `skip` la que
// está desactivada (o -1).
global Ui {
 in-out property<bool> modal;
 in-out property<int> at:-1;
 in-out property<int> count:1;
 in-out property<int> skip:-1;
 public function step(by:int){
 root.at=mod(root.at + by + root.count,root.count);
 if(root.at==root.skip){root.at=mod(root.at + by + root.count,root.count);}
 }
}
// Parada de teclado: Tab llega aquí, Intro o Espacio pulsan. El aro solo se ve
// con teclado, porque el ratón no toma el foco.
component Focus inherits FocusScope {
 in property<bool> top;
 in property<bool> active:true;
 in property<length> r:9px;
 // Puesto dentro de un diálogo, para moverse con las flechas.
 in property<int> slot;
 property<bool> lit:root.top&&Ui.modal&&Ui.at==root.slot;
 callback go();
 changed lit=>{if(root.lit){root.focus();}}
 changed has-focus=>{if(root.has-focus&&root.top){Ui.at=root.slot;}}
 focus-on-click:false;enabled:root.active&&root.top==Ui.modal;
 key-pressed(e)=>{
 // La repetición de una tecla mantenida no debe aceptar el diálogo que acaba de abrirse.
 if(e.text==Key.Return||e.text==" "){if(!e.repeat){root.go();}return accept;}
 if(root.top&&(e.text==Key.RightArrow||e.text==Key.DownArrow)){Ui.step(1);return accept;}
 if(root.top&&(e.text==Key.LeftArrow||e.text==Key.UpArrow)){Ui.step(-1);return accept;}
 return reject;}
 if root.has-focus:Rectangle{width:100%;height:100%;border-radius:root.r;border-width:2px;border-color:#ffc06a;}
}
component Link inherits Rectangle{
 in property<string> label;
 callback hit();
 Focus{r:5px;go=>{root.hit();}}
 height:40px;width:165px;border-radius:5px;background:t.pressed?#1d5f80:t.has-hover?#1f7097:transparent;
 Label{text:root.label;color:t.has-hover?#ffffff:#72d7fb;font-size:16px;horizontal-alignment:center;font-weight:600;}
 t:=TouchArea{mouse-cursor:pointer;clicked=>{root.hit();}}
}
// Relieve hecho con capas macizas concéntricas. El motor por software no dibuja
// sombras ni recorta esquinas, así que cada capa lleva su propio radio.
component Relief inherits Rectangle {
 in property<length> r:9px;
 in property<color> face;
 in property<color> rim;
 in property<color> glow;
 in property<color> shade;
 in property<bool> down;
 Rectangle{x:0;y:0;width:100%;height:100%;border-radius:root.r;background:root.rim;}
 Rectangle{x:1px;y:1px;width:parent.width - 2px;height:parent.height - 2px;border-radius:root.r - 1px;background:root.down?root.face:root.shade;}
 Rectangle{x:1px;y:1px;width:parent.width - 2px;height:parent.height - 3px;border-radius:root.r - 1px;background:root.down?root.shade:root.glow;}
 Rectangle{x:1px;y:2px;width:parent.width - 2px;height:parent.height - 4px;border-radius:root.r - 1px;background:root.face;animate background {duration:120ms;}}
}
export struct FileRow {text:string,mark:int}
export struct ToolRow {name:string,desc:string,button:string,initial:string,percent:int,icon:image,pic:bool,state:int}
// Barra de desplazamiento propia: se arrastra, y un clic en el carril salta ahí.
component Scrollbar inherits Rectangle {
 in property<length> content;
 in-out property<length> offset;
 property<length> hidden-part:max(0px,root.content - root.height);
 property<length> grip:max(38px,root.height*root.height/max(1px,root.content));
 property<length> travel:max(1px,root.height - root.grip);
 width:12px;visible:root.hidden-part>0px;
 function go(top:length){root.offset=-1*clamp(top/root.travel,0,1)*root.hidden-part;}
 Rectangle{x:3px;width:6px;height:100%;border-radius:3px;background:#12171d;}
 thumb:=Rectangle{x:area.has-hover||area.pressed?1px:3px;width:area.has-hover||area.pressed?10px:6px;
 y:clamp(-1*root.offset/max(1px,root.hidden-part),0,1)*root.travel;height:root.grip;border-radius:self.width/2;
 background:area.pressed?#6fd8ff:area.has-hover?#4a9cc0:#44799a;animate background,width,x {duration:110ms;}}
 area:=TouchArea{
 property<length> grab;
 pointer-event(e)=>{if(e.kind==PointerEventKind.down&&e.button==PointerEventButton.left){
 self.grab=self.mouse-y>=thumb.y&&self.mouse-y<=thumb.y + thumb.height?self.mouse-y - thumb.y:root.grip/2;
 root.go(self.mouse-y - self.grab);}}
 moved=>{if(self.pressed){root.go(self.mouse-y - self.grab);}}
 scroll-event(e)=>{root.offset=clamp(root.offset + e.delta-y,-1*root.hidden-part,0px);accept}
 }
}
component Orbit inherits Rectangle {
 in property<length> radius:30px;
 in property<color> ink:#7fe0ff;
 in property<length> dot:6px;
 for n in [0,1,2]:Rectangle{
 property<angle> turn:mod(animation-tick(),1500ms)/1500ms*360deg - n*32deg;
 width:root.dot - n*1px;height:self.width;border-radius:self.width/2;
 x:root.width/2 + cos(self.turn)*root.radius - self.width/2;
 y:root.height/2 + sin(self.turn)*root.radius - self.height/2;
 background:root.ink;opacity:1 - n*0.28;}
}
component Action inherits Rectangle {
 in property<string> label;
 in property<bool> active:true;
 in property<bool> danger:false;
 in property<length> font:16px;
 in property<bool> top:false;
 in property<bool> keys:true;
 in property<int> slot;
 // Marcado con el ratón o con el teclado: se rellena de color vivo.
 property<bool> lit:root.active&&(tap.has-hover||focus.has-focus);
 callback hit();
 height:43px;
 Relief{width:100%;height:100%;down:tap.pressed;
 rim:!active?#262c34:lit?(danger?#ffb3a8:#b9eeff):danger?#8c3f37:#2f6480;
 glow:!active?#20262d:lit?(danger?#f0776a:#8fdcff):danger?#9a4a42:#3d7e9c;
 shade:!active?#101318:lit?(danger?#6d1a13:#125a7c):danger?#2f1211:#081a25;
 face:!active?#171b21:danger?(tap.pressed?#a32a21:lit?#c93a30:#5a2421):(tap.pressed?#2596c6:lit?#41baea:#143548);}
 Label{x:6px;width:parent.width - 12px;overflow:elide;text:root.label;horizontal-alignment:center;color:!root.active?#84909d:root.lit?(root.danger?#ffffff:#04161f):root.danger?#ffd3ca:#a8eaff;font-size:root.font;font-weight:root.lit?700:600;y:tap.pressed?1px:0px;height:100%;}
 focus:=Focus{top:root.top;slot:root.slot;active:root.active&&root.keys;go=>{root.hit();}}
 tap:=TouchArea{enabled:root.active;mouse-cursor:pointer;
 // En un diálogo solo hay una opción marcada: la última que se toca.
 changed has-hover=>{if(self.has-hover&&root.top&&root.active){Ui.at=root.slot;}}
 clicked=>{root.hit();}}
}
component Option inherits Rectangle {
 in property<string> title;
 in property<string> note;
 in property<image> icon;
 in property<color> ink;
 in property<[string]> choices;
 in property<int> chosen;
 callback pick(int);
 x:0;width:100%;height:94px;
 Relief{width:100%;height:100%;r:13px;rim:#252a31;glow:#2b3038;shade:#07090b;face:#14171c;}
 Rectangle{x:18px;width:46px;height:46px;border-radius:12px;background:root.ink.with-alpha(0.12);
 Glyph{width:26px;height:26px;stroke:root.ink;source:root.icon;}}
 Label{x:80px;y:23px;height:26px;width:parent.width - 80px - root.choices.length*116px - 24px;overflow:elide;text:root.title;font-size:18px;font-weight:650;}
 Label{x:80px;y:50px;height:34px;width:parent.width - 80px - root.choices.length*116px - 24px;wrap:word-wrap;overflow:elide;vertical-alignment:top;text:root.note;font-size:14px;color:#aab8ca;}
 for name[i] in root.choices:Rectangle{
 x:root.width - 18px - (root.choices.length - i)*116px + 6px;width:110px;height:41px;
 Relief{width:100%;height:100%;down:root.chosen==i||tap.pressed;
 rim:root.chosen==i?#4fb4dc:#2b323b;glow:#2d343d;shade:root.chosen==i?#0c3347:#0b0d10;face:root.chosen==i?#1a5876:tap.has-hover?#2f6f8f:#1a1f26;}
 Label{width:100%;height:100%;y:root.chosen==i?1px:0px;horizontal-alignment:center;text:name;font-size:15px;font-weight:600;color:root.chosen==i||tap.has-hover?#ffffff:#aebccb;}
 Focus{go=>{root.pick(i);}}
 tap:=TouchArea{mouse-cursor:pointer;clicked=>{root.pick(i);}}
 }
}
export component App inherits Window{
 title:"RustClean";icon:@image-url("src/logo.png");
 min-width:1020px;min-height:670px;preferred-width:1160px;preferred-height:724px;
 background:#030405;
 in-out property<int> page:0;
 in-out property<int> detail:-1;
 in-out property<bool> busy;
 in-out property<bool> done;
 in-out property<string> total;
 in-out property<string> note;
 in-out property<[string]> amounts:["","","","","","","",""];
 in-out property<bool> admin;
 in-out property<bool> en;
 // El logo llega ya reducido al tamaño exacto en píxeles de la pantalla.
 in-out property<image> logo:@image-url("src/logo.png");
 out property<float> density:1px/1phx;
 callback fit-logo();
 changed density=>{root.fit-logo();}
 in-out property<int> mode:0;
 in-out property<bool> motion:true;
 callback setting(int,int);
 pure function t(es:string,eng:string)->string{return root.en?eng:es;}
 in-out property<string> freed;
 in-out property<string> direct-note;
 in-out property<string> direct-store;
 in-out property<string> store-label;
 in-out property<string> heading;
 in-out property<string> ask-title;
 in-out property<string> ask-yes;
 callback restore-point();
 in-out property<float> progress:-1;
 in-out property<bool> stoppable;
 in-out property<bool> halting;
 in-out property<bool> leaving;
 in-out property<bool> closing;
 callback halt();
 callback leave();
 // Tras acabar, el botón naranja cambia de «Detener» a «Limpiar»: se ignora un
 // clic que llegue tarde.
 property<bool> guard;
 changed busy=>{root.guard=true;}
 Timer{interval:450ms;running:root.guard;triggered=>{root.guard=false;}}
 property<bool> modal:root.pending!=""||root.about||root.prompt>0||root.message!=""||root.leaving;
 // Opción marcada al abrir: la de aceptar o, si no tiene vuelta atrás, la de cancelar.
 function mark(){
 Ui.modal=root.modal;Ui.skip=-1;
 if(!root.modal){Ui.at=-1;return;}
 if(root.leaving){Ui.count=2;Ui.at=0;return;}
 if(root.pending!=""){Ui.count=2;Ui.at=root.page==5?0:1;return;}
 if(root.prompt==1&&root.mode==0){Ui.count=3;Ui.skip=root.storable?-1:1;Ui.at=root.storable?1:0;return;}
 if(root.prompt==1){Ui.count=2;Ui.at=root.mode==1&&root.storable?1:0;return;}
 if(root.prompt>1){Ui.count=2;Ui.at=root.prompt==2?1:0;return;}
 Ui.count=1;Ui.at=0;
 }
 changed modal=>{root.mark();}
 changed leaving=>{root.mark();}
 property<bool> locked:root.busy||root.acting;
 changed locked=>{if(!root.locked){root.leaving=false;}}
 // Con poca altura el menú se aprieta en vez de pisar Ajustes.
 property<length> pitch:min(39px,(root.height - 278px)/11);
 in-out property<int> cursor;
 in-out property<bool> storable;
 in-out property<bool> bulk;
 callback elevate();
 callback locate(int);
 in-out property<[string]> history;
 in-out property<[FileRow]> files;
 in-out property<length> file-scroll;
 in-out property<[ToolRow]> tools;
 in-out property<length> tool-scroll;
 in-out property<length> log-scroll;
 callback info(int);
 in-out property<float> tool-progress:-1;

 in-out property<bool> windows;
 in-out property<bool> fetching;
 in-out property<bool> acting;
 in-out property<string> filter;
 in-out property<string> tool-title;
 in-out property<string> tool-note;
 in-out property<string> empty-text;
 in-out property<string> count-label;
 in-out property<string> pending;
 callback load-tool();
 callback find-tool();
 callback inspect(int);
 callback settings();
 callback execute-tool();
 in-out property<bool> about:false;
 in-out property<int> op:0;
 in-out property<int> result-kind:0;
 in-out property<bool> flash:false;
 property<float> finish:flash?1:0;
 animate finish {duration:flash?920ms:0ms;easing:ease-in-out;}
 in-out property<int> prompt:0;
 in-out property<string> message;
 in-out property<string> status;
 in-out property<string> summary;
 in-out property<string> action-label;
 in-out property<int> current:-1;
 in-out property<bool> picked;
 in-out property<bool> any;
 in-out property<bool> only:true;
 callback choose(int);
 callback refresh();
 callback work(int);
 callback stop();
 in-out property<int> mask:63;
 callback scan();
 callback view(int);
 callback toggle(int);
 property<[string]> titles:root.en?["Overview","Customize","Large files","History","Quarantine","Uninstaller","Updates","Windows startup","Drives","Large files","Duplicates","Settings","Chrome copies"]:["Resumen","Personalizar","Archivos grandes","Historial","Cuarentena","Desinstalador","Actualizaciones","Inicio de Windows","Discos","Archivos grandes","Duplicados","Ajustes","Copias de Chrome"];
 property<[int]> order:[0,1,9,10,12,3,4,5,6,7,8];
 property<[string]> names:root.en?["Temporary files","Browser cache","Error reports","Graphics cache","Apps","Windows","Development","Recycle Bin"]:["Archivos temporales","Caché de navegadores","Informes de errores","Caché de gráficos","Aplicaciones","Windows","Desarrollo","Papelera"];
 property<[string]> descriptions:root.en?["Leftovers from installers and programs","Chrome, Edge, Brave, Opera and Firefox","Old dumps and diagnostics","DirectX, NVIDIA, AMD and Intel","Discord, Teams, VS Code and others","Thumbnails and old downloads","npm, pip and Electron caches","Windows Recycle Bin"]:["Restos de instaladores y programas","Chrome, Edge, Brave, Opera y Firefox","Volcados y diagnósticos antiguos","DirectX, NVIDIA, AMD e Intel","Discord, Teams, VS Code y otras","Miniaturas y descargas antiguas","Cachés de npm, pip y Electron","Papelera de reciclaje de Windows"];
 property<[color]> inks:[#64ccff,#a79aff,#ffb15e,#51dfbc,#ff8cc4,#7cbcff,#ffd75e,#b9c8da];
 property<bool> home:page<2 && detail<0;
 Rectangle{x:0;y:0;width:244px;height:100%;background:@linear-gradient(170deg,#14171c,#08090b 22%,#070809 70%,#101317);
 Rectangle{x:parent.width - 1px;width:1px;height:100%;background:#25282f;}
 Image{x:21px;y:24px;width:46px;height:46px;source:root.logo;}
 Label{x:77px;y:25px;height:42px;text:"RustClean";font-size:27px;font-weight:750;}
 Rectangle{x:20px;y:93px;width:204px;height:1px;background:#303846;}
 Label{x:29px;y:108px;text:root.t("MANTENIMIENTO","MAINTENANCE");letter-spacing:1.7px;font-size:12px;color:#93a2b7;font-weight:700;}
 Label{x:29px;y:146px + 7*root.pitch;text:root.t("SISTEMA","SYSTEM");letter-spacing:1.7px;font-size:12px;color:#93a2b7;font-weight:700;}
 for i[k] in root.order:Rectangle{
 x:13px;y:131px + k*root.pitch + (k>=7?35px:0px);width:218px;height:root.pitch - 2px;border-radius:12px;opacity:root.locked&&root.page!=i?0.45:1;
 animate background {duration:160ms;} background:root.page==i?#112937:t.has-hover?#1c4a61:transparent;
 border-width:1px;border-color:root.page==i?#255067:transparent;
 if root.page==i:Rectangle{x:2px;width:3px;height:24px;background:#60d4fc;border-radius:2px;}
 property<bool> work:root.motion&&root.page==i&&(root.busy||root.fetching||root.acting);
 Glyph{x:t.pressed?20px:t.has-hover?18px:15px;animate x {duration:110ms;}
 opacity:parent.work?0.6 + 0.4*sin(mod(animation-tick(),900ms)/900ms*360deg):1;
 y:(parent.height - self.height)/2 - (parent.work?sin(mod(animation-tick(),900ms)/900ms*360deg)*2px:0px);stroke:root.page==i?#68d8ff:#a1b1c6;
 source:i==0?@image-url("src/i1.svg"):i==1?@image-url("src/i2.svg"):i==2?@image-url("src/i3.svg"):i==3?@image-url("src/i4.svg"):i==4?@image-url("src/vault.svg"):i==5?@image-url("src/apps.svg"):i==6?@image-url("src/update.svg"):i==7?@image-url("src/start.svg"):i==9?@image-url("src/i3.svg"):i==10?@image-url("src/copy.svg"):i==12?@image-url("src/chrome.svg"):@image-url("src/disk.svg");}
 Label{x:50px;text:root.titles[i];color:root.page==i?#8ae1ff:#d6dfea;font-weight:root.page==i?650:450;}
 Focus{r:12px;active:!root.locked;go=>{root.view(i + 10);}}
 t:=TouchArea{enabled:!root.locked;mouse-cursor:pointer;clicked=>{root.view(i + 10);}}
 }
 Rectangle{x:20px;y:parent.height - 99px;width:204px;height:1px;background:#303846;}
 Rectangle{x:13px;y:parent.height - 92px;width:218px;height:37px;border-radius:12px;opacity:root.locked?0.45:1;
 animate background {duration:160ms;} background:root.page==11?#112937:gear.has-hover?#1c4a61:transparent;
 border-width:1px;border-color:root.page==11?#255067:transparent;
 if root.page==11:Rectangle{x:2px;width:3px;height:24px;background:#60d4fc;border-radius:2px;}
 Glyph{x:gear.has-hover?18px:15px;animate x {duration:110ms;}stroke:root.page==11?#68d8ff:#a1b1c6;source:@image-url("src/gear.svg");}
 Label{x:50px;text:root.titles[11];color:root.page==11?#8ae1ff:#d6dfea;font-weight:root.page==11?650:450;}
 Focus{r:12px;active:!root.locked;go=>{root.view(21);}}
 gear:=TouchArea{enabled:!root.locked;mouse-cursor:pointer;clicked=>{root.view(21);}}
 }
 Label{x:29px;y:parent.height - 47px;height:40px;text:"RustClean 0.7.2";font-size:14px;color:#93a2b7;}
 Link{x:126px;y:parent.height - 47px;width:106px;label:root.t("Acerca de   ›","About   ›");hit=>{root.about=true;}}
 }
 body:=Rectangle{x:278px;y:0;width:parent.width - 312px;height:100%;
 Label{x:0;y:0;height:94px;text:root.detail==8?root.t("Revisar limpieza","Review cleanup"):root.detail>=0?root.names[root.detail]:root.titles[root.page];font-size:30px;font-weight:700;}
 Rectangle{x:parent.width - 144px;y:28px;width:144px;height:38px;border-radius:19px;border-width:1px;border-color:#1b5446;background:#0d2520;
 Glyph{x:13px;width:19px;height:19px;stroke:#59debb;source:@image-url("src/i5.svg");}
 Label{x:40px;text:root.page==6?"WinGet":root.admin?"Admin":root.t("Modo local","Local mode");font-size:15px;color:#76e3c5;font-weight:600;}
 }
 if root.home:Rectangle{x:0;y:94px;width:100%;height:218px;border-radius:18px;border-width:1px;border-color:#303943;background:#0c0e11;clip:true;
 Rectangle{x:1px;y:1px;width:parent.width - 2px;height:parent.height - 2px;background:@linear-gradient(118deg,#20242b,#0d1014 35%,#0c1118 62%,#143448);}
 Rectangle{x:16px;y:0;width:parent.width - 32px;height:1px;background:#46505b;}
 Image{x:0px;y:0px;width:18px;height:18px;source:@image-url("src/panel0.svg");}
 Image{x:parent.width - self.width;y:0px;width:18px;height:18px;source:@image-url("src/panel1.svg");}
 Image{x:parent.width - self.width;y:parent.height - self.height;width:18px;height:18px;source:@image-url("src/panel2.svg");}
 Image{x:0px;y:parent.height - self.height;width:18px;height:18px;source:@image-url("src/panel3.svg");}
 for ring[i] in [370,296,224,158]:Rectangle{
 x:parent.width - 143px - self.width/2;y:109px - self.height/2;width:ring*1px;height:self.width;border-radius:self.width/2;border-width:1px;border-color:i==3?#4b9ebf:#315163;
 background:i==3?#1b4052:transparent;}
 Rectangle{x:parent.width - 213px;y:39px;width:140px;height:140px;border-radius:70px;background:#1c374d;border-width:2px;border-color:#386883;
 property<length> success:root.done&&!root.busy?74px:1px;
 animate success {duration:320ms;easing:ease-out-bounce;}
 if root.done&&!root.busy&&root.finish>0&&root.finish<1:Rectangle{width:175px;height:4px;background:#a2efff;y:root.finish*130px;opacity:1 - root.finish;}
 if root.done&&!root.busy:Glyph{width:parent.success;height:parent.success;stroke:#69f1cd;source:@image-url("src/i6.svg");}
 if (!root.done&&!root.busy)||(root.busy&&root.op==0):Image{x:-43px;y:-23px;width:226px;height:188px;source:@image-url("src/i7.svg");}
 }
 if root.busy&&(root.motion||root.op>0):Rectangle{
 x:parent.width - 233px;y:20px;width:180px;height:180px;
 property<float> wave:root.motion?sin(mod(animation-tick(),1200ms)/1200ms*360deg):0;
 if root.op==0&&root.motion:Rectangle{x:0;y:90px + parent.wave*47px;width:180px;height:3px;border-radius:2px;background:#a0faff;
 Rectangle{y:-4px;height:11px;width:100%;background:#48faff55;}}
 if root.op==1||root.op==5:Rectangle{property<float> motion:parent.wave;
 x:0;y:0;width:180px;height:180px;
 if root.motion:Rectangle{width:100%;height:100%;for n in [0,1,2,3,4,5]:Rectangle{property<float> f:mod(animation-tick() + n*190ms,1100ms)/1100ms;x:113px + self.f*60px;y:145px - sin(self.f*180deg)*(18px + n*4px);width:6px;height:6px;border-radius:3px;background:#8cecff;opacity:1 - self.f;}}
 Image{x:10px + parent.motion*24px;y:4px - abs(parent.motion)*10px;width:158px;height:158px;source:@image-url("src/broom.svg");}
 }
 if root.op>=2&&root.op<5:Glyph{y:44px + parent.wave*10px;width:90px;height:90px;stroke:root.op==3?#ff9167:#74e9ff;source:root.op==3?@image-url("src/bin.svg"):root.op==2?@image-url("src/restore.svg"):@image-url("src/vault.svg");}
 }
 for dot in [{dx:51,dy:45},{dx:244,dy:157},{dx:22,dy:171}]:Rectangle{x:parent.width - dot.dx*1px;y:dot.dy*1px;width:8px;height:8px;border-radius:4px;background:#60d6ff;}
 Label{x:29px;y:25px;height:44px;font-size:30px;font-weight:700;text:root.busy?(root.op==1||root.op==5?root.t("Limpiando…","Cleaning…"):root.op==2?root.t("Restaurando…","Restoring…"):root.op==3?root.t("Eliminando…","Deleting…"):root.op==4?root.t("Cuarentena…","Quarantine…"):root.t("Analizando…","Scanning…")):root.done?(root.any?root.total+root.t(" por limpiar"," to clean"):root.t("Tu equipo está limpio","Your PC is clean")):root.page==1?root.t("Elige qué analizar","Choose what to scan"):root.t("Analiza tu equipo","Scan your PC");}
 Label{x:30px;y:78px;width:parent.width - 300px;height:46px;wrap:word-wrap;color:#c1d0df;font-size:16px;text:root.busy?root.status:root.note!=""?root.note:root.page==1?root.t("Activa las categorías que quieres incluir.","Turn on the categories you want to include."):root.t("Descubre cuánto espacio ocupan las cachés y los temporales.","See how much space caches and temporary files are using.");}
 if root.busy&&root.progress>=0:Rectangle{x:30px;y:122px;width:min(420px,parent.width - 330px);height:5px;border-radius:2.5px;background:#1d3140;
 Rectangle{x:0;width:parent.width*clamp(root.progress/100,0,1);height:100%;border-radius:2.5px;background:#69daff;}}
 Rectangle{x:30px;y:144px;width:224px;height:56px;
 function press(){if(root.guard){return;}if(root.busy){root.stop();}else if(root.done&&root.any){root.choose(-4);root.prompt=1;}else{root.scan();}}
 Image{width:100%;height:100%;source:!act.enabled?@image-url("src/go3.svg"):act.pressed?@image-url("src/go2.svg"):act.has-hover?@image-url("src/go1.svg"):@image-url("src/go0.svg");}
 Label{x:8px;width:parent.width - 16px;overflow:elide;y:act.pressed?3px:0px;height:51px;horizontal-alignment:center;font-size:18px;font-weight:700;color:act.enabled?#21190f:#a8b7c9;text:root.busy?root.t("Detener","Stop"):root.mask==0?root.t("Elige una categoría","Choose a category"):root.done&&root.any?root.t("Limpiar ","Clean ")+root.total:root.done?root.t("Volver a analizar","Scan again"):root.t("Analizar ahora","Scan now");}
 act:=TouchArea{enabled:root.busy||root.mask>0;mouse-cursor:pointer;clicked=>{parent.press();}}
 Focus{r:10px;height:51px;active:act.enabled;go=>{parent.press();}}}
 if root.done&&root.any&&!root.busy:Link{x:263px;width:92px;y:149px;label:root.t("Revisar","Review");hit=>{root.view(8);}}
 if root.done&&root.any&&!root.busy:Link{x:357px;width:112px;y:149px;label:root.t("Reanalizar","Rescan");hit=>{root.scan();}}
 }
 if root.home:Label{x:0;y:315px;height:65px;text:root.t("Categorías","Categories");font-size:21px;font-weight:650;}
 if root.home&&!root.busy:Link{x:parent.width - self.width;y:328px;width:136px;label:root.page==0?root.t("Personalizar   ›","Customize   ›"):root.t("Ver resumen   ›","See overview   ›");hit=>{root.view(11 - root.page);}}
 if root.home&&!root.busy&&root.windows&&!root.admin:Link{x:parent.width - 430px;y:328px;width:285px;label:root.t("Incluir archivos del sistema   ›","Include system files   ›");hit=>{root.elevate();}}
 if root.home:Rectangle{x:0;y:380px;width:100%;height:parent.height - 406px;background:transparent;
 for name[i] in root.names:Rectangle{
 x:mod(i,2)*(self.width + 10px);y:floor(i/2)*(self.height + 9px);width:(parent.width - 10px)/2;height:(parent.height - 27px)/4;
 property<bool> chosen:mod(floor(root.mask/pow(2,i)),2)==1;
 Relief{width:100%;height:100%;r:12px;down:over.pressed;rim:over.has-hover?#5cc4ee:#252a31;glow:over.has-hover?#4f9fc2:#2b3038;shade:#07090b;face:over.pressed?#0f2430:over.has-hover?#1a3a4b:#14171c;}
 Rectangle{x:over.has-hover?17px:15px;animate x {duration:135ms;}width:42px;height:42px;border-radius:11px;background:root.inks[i].with-alpha(0.12);opacity:parent.chosen?1:0.45;
 property<bool> work:root.motion&&root.busy&&root.op!=4&&parent.chosen;
 // Cada icono sube y baja con un desfase; el que se está procesando late más.
 property<float> beat:self.work?sin(mod(animation-tick() + i*140ms,1100ms)/1100ms*360deg):0;
 if self.work&&root.current==i:Orbit{width:100%;height:100%;radius:25px;dot:5px;ink:root.inks[i];}
 Image{width:32px + (parent.work&&root.current==i?parent.beat*4px:0px);height:self.width;y:(parent.height - self.height)/2 - parent.beat*3px;source:i==0?@image-url("src/i8.svg"):i==1?@image-url("src/i9.svg"):i==2?@image-url("src/i10.svg"):i==3?@image-url("src/i11.svg"):i==4?@image-url("src/c4.svg"):i==5?@image-url("src/c5.svg"):i==6?@image-url("src/c6.svg"):@image-url("src/c7.svg");}}
 Label{x:70px;y:parent.height/2 - 25px;height:24px;width:parent.width - 128px;overflow:elide;text:name;font-weight:600;color:parent.chosen?#f4f7fc:#9aa7b6;}
 Label{x:70px;y:parent.height/2 + 1px;height:22px;width:parent.width - (root.page==1?132px:112px);overflow:elide;text:!parent.chosen?root.t("Excluida","Excluded"):root.busy&&root.op!=4?(root.current==i?root.t("Procesando…","Processing…"):root.descriptions[i]):root.done?root.amounts[i]:root.descriptions[i];font-size:14px;color:root.done&&!root.busy&&parent.chosen?#78dcfa:#aab8ca;}
 if root.page==0:Glyph{x:parent.width - 36px;source:@image-url("src/i12.svg");}
 if root.page==1:Rectangle{property<bool> on-state:parent.chosen;x:parent.width - 60px;width:45px;height:25px;background:parent.chosen?#62d2fb:#5f7386;border-radius:13px;
 animate background {duration:150ms;}
 Rectangle{x:parent.on-state?22px:3px;width:20px;height:20px;background:#f3faff;border-radius:10px;animate x {duration:160ms;}}
 }
 Focus{r:12px;active:!root.busy;go=>{if(root.page==1){root.toggle(i);}else{root.view(i);}}}
 over:=TouchArea{enabled:!root.busy;mouse-cursor:pointer;clicked=>{if(root.page==1){root.toggle(i);}else{root.view(i);}}}
 }}
 if root.page==11:Rectangle{x:0;y:94px;width:100%;height:parent.height - 117px;
 Option{y:0;ink:#64ccff;icon:@image-url("src/globe.svg");title:root.t("Idioma","Language");note:root.t("Cambia toda la aplicación al momento.","Changes the whole app right away.");
 choices:["Español","English"];chosen:root.en?1:0;pick(i)=>{root.setting(0,i);}}
 Option{y:104px;ink:#ffb15e;icon:@image-url("src/bin2.svg");title:root.t("Al limpiar","When cleaning");note:root.t("Siempre verás una confirmación antes.","You'll always see a confirmation first.");
 choices:root.en?["Ask","Quarantine","Delete"]:["Preguntar","Cuarentena","Eliminar"];chosen:root.mode;pick(i)=>{root.setting(1,i);}}
 Option{y:208px;ink:#51dfbc;icon:@image-url("src/play.svg");title:root.t("Animaciones","Animations");note:root.t("Iconos en movimiento mientras trabaja.","Icons move while it works.");
 choices:root.en?["On","Off"]:["Activadas","Quitadas"];chosen:root.motion?0:1;pick(i)=>{root.setting(2,i);}}
 }
 if (root.page>=5&&root.page<11)||root.page==12:Rectangle{x:0;y:94px;width:100%;height:parent.height - 117px;
 Rectangle{x:0;y:0;width:100%;height:103px;background:#101b25;border-width:1px;border-color:#263e51;border-radius:14px;
 Rectangle{x:18px;width:62px;height:62px;border-radius:16px;background:#193348;
 property<bool> work:root.motion&&(root.fetching||root.acting);
 property<float> beat:self.work?sin(mod(animation-tick(),1000ms)/1000ms*360deg):0;
 if self.work:Orbit{width:100%;height:100%;radius:39px;dot:7px;ink:root.page==5?#ffa069:root.page==6?#71dfbc:#72d8ff;}
 // Lupa en archivos, caída al desinstalar, latido en inicio, vaivén en el resto.
 Glyph{width:37px + (root.page==7||root.page==6?parent.beat*4px:0px);height:self.width;
 x:(parent.width - self.width)/2 + (root.page>=9||root.page==8?parent.beat*6px:0px);
 y:(parent.height - self.height)/2 + (root.page==5?abs(parent.beat)*6px:0px);
stroke:root.page==5?#ffa069:root.page==6?#71dfbc:#72d8ff;source:root.page==5?@image-url("src/apps.svg"):root.page==6?@image-url("src/update.svg"):root.page==7?@image-url("src/start.svg"):root.page==9?@image-url("src/i3.svg"):root.page==10?@image-url("src/copy.svg"):root.page==12?@image-url("src/chrome.svg"):@image-url("src/disk.svg");}}
 Label{x:97px;y:11px;height:33px;width:parent.width - 289px;text:root.tool-title;font-size:19px;font-weight:650;overflow:elide;}
 Label{x:97px;y:44px;height:45px;width:parent.width - 285px;text:root.tool-note;color:#b9c9d8;wrap:word-wrap;overflow:elide;font-size:14px;}
 Action{x:parent.width - 171px;width:151px;label:root.acting&&root.stoppable?(root.halting?root.t("Deteniendo…","Stopping…"):root.t("Detener","Stop")):root.fetching?root.t("Consultando…","Loading…"):root.t("Actualizar lista","Refresh list");active:root.acting?root.stoppable&&!root.halting:!root.fetching;hit=>{if(root.acting){root.halt();}else{root.load-tool();}}}
 if root.acting&&root.tool-progress>=0:Rectangle{x:12px;y:parent.height - 7px;width:parent.width - 24px;height:4px;border-radius:2px;background:#1d3140;
 Rectangle{x:0;width:parent.width*clamp(root.tool-progress/100,0,1);height:100%;border-radius:2px;background:#69daff;animate width {duration:200ms;}}}
 if (root.fetching||root.acting)&&root.tool-progress<0:Rectangle{x:18px + (parent.width - 152px)*(root.motion?0.5 + 0.5*sin(mod(animation-tick(),2000ms)/2000ms*360deg):0.5);y:parent.height - 4px;height:3px;width:116px;background:#69daff;border-radius:2px;}
 }
 if root.page==8:Action{x:0;y:119px;width:290px;active:root.windows&&!root.acting;label:root.t("Crear punto de restauración…","Create restore point…");hit=>{root.restore-point();}}
 if root.page!=8:Rectangle{x:0;y:119px;height:43px;width:parent.width - 223px;border-radius:9px;background:#10151c;border-width:1px;border-color:query.has-focus?#60d0ff:#5b7086;
 if root.filter=="":Label{x:14px;text:root.t("Filtrar","Filter");color:#8393a7;font-size:15px;}
 query:=TextInput{enabled:!Ui.modal;x:14px;width:parent.width - 58px;height:100%;vertical-alignment:center;color:#ffffff;font-size:16px;single-line:true;text<=>root.filter;edited=>{root.tool-scroll=0px;root.find-tool();}}
 if root.filter!="":Link{x:parent.width - 42px;width:40px;label:"×";hit=>{root.filter="";root.tool-scroll=0px;root.find-tool();}}
 }
 Action{x:parent.width - 209px;y:119px;width:209px;active:!root.acting&&(root.page==10||root.page==12?root.bulk:root.page==6?root.bulk&&root.windows:root.windows);label:root.page==7?root.t("Inicio en Windows","Windows startup"):root.page==8?root.t("Almacenamiento","Storage"):root.page==9?root.t("Abrir papelera","Open Recycle Bin"):root.page==6?root.t("Actualizar todo…","Update all…"):root.page==10?root.t("Retirar copias…","Remove copies…"):root.page==12?root.t("Quitar antiguas…","Remove old ones…"):root.t("Apps de Windows","Windows Apps");hit=>{root.settings();}}
 if root.tools.length==0:Label{x:25px;y:196px;width:parent.width - 50px;height:140px;text:root.empty-text;wrap:word-wrap;color:#b7c8da;horizontal-alignment:center;}
 tool-list:=Rectangle{x:0;y:178px;width:100%;height:parent.height - 178px - 36px;clip:true;
 property<length> pitch:54px;
 property<int> first:max(0,floor(-1*root.tool-scroll/self.pitch));
 Flickable{x:0;y:0;width:parent.width - (root.tools.length*tool-list.pitch - 5px>tool-list.height?20px:0px);height:100%;viewport-width:self.width;viewport-height:max(self.height,root.tools.length*tool-list.pitch - 5px);viewport-y<=>root.tool-scroll;
 for slot in ceil(tool-list.height/tool-list.pitch) + 1:tcard:=Rectangle{
 property<int> k:tool-list.first + slot;
 property<ToolRow> item:root.tools[self.k];
 visible:self.k<root.tools.length;
 x:0;y:self.k*tool-list.pitch;width:100%;height:tool-list.pitch - 5px;
 border-radius:9px;border-color:#2b343f;border-width:1px;background:#11161d;
 // El icono del programa llega al tamaño exacto en píxeles; sin él, su inicial.
 // Inicio de Windows: verde lo que se abre solo, rojo lo desactivado.
 property<color> hue:self.item.state==1?#52dfa6:#ff8a7a;
 if tcard.item.state>0:Rectangle{x:1px;y:9px;width:3px;height:parent.height - 18px;border-radius:1.5px;background:tcard.hue;}
 if tcard.item.pic:Image{x:11px;width:32px;height:32px;source:tcard.item.icon;}
 if !tcard.item.pic:Rectangle{x:11px;width:33px;height:33px;border-radius:8px;background:tcard.item.state==1?#12382d:tcard.item.state==2?#3a1d1d:#202e40;
 Label{horizontal-alignment:center;font-weight:700;color:tcard.item.state>0?tcard.hue:#9adaff;text:tcard.item.initial;font-size:15px;}}
 Label{x:56px;y:tcard.item.desc==""?(parent.height - self.height)/2:parent.height/2 - 20px;height:20px;width:parent.width - (root.page==8?380px:root.page>=9?316px:204px);text:tcard.item.name;overflow:elide;font-size:15px;font-weight:650;}
 if tcard.item.state>0:Label{x:56px;y:parent.height/2;height:19px;width:78px;text:tcard.item.state==1?root.t("Activado","Enabled"):root.t("Desactivado","Disabled");font-size:13px;font-weight:650;color:tcard.hue;}
 Label{x:tcard.item.state>0?138px:56px;y:parent.height/2;height:19px;width:parent.width - (tcard.item.state>0?82px:0px) - (root.page==8?380px:root.page>=9?316px:204px);text:tcard.item.desc;overflow:elide;font-size:13px;color:#b4c3d6;}
 if tcard.item.button!="":Action{x:parent.width - 130px;width:119px;height:33px;font:14px;danger:root.page==5;active:root.windows&&!root.fetching&&!root.acting;label:tcard.item.button;hit=>{root.inspect(tcard.k);}}
 if root.page>=9:Action{x:parent.width - 234px;width:97px;height:33px;font:14px;active:root.windows&&!root.acting;label:root.t("Mostrar","Show");hit=>{root.locate(tcard.k);}}
 if root.page==8:Rectangle{x:parent.width - 306px;width:149px;height:11px;background:#2c3849;border-radius:5px;
 Rectangle{x:0;width:parent.width*tcard.item.percent/100;height:100%;border-radius:5px;background:tcard.item.percent>89?#ff9054:#57dcca;}}
 }}
 Scrollbar{x:parent.width - 12px;y:0;height:100%;content:root.tools.length*tool-list.pitch - 5px;offset<=>root.tool-scroll;}
 }
 Label{x:0;y:parent.height - 30px;height:30px;width:100%;text:root.fetching?"":root.count-label;horizontal-alignment:center;color:#c5d2e0;font-size:15px;}
 }
 if !root.home&&root.page<5:Rectangle{x:0;y:94px;height:parent.height - 118px;width:100%;border-radius:14px;background:#101216;
 Link{x:4px;y:8px;width:104px;label:root.t("‹  Volver","‹  Back");hit=>{root.view(10);}}
 Label{x:125px;y:8px;width:parent.width - 140px;height:40px;wrap:word-wrap;color:#9fdfff;font-size:15px;text:root.busy?root.status:root.summary;}
 if root.page==3:Rectangle{x:16px;y:62px;width:parent.width - 28px;height:parent.height - 78px;clip:true;
 Flickable{x:0;y:0;width:parent.width - 20px;height:100%;viewport-width:self.width;viewport-height:max(self.height,root.history.length*42px);viewport-y<=>root.log-scroll;
 for line[i] in root.history:Rectangle{x:0;y:i*42px;width:100%;height:42px;
 Rectangle{x:0;y:0;width:100%;height:1px;background:#37414f;}
 Label{x:8px;width:parent.width - 16px;height:100%;text:line;wrap:word-wrap;overflow:elide;font-size:14px;}}}
 Scrollbar{x:parent.width - 12px;y:0;height:100%;content:root.history.length*42px;offset<=>root.log-scroll;}}
 if root.page!=3:Rectangle{x:0;y:57px;width:100%;height:parent.height - 57px;
 Action{x:root.page==4?15px:194px;y:0;width:157px;label:root.page==4?root.t("Marcar todo","Select all"):root.t("Marcar aptos","Select ready");active:root.files.length>0;hit=>{root.choose(-3);}}
 if root.page!=4:Action{x:15px;y:0;width:170px;label:root.only?root.t("Ver todos","Show all"):root.t("Solo aptos","Ready only");hit=>{root.only=!root.only;root.file-scroll=0px;root.refresh();}}
 Action{x:parent.width - 156px;y:0;width:140px;active:root.picked;label:root.t("Desmarcar","Unselect");hit=>{root.choose(-2);}}
 if root.files.length==0:Label{x:23px;y:115px;width:parent.width - 46px;wrap:word-wrap;color:#acbdce;text:root.busy?root.t("Cargando…","Loading…"):root.page==4?root.t("La cuarentena está vacía.","Quarantine is empty."):root.detail>=0&&root.detail<8&&mod(floor(root.mask/pow(2,root.detail)),2)==0?root.t("Esta categoría está excluida. Actívala en Personalizar y vuelve a analizar.","This category is excluded. Turn it on in Customize and scan again."):!root.done?root.t("Analiza el equipo desde Resumen.","Scan your PC from Overview."):root.only?root.t("Sin archivos aptos. Pulsa Ver todos para consultar el resto.","No files ready to clean. Press Show all to see the rest."):root.t("No hay archivos en esta selección.","There are no files in this selection.");}
 file-list:=Rectangle{x:13px;y:54px;width:parent.width - 21px;height:parent.height - 54px - 66px;clip:true;
 property<length> pitch:47px;
 property<int> first:max(0,floor(-1*root.file-scroll/self.pitch));
 // Con teclado: flechas para moverse, Espacio marca, Intro muestra los datos.
 function step(to:int){root.cursor=clamp(to,0,max(0,root.files.length - 1));
 if(root.cursor*self.pitch<-1*root.file-scroll){root.file-scroll=-1*root.cursor*self.pitch;}
 if((root.cursor + 1)*self.pitch>self.height - root.file-scroll){root.file-scroll=self.height - (root.cursor + 1)*self.pitch;}}
 keys:=FocusScope{focus-on-click:false;enabled:!Ui.modal&&root.files.length>0;
 key-pressed(e)=>{
 if(e.text==Key.DownArrow){file-list.step(root.cursor + 1);return accept;}
 if(e.text==Key.UpArrow){file-list.step(root.cursor - 1);return accept;}
 if(e.text==Key.PageDown){file-list.step(root.cursor + 8);return accept;}
 if(e.text==Key.PageUp){file-list.step(root.cursor - 8);return accept;}
 if(e.text==Key.Home){file-list.step(0);return accept;}
 if(e.text==Key.End){file-list.step(root.files.length - 1);return accept;}
 if(e.text==" "){file-list.step(root.cursor);if(root.files[root.cursor].mark!=2){root.choose(root.cursor);}return accept;}
 if(e.text==Key.Return){file-list.step(root.cursor);root.result-kind=0;root.info(root.cursor);return accept;}
 return reject;}}
 Flickable{x:0;y:0;width:parent.width - (root.files.length*file-list.pitch - 3px>file-list.height?18px:0px);height:100%;viewport-width:self.width;viewport-height:max(self.height,root.files.length*file-list.pitch - 3px);viewport-y<=>root.file-scroll;
 for slot in ceil(file-list.height/file-list.pitch) + 1:fcard:=Rectangle{
 property<int> k:file-list.first + slot;
 property<FileRow> item:root.files[self.k];
 visible:self.k<root.files.length;
 x:0;y:self.k*file-list.pitch;width:100%;height:file-list.pitch - 3px;
 border-radius:8px;border-width:keys.has-focus&&root.cursor==self.k?2px:0px;border-color:#ffc06a;background:fcard.item.mark==1?#17384a:pick.has-hover?#264153:#171c23;
 Rectangle{x:13px;width:20px;height:20px;border-radius:5px;border-width:fcard.item.mark==1?0px:2px;border-color:fcard.item.mark==2?#3a444f:#5f8aa3;background:fcard.item.mark==1?#5fd0fa:fcard.item.mark==2?#1c2229:#0f1419;
 if fcard.item.mark==1:Glyph{width:16px;height:16px;stroke:#06212f;source:@image-url("src/i6.svg");}}
 Label{x:44px;width:parent.width - 98px;height:100%;text:fcard.item.text;wrap:word-wrap;overflow:elide;font-size:13px;color:fcard.item.mark==2?#b9c3cf:#eef4fc;}
 pick:=TouchArea{x:0;width:parent.width - 52px;enabled:fcard.item.mark!=2;mouse-cursor:pointer;clicked=>{root.choose(fcard.k);}}
 Action{x:parent.width - 47px;width:38px;height:32px;font:14px;keys:false;label:"i";hit=>{root.result-kind=0;root.info(fcard.k);}}
 }}
 Scrollbar{x:parent.width - 12px;y:0;height:100%;content:root.files.length*file-list.pitch - 3px;offset<=>root.file-scroll;}
 }
 Label{x:16px;y:parent.height - 53px;height:42px;width:parent.width - 378px;text:root.action-label;wrap:word-wrap;font-size:15px;color:#99dfff;}
 Action{x:parent.width - 185px;y:parent.height - 55px;width:170px;label:root.page==4?root.t("Restaurar","Restore"):root.t("Limpiar…","Clean…");active:root.picked;hit=>{root.prompt=root.page==4?2:1;}}
 if root.page==4:Action{x:parent.width - 355px;y:parent.height - 55px;width:156px;label:root.t("Eliminar…","Delete…");danger:true;active:root.picked;hit=>{root.prompt=3;}}
 }
 }
 }
 if root.pending!="":Rectangle{width:100%;height:100%;background:#000000ba;TouchArea{scroll-event=>{accept}}
 FocusScope{focus-on-click:false;focus-on-tab-navigation:false;init=>{self.focus();}key-pressed(e)=>{if(e.text==Key.Escape){root.pending="";return accept;}return reject;}
 Rectangle{width:590px;height:300px;background:#141a22;border-radius:16px;border-color:#485c73;border-width:1px;
 Label{x:26px;y:24px;text:root.page==8?root.ask-title:root.page==5?root.t("Desinstalar programa","Uninstall program"):root.page>=9?root.t("Enviar a la papelera","Send to Recycle Bin"):root.t("Actualizar programas","Update programs");font-size:24px;font-weight:650;}
 Label{x:26px;y:63px;height:153px;width:538px;wrap:word-wrap;overflow:elide;vertical-alignment:top;text:root.pending;}
 Action{top:true;x:24px;y:230px;width:160px;label:root.t("Cancelar","Cancel");hit=>{root.pending="";}}
 Action{top:true;slot:1;x:330px;y:230px;width:236px;danger:root.page==5;label:root.page==8?root.ask-yes:root.page==5?root.t("Sí, desinstalar","Yes, uninstall"):root.page>=9?root.t("Sí, a la papelera","Yes, recycle"):root.t("Sí, actualizar","Yes, update");hit=>{root.pending="";root.execute-tool();}}
 }}}
 if root.about:Rectangle{width:100%;height:100%;background:#000000ba;TouchArea{scroll-event=>{accept}}
 FocusScope{focus-on-click:false;focus-on-tab-navigation:false;init=>{self.focus();}key-pressed(e)=>{if(e.text==Key.Escape){root.about=false;return accept;}return reject;}
 Rectangle{width:505px;height:345px;background:#141a22;border-radius:16px;border-color:#485c73;border-width:1px;
 Label{x:28px;y:26px;text:"RustClean 0.7.2";font-size:25px;font-weight:650;}
 Label{x:28px;y:76px;text:root.t("Limpieza y mantenimiento para Windows · Rust y Slint","Cleaning and maintenance for Windows · Rust and Slint");color:#adc4d6;}
 Label{x:28px;y:104px;text:root.t("© 2026 RUST_SOLUTIONS · Código abierto, GPL-3.0","© 2026 RUST_SOLUTIONS · Open source, GPL-3.0");color:#ffb46a;font-weight:650;}
 Rectangle{x:132px;y:148px;width:240px;height:96px;background:#fafafa;border-radius:9px;AboutSlint{width:100%;height:100%;}}
 Action{top:true;x:277px;y:276px;width:196px;label:root.t("Cerrar","Close");hit=>{root.about=false;}}
 }}}
 if root.prompt>0||root.message!="":Rectangle{width:100%;height:100%;background:#000000b5;TouchArea{scroll-event=>{accept}}
 function shut(){root.prompt=0;root.message="";root.heading="";root.result-kind=0;}
 FocusScope{focus-on-click:false;focus-on-tab-navigation:false;init=>{self.focus();}key-pressed(e)=>{if(e.text==Key.Escape){parent.shut();return accept;}return reject;}
 Rectangle{width:600px;height:278px;background:#131a23;border-radius:16px;border-color:#44586c;border-width:1px;
 Label{x:26px;y:24px;font-size:23px;font-weight:650;text:root.prompt==0&&root.heading!=""?root.heading:root.prompt==0?(root.result-kind==1?root.t("Limpieza completada","Cleanup complete"):root.result-kind==2?root.t("Restauración","Restore"):root.result-kind==3||root.result-kind==5?root.t("Espacio liberado","Space freed"):"RustClean"):root.prompt==1?root.t("Limpiar archivos","Clean files"):root.prompt==2?root.t("Restaurar selección","Restore selection"):root.t("Eliminar definitivamente","Delete permanently");}
 if root.result-kind>0&&root.prompt==0:Rectangle{
 x:438px;y:56px;width:140px;height:130px;
 if root.result-kind==1:Rectangle{
 x:0;y:0;width:100%;height:100%;
 for j in [0,1,2,3,4,5]:Rectangle{property<float> ph:clamp(root.finish*1.6 - j*0.09,0,1);x:46px + self.ph*86px;y:103px - sin(self.ph*180deg)*(20px + j*7px);width:6px;height:6px;border-radius:4px;opacity:1 - self.ph;background:#8cefff;}
 }
 Image{x:root.result-kind==1?4px + 22px*sin(360deg*root.finish):17px;y:root.result-kind==1?4px - 14px*sin(180deg*root.finish):16px - 12px*sin(180deg*root.finish);width:root.result-kind==1?121px:100px;height:self.width;source:root.result-kind==1?@image-url("src/broom.svg"):root.result-kind==2?@image-url("src/restore.svg"):@image-url("src/bin.svg");}
 }
 Label{x:26px;y:68px;width:root.result-kind>0&&root.prompt==0?395px:548px;height:136px;wrap:word-wrap;overflow:elide;vertical-alignment:top;font-size:17px;text:root.prompt==0?root.message:(root.prompt==1&&root.mode==1?root.store-label:root.action-label)+"\n"+(root.prompt==1?(root.mode==0?root.t("Eliminar libera el espacio ahora y no se puede deshacer. Cuarentena los guarda para restaurarlos, pero siguen ocupando espacio.","Deleting frees the space now and can't be undone. Quarantine keeps them so you can restore them, but they still take up space."):root.mode==1?root.t("Se guardarán en Cuarentena. Podrás restaurarlos, pero siguen ocupando espacio.","They will be kept in Quarantine. You can restore them, but they still take up space."):root.t("Se eliminarán y el espacio quedará libre ahora. No se puede deshacer.","They will be deleted and the space freed now. This can't be undone."))+(root.mode==0?root.direct-note:root.mode==1?root.direct-store:""):root.prompt==2?root.t("Se devolverán a su carpeta original sin sobrescribir archivos existentes.","They will return to their original folder without overwriting existing files."):root.t("Esta acción es irreversible. Se borrarán del disco los archivos seleccionados de la cuarentena.","This can't be undone. The selected quarantined files will be erased from disk."));}
 if root.prompt>0:Action{top:true;x:25px;y:207px;width:135px;label:root.t("Cancelar","Cancel");hit=>{root.prompt=0;}}
 if root.prompt==1&&root.mode==0:Action{top:true;slot:1;x:170px;y:207px;width:182px;active:root.storable;label:root.t("A cuarentena","To quarantine");hit=>{root.prompt=0;root.work(1);}}
 Action{top:true;slot:root.prompt==0?0:root.prompt==1&&root.mode==0?2:1;property<bool> store:root.prompt==1&&root.mode==1;x:root.prompt==1?362px:334px;y:207px;width:root.prompt==1?213px:240px;active:!self.store||root.storable;danger:root.prompt==3||(root.prompt==1&&!self.store);label:root.prompt==0?root.t("Entendido","Got it"):self.store?root.t("A cuarentena","To quarantine"):root.prompt==1?root.t("Eliminar y liberar","Delete and free up"):root.prompt==2?root.t("Restaurar","Restore"):root.t("Eliminar para siempre","Delete forever");hit=>{if(root.prompt>0){root.work(root.prompt==1?(self.store?1:5):root.prompt);}root.prompt=0;root.message="";root.heading="";root.result-kind=0;}}
 }}}
 if root.leaving:Rectangle{width:100%;height:100%;background:#000000ba;TouchArea{scroll-event=>{accept}}
 FocusScope{focus-on-click:false;focus-on-tab-navigation:false;init=>{self.focus();}key-pressed(e)=>{if(e.text==Key.Escape){root.leaving=false;return accept;}return reject;}
 Rectangle{width:560px;height:236px;background:#141a22;border-radius:16px;border-color:#485c73;border-width:1px;
 Label{x:26px;y:24px;text:root.t("RustClean está trabajando","RustClean is working");font-size:23px;font-weight:650;}
 Label{x:26px;y:68px;height:84px;width:508px;wrap:word-wrap;vertical-alignment:top;text:root.page==5?root.t("El desinstalador seguirá abierto aunque cierres RustClean.","The uninstaller will stay open even if you close RustClean."):root.page==8?root.t("Windows seguirá con la tarea aunque cierres RustClean.","Windows will carry on with the task even if you close RustClean."):root.t("Se terminará lo que está a medias y la app se cerrará sola. Lo que ya esté hecho se queda hecho.","The step in progress will finish and the app will close by itself. What is already done stays done.");}
 Action{top:true;x:24px;y:168px;width:236px;label:root.t("Seguir trabajando","Keep working");hit=>{root.leaving=false;}}
 Action{top:true;slot:1;x:300px;y:168px;width:236px;danger:true;label:root.t("Detener y salir","Stop and exit");hit=>{root.leaving=false;root.leave();}}
 }}}
}
}
/// Reduce una imagen promediando todos sus píxeles. El motor por software se
/// salta puntos al reducir y deja los bordes en escalera.
pub type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;
fn shrink(src: &Pixels, side: u32) -> Pixels {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let px = src.as_slice();
    let mut out = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(side, side);
    for (i, o) in out.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % side as usize, i / side as usize);
        let edge = |n: usize, size: usize| n as f32 * size as f32 / side as f32;
        let (x0, x1) = (edge(x, w), edge(x + 1, w));
        let (y0, y1) = (edge(y, h), edge(y + 1, h));
        let (mut sum, mut area) = ([0f32; 4], 0f32);
        for sy in y0 as usize..(y1.ceil() as usize).min(h) {
            let wy = y1.min(sy as f32 + 1.) - y0.max(sy as f32);
            for sx in x0 as usize..(x1.ceil() as usize).min(w) {
                let k = wy * (x1.min(sx as f32 + 1.) - x0.max(sx as f32));
                let p = px[sy * w + sx];
                // El color pesa según su opacidad: sin halos en el borde.
                let a = k * p.a as f32;
                sum[0] += a * p.r as f32;
                sum[1] += a * p.g as f32;
                sum[2] += a * p.b as f32;
                sum[3] += a;
                area += k;
            }
        }
        if sum[3] > 0. {
            let c = |v: f32| (v / sum[3]).round() as u8;
            *o = slint::Rgba8Pixel::new(
                c(sum[0]),
                c(sum[1]),
                c(sum[2]),
                (sum[3] / area).round() as u8,
            );
        }
    }
    out
}
/// Prepara el logo y vuelve a hacerlo si la ventana pasa a otra pantalla.
fn setup_logo(a: &App) {
    let Some(full) = a.get_logo().to_rgba8() else {
        return;
    };
    let fit = move |a: &App| {
        let side = (46. * a.window().scale_factor()).round().clamp(16., 512.);
        a.set_logo(slint::Image::from_rgba8(shrink(&full, side as u32)));
    };
    fit(a);
    let w = a.as_weak();
    a.on_fit_logo(move || fit(&w.unwrap()));
}
fn model(v: Vec<String>) -> ModelRc<SharedString> {
    std::rc::Rc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
    .into()
}
fn size(n: u64) -> String {
    let mut f = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if unit == "B" && f < 1024. {
            return format!("{n} B");
        }
        if f < 1024. || unit == "TB" {
            let s = format!("{f:.1} {unit}");
            return if lang::en() { s } else { s.replace('.', ",") };
        }
        f /= 1024.;
    }
    unreachable!()
}
mod chrome;
mod engine;
mod finder;
#[macro_use]
mod lang;
use lang::tr;
mod store;
mod system;
mod tools_panel;
#[cfg(windows)]
mod win;
include!("controller.rs");
#[cfg(windows)]
fn native_frame(win: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
    }
    let provider = win.window_handle();
    let Ok(handle) = provider.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(h) = handle.as_raw() {
        sharp_icon(h.hwnd.get());
        // Dark mode, rounded corners, border, caption and text (COLORREF).
        // Older versions of Windows retain their default frame for unsupported attributes.
        for (attr, value) in [
            (20, 1u32),
            (33, 2),
            (34, 0x382f29),
            (35, 0x0b0908),
            (36, 0xfdf8f5),
        ] {
            unsafe {
                DwmSetWindowAttribute(h.hwnd.get(), attr, &value, 4);
            }
        }
    }
}
/// Usa el icono del ejecutable en su tamaño exacto para la barra de título y la de tareas.
#[cfg(windows)]
fn sharp_icon(hwnd: isize) {
    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(i: i32) -> i32;
        fn LoadImageW(m: isize, name: usize, kind: u32, w: i32, h: i32, f: u32) -> isize;
        fn SendMessageW(h: isize, m: u32, w: usize, l: isize) -> isize;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> isize;
    }
    unsafe {
        let m = GetModuleHandleW(std::ptr::null());
        // Pequeño (49, 50) y grande (11, 12). Recurso 1, tipo icono.
        for (which, x, y) in [(0, 49, 50), (1, 11, 12)] {
            let icon = LoadImageW(m, 1, 1, GetSystemMetrics(x), GetSystemMetrics(y), 0);
            if icon != 0 {
                SendMessageW(hwnd, 0x80, which, icon);
            }
        }
    }
}
