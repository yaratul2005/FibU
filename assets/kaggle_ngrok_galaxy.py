"""Authenticated live galaxy web app for an interactive Kaggle session."""
import hmac
import json
import secrets
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse


def _unescape(value):
    return value.replace("%7C", "|").replace("%25", "%")


def live_state(workspace, companion):
    systems = []
    state = "Embryo"
    blackhole = {"chunks": 0, "bytes": 0}
    try:
        lines = (workspace / "fibu-galaxy.txt").read_text(encoding="utf-8").splitlines()
    except OSError:
        lines = []
    by_star = {}
    for line in lines:
        fields = line.split("|")
        if fields[0] == "L" and len(fields) == 2:
            state = fields[1]
        elif fields[0] == "S" and len(fields) == 2:
            system = {"star": _unescape(fields[1]), "planets": []}
            by_star[system["star"]] = system
            systems.append(system)
        elif fields[0] == "P" and len(fields) == 4:
            star = _unescape(fields[1])
            if star in by_star:
                try:
                    distance = max(0.05, min(0.95, float(fields[2])))
                except ValueError:
                    distance = 0.5
                by_star[star]["planets"].append(
                    {"text": _unescape(fields[3])[:420], "distance": distance}
                )
        elif fields[0] == "B" and len(fields) == 4:
            try:
                blackhole = {"chunks": int(fields[1]), "bytes": int(fields[2])}
            except ValueError:
                pass
    try:
        fields = (workspace / "fibu-neuro.tsv").read_text(encoding="utf-8").strip().split("|")
        if len(fields) != 12 or fields[0] != "NF1":
            raise ValueError("bad neural state")
        activations = [float(value) for value in fields[4].split(",")]
        neural = {
            "ticks": int(fields[1]),
            "wave": max(0.0, min(1.0, float(fields[3]))),
            "pattern": "".join("1" if value >= 0.5 else "0" for value in activations),
            "context": fields[8],
            "choice": fields[9],
            "quantum_sample": int(fields[10]),
            "quantum_entropy": float(fields[11]),
        }
    except (OSError, ValueError, IndexError):
        neural = {
            "ticks": 0, "wave": 0.0, "pattern": "00000000",
            "context": "rest", "choice": "none",
            "quantum_sample": 0, "quantum_entropy": 0.0,
        }
    try:
        data_chunks = sum(
            1 for line in (workspace / "fibu-data.txt").read_text(encoding="utf-8").splitlines()
            if line.strip()
        )
    except OSError:
        data_chunks = 0
    try:
        learning_examples = sum(
            1 for line in (workspace / "fibu-dialogue-learning.txt").read_text(encoding="utf-8").splitlines()
            if line.startswith("D1|") and len(line.split("|")) == 5
        )
    except OSError:
        learning_examples = 0
    return {
        "galaxy": {
            "state": state, "systems": systems, "system_count": len(systems),
            "planet_count": sum(len(system["planets"]) for system in systems),
            "blackhole": blackhole,
        },
        "data_chunks": data_chunks,
        "learning_examples": learning_examples,
        "neural": neural,
        "camera": companion.observation,
        "time": time.time(),
    }


class _Server(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True


class GalaxyHostedApp:
    def __init__(self, workspace, companion, port=8765):
        self.workspace = Path(workspace)
        self.companion = companion
        self.key = secrets.token_urlsafe(32)
        app = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, _format, *_args):
                return

            def reply(self, status, value, content_type="application/json; charset=utf-8"):
                if isinstance(value, bytes):
                    body = value
                elif isinstance(value, str):
                    body = value.encode("utf-8")
                else:
                    body = json.dumps(value, ensure_ascii=False).encode("utf-8")
                self.send_response(status)
                self.send_header("Content-Type", content_type)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.send_header("X-Content-Type-Options", "nosniff")
                self.end_headers()
                self.wfile.write(body)

            def authorized(self):
                return hmac.compare_digest(
                    self.headers.get("X-Fibu-Session", ""), app.key
                )

            def do_GET(self):
                route = urlparse(self.path).path
                if route == "/":
                    self.reply(200, PAGE, "text/html; charset=utf-8")
                elif not self.authorized():
                    self.reply(403, {"error": "Open your private pairing link first."})
                elif route == "/api/state":
                    self.reply(200, live_state(app.workspace, app.companion))
                elif route == "/api/health":
                    self.reply(200, {"ready": app.companion.process.poll() is None})
                else:
                    self.reply(404, {"error": "not found"})

            def do_POST(self):
                if not self.authorized():
                    self.reply(403, {"error": "pairing required"})
                    return
                try:
                    length = int(self.headers.get("Content-Length", "0"))
                except ValueError:
                    self.reply(400, {"error": "invalid request length"})
                    return
                if length < 0 or length > 1_200_000:
                    self.reply(413, {"error": "frame or message is too large"})
                    return
                try:
                    data = json.loads(self.rfile.read(length).decode("utf-8"))
                except (UnicodeDecodeError, json.JSONDecodeError):
                    self.reply(400, {"error": "invalid JSON"})
                    return
                route = urlparse(self.path).path
                try:
                    if route == "/api/turn":
                        result = app.companion.turn(str(data.get("text", ""))[:1200])
                        self.reply(200, result or {"type": "reply", "text": ""})
                    elif route == "/api/tick":
                        self.reply(200, app.companion.tick())
                    elif route == "/api/frame":
                        image = data.get("image", "")
                        if not image.startswith("data:image/jpeg;base64,"):
                            self.reply(400, {"error": "expected a JPEG frame"})
                            return
                        with app.companion.lock:
                            app.companion.process_frame(image)
                            observation = app.companion.observation
                        self.reply(200, {"camera": observation})
                    elif route == "/api/camera-off":
                        with app.companion.lock:
                            app.companion.observation = None
                            app.companion.previous_gray = None
                        self.reply(200, {"camera": None})
                    else:
                        self.reply(404, {"error": "not found"})
                except Exception as error:
                    self.reply(502, {"error": str(error)[:300]})

        self.server = _Server(("127.0.0.1", port), Handler)
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def pairing_link(self, public_url):
        return public_url.rstrip("/") + "/#key=" + self.key

    def close(self):
        self.server.shutdown()
        self.server.server_close()
        self.companion.close()


PAGE = r"""
<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>FibU · Living Galaxy</title>
<style>
:root{color-scheme:dark;--gold:#e6bf69;--panel:rgba(11,13,20,.72)}
*{box-sizing:border-box}body{margin:0;background:#03040a;color:#f3f3f5;font:15px system-ui;overflow:hidden}
canvas{position:fixed;inset:0;width:100%;height:100%}.hud{position:fixed;inset:0;pointer-events:none}
.dock{pointer-events:auto;position:fixed;left:50%;bottom:24px;transform:translateX(-50%);background:var(--panel);border:1px solid #48403a;border-radius:999px;backdrop-filter:blur(14px)}
.bar{display:flex;gap:9px;padding:9px}.bar button{width:48px;height:48px;background:#10131b;color:#eee;border:1px solid #4a4c55;border-radius:50%;font-size:21px;cursor:pointer}.bar button.on{border-color:var(--gold);color:var(--gold);box-shadow:0 0 18px #e6bf6950}
video{position:fixed;left:18px;bottom:18px;width:160px;border-radius:50%;border:1px solid var(--gold);display:none}
@media(max-width:600px){.dock{bottom:12px}.bar{gap:6px;padding:7px}.bar button{width:44px;height:44px}}
</style>
<canvas id="sky"></canvas>
<div class="hud">
 <video id="preview" autoplay muted playsinline></video>
 <section class="dock"><div class="bar"><button id="mic" aria-label="Start or stop voice" title="Voice">◉</button><button id="language" aria-label="Switch English and Bangla" title="English / Bangla">🇬🇧</button><button id="camera" aria-label="Start or stop camera" title="Camera">◌</button></div></section>
</div>
<script>
(() => {
 const key=new URLSearchParams(location.hash.slice(1)).get("key"),canvas=document.getElementById("sky"),ctx=canvas.getContext("2d");
 const preview=document.getElementById("preview");
 let model={galaxy:{systems:[],blackhole:{chunks:0}},neural:{pattern:"00000000",wave:0}},stream=null,frameTimer=null,points=[];
 let recognition=null,listening=false,busy=false,speaking=false,bengali=false;
 async function api(path,body){const r=await fetch(path,{method:body===undefined?"GET":"POST",headers:{"X-Fibu-Session":key,...(body===undefined?{}:{"Content-Type":"application/json"})},body:body===undefined?undefined:JSON.stringify(body)});const d=await r.json();if(!r.ok)throw Error(d.error||r.statusText);return d;}
 function speak(text){if(!text)return;const spoken=text.replace(/Source: https?:\/\/\S+/g,"").replace(/উৎস: https?:\/\/\S+/g,"").trim();if(!("speechSynthesis"in window))return;const u=new SpeechSynthesisUtterance(spoken);u.lang=/[\u0980-\u09ff]/.test(spoken)?"bn-BD":"en-US";u.onstart=()=>speaking=true;u.onend=()=>{speaking=false;if(listening&&!busy&&recognition)try{recognition.start()}catch(_){}};speechSynthesis.cancel();speechSynthesis.speak(u);}
 function resize(){const d=Math.min(devicePixelRatio||1,2);canvas.width=Math.round(innerWidth*d);canvas.height=Math.round(innerHeight*d);ctx.setTransform(d,0,0,d,0,0);}
 addEventListener("resize",resize);resize();
 function drawBinary(){const bits=model.neural.pattern||"00000000";ctx.font="11px ui-monospace,monospace";for(let y=145;y<innerHeight-90;y+=26)for(let x=12;x<innerWidth-12;x+=24){const i=Math.floor(x/24+y/26)%bits.length;ctx.fillStyle="rgba(119,151,204,"+(.05+.14*(model.neural.wave||0))+")";ctx.fillText(bits[i],x,y);}}
 function drawCortex(cx,cy,t){const wave=model.neural.wave||0,layers=Math.min(22,9+(model.learning_examples||0));for(let layer=0;layer<layers;layer++){const rx=62+layer*13,ry=43+layer*9,phase=t*.00023+layer*.68;ctx.beginPath();for(let n=0;n<=240;n++){const a=n/240*Math.PI*2,ripple=1+(.05+wave*.13)*Math.sin(a*5+phase)+.035*Math.cos(a*9-phase*1.7),x=cx+Math.cos(a)*rx*ripple,y=cy+Math.sin(a)*ry*ripple; if(n===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);}ctx.closePath();ctx.strokeStyle=layer%2===0?`rgba(35,190,255,${.10+wave*.24})`:`rgba(255,175,57,${.08+wave*.21})`;ctx.lineWidth=layer===0?1.8:1;ctx.stroke();}}
 function draw(t){ctx.clearRect(0,0,innerWidth,innerHeight);const gx=innerWidth*.52,gy=innerHeight*.49,gr=ctx.createRadialGradient(gx,gy,10,gx,gy,Math.max(innerWidth,innerHeight)*.8);gr.addColorStop(0,"#101321");gr.addColorStop(.5,"#080a13");gr.addColorStop(1,"#020309");ctx.fillStyle=gr;ctx.fillRect(0,0,innerWidth,innerHeight);drawBinary();
  const systems=model.galaxy.systems||[],cx=innerWidth*.53,cy=innerHeight*.51,scale=Math.min(innerWidth,innerHeight)*.31/Math.sqrt(Math.max(1,systems.length));points=[];
  drawCortex(cx,cy,t);
  systems.forEach((s,i)=>{const a=i*2.399963+Math.sin(t*.00012)*.12,r=i===0?0:scale*Math.sqrt(i),sx=cx+Math.cos(a)*r,sy=cy+Math.sin(a)*r*.62,n=s.planets.length,sr=Math.min(18,5+Math.sqrt(n)*2);
   ctx.strokeStyle="rgba(183,153,99,.18)";ctx.beginPath();ctx.arc(sx,sy,Math.max(34,28+n*8),0,6.283);ctx.stroke();const glow=ctx.createRadialGradient(sx,sy,1,sx,sy,sr*3.4);glow.addColorStop(0,"rgba(255,231,174,.95)");glow.addColorStop(.3,"rgba(229,176,86,.6)");glow.addColorStop(1,"rgba(208,143,53,0)");ctx.fillStyle=glow;ctx.beginPath();ctx.arc(sx,sy,sr*3.4,0,6.283);ctx.fill();ctx.fillStyle="#f0c878";ctx.beginPath();ctx.arc(sx,sy,sr,0,6.283);ctx.fill();
   s.planets.forEach((p,j)=>{const orbit=26+j*13,phase=t*.00022/(1+j*.12)+i*1.7+j*2.05,px=sx+Math.cos(phase)*orbit,py=sy+Math.sin(phase)*orbit*.58;ctx.strokeStyle="rgba(140,160,195,.12)";ctx.beginPath();ctx.ellipse(sx,sy,orbit,orbit*.58,0,0,6.283);ctx.stroke();ctx.fillStyle=j%3===0?"#91b5da":"#d6a95f";ctx.beginPath();ctx.arc(px,py,3.2,0,6.283);ctx.fill();points.push({x:px,y:py,r:11,title:s.star+" · planet "+(j+1),text:p.text});});});
  const bh=model.galaxy.blackhole;if(bh&&bh.chunks>0){const bx=cx,by=cy,br=17+Math.sqrt(bh.chunks)*3,g=ctx.createRadialGradient(bx,by,br*.5,bx,by,br*3);g.addColorStop(0,"#020205");g.addColorStop(.35,"#05040c");g.addColorStop(.48,"rgba(179,89,255,.65)");g.addColorStop(1,"rgba(95,45,155,0)");ctx.fillStyle=g;ctx.beginPath();ctx.arc(bx,by,br*3,0,6.283);ctx.fill();ctx.fillStyle="#020206";ctx.beginPath();ctx.arc(bx,by,br*.52,0,6.283);ctx.fill();}
  requestAnimationFrame(draw);}
 requestAnimationFrame(draw);
 canvas.onclick=e=>{const p=points.find(v=>Math.hypot(e.clientX-v.x,e.clientY-v.y)<v.r);if(p)speak(p.text);};
 async function refresh(){try{model=await api("/api/state");}catch(_){}}
 async function sendText(text){text=text.trim();if(!text||busy)return;busy=true;try{const command=text.toLowerCase().replace(/[.!?।]+$/g,"").trim();if(command==="camera off"||command==="ক্যামেরা বন্ধ")await cameraOff();const result=await api("/api/turn",{text});speak(result.text);}catch(_){speak(bengali?"সংযোগে সমস্যা হয়েছে।":"I lost the connection for a moment.");}finally{busy=false;refresh();}}
 const mic=document.getElementById("mic"),Speech=window.SpeechRecognition||window.webkitSpeechRecognition;
 mic.onclick=()=>{if(listening){listening=false;if(recognition)recognition.stop();if("speechSynthesis"in window)speechSynthesis.cancel();mic.classList.remove("on");mic.setAttribute("aria-label","Start voice");return;}if(!Speech){speak(bengali?"এই ব্রাউজারে কণ্ঠ শনাক্তকরণ নেই।":"Voice recognition is not available in this browser.");return;}recognition=new Speech();recognition.lang=bengali?"bn-BD":"en-US";recognition.continuous=false;recognition.interimResults=false;recognition.onresult=e=>{recognition.stop();sendText(e.results[0][0].transcript);};recognition.onerror=()=>{};recognition.onend=()=>{if(listening&&!busy&&!speaking)setTimeout(()=>{if(listening&&!busy&&!speaking&&recognition)try{recognition.start()}catch(_){}},250);};listening=true;mic.classList.add("on");mic.setAttribute("aria-label","Stop voice");try{recognition.start();}catch(_){listening=false;mic.classList.remove("on");}};
 const language=document.getElementById("language");language.onclick=()=>{bengali=!bengali;language.textContent=bengali?"🇧🇩":"🇬🇧";document.documentElement.lang=bengali?"bn":"en";if(recognition)recognition.lang=bengali?"bn-BD":"en-US";};
 const camera=document.getElementById("camera");
 async function cameraOff(){if(frameTimer)clearInterval(frameTimer);frameTimer=null;if(stream)stream.getTracks().forEach(track=>track.stop());stream=null;preview.srcObject=null;preview.style.display="none";camera.classList.remove("on");camera.setAttribute("aria-label","Start camera");try{await api("/api/camera-off",{});}catch(_){}}
 camera.onclick=async()=>{if(stream){await cameraOff();return;}try{stream=await navigator.mediaDevices.getUserMedia({video:true,audio:false});preview.srcObject=stream;preview.style.display="block";await preview.play();camera.classList.add("on");camera.setAttribute("aria-label","Stop camera");const c=document.createElement("canvas");c.width=320;c.height=240;const g=c.getContext("2d");frameTimer=setInterval(()=>{if(!stream||preview.readyState<2)return;g.drawImage(preview,0,0,320,240);api("/api/frame",{image:c.toDataURL("image/jpeg",.38)}).catch(()=>{});},1600);}catch(_){camera.classList.remove("on");speak(bengali?"ক্যামেরা চালু করা যায়নি।":"I could not start the camera.");}};
 refresh();setInterval(refresh,1800);
 addEventListener("beforeunload",()=>{listening=false;if(recognition)recognition.stop();cameraOff();});
})();
</script></html>
"""
