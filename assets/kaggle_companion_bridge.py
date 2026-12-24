"""Transient Jupyter Comm adapter for the FibU browser companion notebook."""
import atexit
import base64
import json
import re
import subprocess
import threading
from concurrent.futures import ThreadPoolExecutor, as_completed, TimeoutError
from urllib.parse import urlencode
from urllib.request import Request, urlopen


class KaggleCompanion:
    def __init__(self, binary="./target/release/fibu", internet=True, kernel_comm=True):
        command = [binary, "companion", "serve"]
        if internet:
            command.append("--internet")
        self.process = subprocess.Popen(
            command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.lock = threading.Lock()
        self.observation = None
        self.previous_gray = None
        self.detector = None
        self.comm = None
        line = self.process.stdout.readline().strip()
        if not line.startswith("GREETING|"):
            error = self.process.stderr.read()
            self.close()
            raise RuntimeError("FibU companion did not start: " + (error or line))
        self.greeting = bytes.fromhex(line[9:]).decode("utf-8")
        if kernel_comm:
            get_ipython().kernel.comm_manager.register_target(
                "fibu_owner_companion", self.open_comm
            )
        atexit.register(self.close)

    def open_comm(self, comm, _open_msg):
        self.comm = comm
        comm.on_msg(self.on_message)
        comm.send({"type": "ready", "text": self.greeting})

    def on_message(self, message):
        data = message.get("content", {}).get("data", {})
        kind = data.get("type")
        if kind == "frame":
            try:
                with self.lock:
                    self.process_frame(data["image"])
                if self.comm:
                    self.comm.send({"type": "camera", "active": True})
            except Exception as error:
                self.observation = None
                if self.comm:
                    self.comm.send({"type": "camera_error", "text": str(error)})
            return
        if kind == "camera_off":
            with self.lock:
                self.observation = None
                self.previous_gray = None
            return
        if kind not in ("text", "tick"):
            return
        result = self.tick() if kind == "tick" else self.turn(data.get("text", ""))
        if result and self.comm:
            self.comm.send(result)

    def _request(self, request):
        self.process.stdin.write(request + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline().strip()
        status, _, payload = line.partition("|")
        text = bytes.fromhex(payload).decode("utf-8") if payload else ""
        if status == "ERR":
            raise RuntimeError(text)
        return {
            "type": "reply" if status in ("REPLY", "STOP") else status.lower(),
            "text": text,
            "stop": status == "STOP",
        }

    def turn(self, text):
        text = text.strip()
        if not text:
            return None
        with self.lock:
            observation = self.observation
            if text.casefold() == "camera off":
                observation = None
                self.observation = None
                self.previous_gray = None
            fields = "-|-|-" if observation is None else "|".join(map(str, observation))
            result = self._request(
                "USER|" + fields + "|" + text.encode("utf-8").hex()
            )
        if result["type"] != "reply":
            return result
        source = self._save_answer(result["text"])
        if self._needs_research(result["text"]):
            evidence = self.research(text)
            if evidence:
                result["text"] = self._present_evidence(evidence, bengali=self._is_bengali(text))
            else:
                if self._is_bengali(text):
                    result["text"] += " তিনটি প্রকাশ্য উৎসেও নির্ভরযোগ্য মিল পাইনি। বিষয়টি অন্যভাবে বলতে পারো?"
                else:
                    result["text"] += " I searched three public sources and could not verify a useful match. Could you rephrase the topic?"
        if source:
            result["knowledge_added"] = source
        return result

    def tick(self):
        with self.lock:
            result = self._request("TICK")
        if result["text"]:
            source = self._save_answer(result["text"])
            if source:
                result["knowledge_added"] = source
        return result

    @staticmethod
    def _needs_research(text):
        lower = text.lower()
        return any(
            phrase in lower
            for phrase in (
                "could not find a matching source",
                "i am listening. ask me a question",
                "বিশ্বকোষ বা আমার সংরক্ষিত তথ্যে এখনো মিল পাইনি",
                "আমি শুনছি। তুমি বাংলায় প্রশ্ন করতে পারো",
            )
        )

    @staticmethod
    def _is_bengali(text):
        return any("\u0980" <= char <= "\u09ff" for char in text)

    def _persist_fact(self, text, source):
        fact = " ".join(text.split())[:1800]
        if len(fact) < 4 or "|" in source:
            return None
        result = subprocess.run(
            [self.process.args[0], "data", "add-source", source, *fact.split()],
            capture_output=True,
            text=True,
            timeout=15,
        )
        if result.returncode or "ACCEPTED" not in result.stdout:
            return None
        galaxy = subprocess.run(
            [self.process.args[0], "galaxy", "add", *fact.split()],
            capture_output=True,
            text=True,
            timeout=15,
        )
        return result.stdout.strip() if galaxy.returncode == 0 else None

    def _save_answer(self, text):
        match = re.search(r"^(I found information about .+?) Source: (https?://\S+)\. You can ask me .+$", text)
        if not match:
            match = re.search(r"^(.*?) উৎস: (https?://\S+)।", text)
        if not match:
            return None
        return self._persist_fact(match.group(1), match.group(2))

    @staticmethod
    def _fetch_json(url):
        request = Request(
            url,
            headers={"User-Agent": "FibU/0.7 (https://github.com/yaratul2005/FibU)"},
        )
        with urlopen(request, timeout=10) as response:
            return json.loads(response.read(1_000_001).decode("utf-8"))

    @classmethod
    def _wiki_agent(cls, query):
        params = urlencode({
            "action": "query", "generator": "search", "gsrsearch": query,
            "gsrlimit": 1, "prop": "extracts|info", "exintro": 1,
            "explaintext": 1, "inprop": "url", "format": "json",
            "formatversion": 2,
        })
        host = "bn.wikipedia.org" if cls._is_bengali(query) else "en.wikipedia.org"
        data = cls._fetch_json("https://" + host + "/w/api.php?" + params)
        pages = data.get("query", {}).get("pages", [])
        if not pages or not pages[0].get("extract"):
            return None
        page = pages[0]
        summary = page["extract"].split(". ", 2)[0].strip()
        if not summary.endswith("."):
            summary += "."
        return {"agent": "Wikipedia", "text": summary[:360], "source": page.get("fullurl", "")}

    @classmethod
    def _wikidata_agent(cls, query):
        params = urlencode({
            "action": "wbsearchentities", "search": query,
            "language": "en", "format": "json", "limit": 1,
        })
        data = cls._fetch_json("https://www.wikidata.org/w/api.php?" + params)
        results = data.get("search", [])
        if not results:
            return None
        item = results[0]
        description = item.get("description", "").strip()
        if not description:
            return None
        return {
            "agent": "Wikidata",
            "text": (item.get("label", "") + " — " + description)[:360],
            "source": item.get("concepturi", ""),
        }

    @classmethod
    def _openalex_agent(cls, query):
        params = urlencode({"search": query, "per-page": 1, "select": "id,title,publication_year"})
        data = cls._fetch_json("https://api.openalex.org/works?" + params)
        results = data.get("results", [])
        if not results:
            return None
        work = results[0]
        title = work.get("title", "")
        year = work.get("publication_year")
        if not title:
            return None
        return {
            "agent": "OpenAlex",
            "text": f"Research result: {title}" + (f" ({year})" if year else ""),
            "source": work.get("id", ""),
        }

    def research(self, query):
        query = " ".join(query.split())[:180]
        agents = (self._wiki_agent, self._wikidata_agent, self._openalex_agent)
        found = []
        with ThreadPoolExecutor(max_workers=3) as pool:
            futures = [pool.submit(agent, query) for agent in agents]
            try:
                completed = as_completed(futures, timeout=15)
                for future in completed:
                    try:
                        item = future.result()
                    except Exception:
                        continue
                    if item and item["text"] and item["source"]:
                        found.append(item)
            except TimeoutError:
                pass
        for item in found:
            self._persist_fact(item["text"], item["source"])
        return found

    @staticmethod
    def _present_evidence(evidence, bengali=False):
        parts = ["প্রথম খোঁজে উত্তর না পেয়ে আমি কয়েকটি স্বাধীন উৎসে খুঁজেছি।" if bengali else "I searched independent public sources after my first lookup missed."]
        parts.extend(f"{item['agent']} বলছে: {item['text']} উৎস: {item['source']}" if bengali else f"{item['agent']}: {item['text']} Source: {item['source']}" for item in evidence)
        if len(evidence) >= 2:
            parts.append("এগুলো আলাদা উৎসের ফল; মিল আছে মানেই নিশ্চিত সত্য নয়।" if bengali else "These are separate source results; matching results do not by themselves prove a claim.")
        return " ".join(parts)

    def process_frame(self, data_url):
        import cv2
        import numpy as np

        _, encoded = data_url.split(",", 1)
        image = cv2.imdecode(
            np.frombuffer(base64.b64decode(encoded), dtype=np.uint8),
            cv2.IMREAD_GRAYSCALE,
        )
        if image is None:
            raise RuntimeError("Could not decode the camera frame")
        image = cv2.resize(image, (320, 240))
        if self.detector is None:
            self.detector = cv2.CascadeClassifier(
                cv2.data.haarcascades + "haarcascade_frontalface_default.xml"
            )
            if self.detector.empty():
                raise RuntimeError("OpenCV face detector is unavailable")
        faces = len(self.detector.detectMultiScale(
            image, scaleFactor=1.15, minNeighbors=5, minSize=(32, 32)
        ))
        small = cv2.resize(image, (80, 60))
        brightness = round(float(small.mean()) * 100 / 255)
        motion = 0
        if self.previous_gray is not None:
            motion = round(float((cv2.absdiff(small, self.previous_gray) > 25).mean()) * 100)
        self.previous_gray = small
        self.observation = (faces, brightness, motion)

    def close(self):
        process = getattr(self, "process", None)
        if process is not None and process.poll() is None:
            try:
                process.stdin.write("USER|-|-|-|" + "exit".encode("utf-8").hex() + "\n")
                process.stdin.flush()
                process.wait(timeout=3)
            except Exception:
                process.terminate()


HTML = r"""
<section id="fibu-browser" style="font:16px system-ui;max-width:760px;padding:20px;border:1px solid #66552e;border-radius:16px;background:#090b10;color:#f4f1e9">
  <h2 style="margin-top:0;color:#e7bd65">FibU · Owner companion</h2>
  <p id="fibu-status">Connecting to the Kaggle notebook kernel…</p>
  <div style="display:flex;gap:8px;flex-wrap:wrap">
    <button id="fibu-mic">Start voice conversation</button>
    <button id="fibu-camera">Start camera</button>
    <button id="fibu-stopcam" disabled>Stop camera</button>
  </div>
  <video id="fibu-preview" autoplay muted playsinline style="display:none;width:min(100%,420px);margin-top:14px;border-radius:12px"></video>
  <div id="fibu-log" aria-live="polite" style="min-height:120px;margin-top:16px;white-space:pre-wrap"></div>
</section>
"""

JS = r"""
(() => {
  const root = document.getElementById("fibu-browser");
  if (!root) return;
  const status = root.querySelector("#fibu-status");
  const log = root.querySelector("#fibu-log");
  const mic = root.querySelector("#fibu-mic");
  const camera = root.querySelector("#fibu-camera");
  const stopcam = root.querySelector("#fibu-stopcam");
  const video = root.querySelector("#fibu-preview");
  const Speech = window.SpeechRecognition || window.webkitSpeechRecognition;
  if (!window.Jupyter || !Jupyter.notebook || !Jupyter.notebook.kernel) {
    status.textContent = "This Kaggle notebook does not expose its Jupyter kernel to this output. Try the browser companion in a trusted notebook cell.";
    return;
  }
  const comm = Jupyter.notebook.kernel.comm_manager.new_comm("fibu_owner_companion");
  let recognizer = null, listening = false, busy = false, speaking = false, stream = null, activity = Date.now(), frameTimer = null;
  function say(text) {
    if (!text) return;
    log.textContent += (log.textContent ? "\n" : "") + "FibU: " + text;
    log.scrollTop = log.scrollHeight;
    if ("speechSynthesis" in window) {
      speaking = true;
      const utterance = new SpeechSynthesisUtterance(text);
      utterance.onend = () => {
        speaking = false;
        if (listening && !busy && recognizer) { try { recognizer.start(); } catch (_) {} }
      };
      speechSynthesis.cancel();
      speechSynthesis.speak(utterance);
    }
  }
  comm.on_msg(message => {
    const d = message.content.data || {};
    if (d.type === "ready") { status.textContent = d.text; return; }
    if (d.type === "reply") { busy = false; say(d.text); activity = Date.now(); if (d.stop) setTimeout(stopListening, 3000); else if (!speaking && listening && recognizer) { try { recognizer.start(); } catch (_) {} } return; }
    if (d.type === "idle") { busy = false; if (d.text) say(d.text); activity = Date.now(); if (!speaking && listening && recognizer) { try { recognizer.start(); } catch (_) {} } return; }
    if (d.type === "camera_error" || d.type === "error") status.textContent = d.text;
  });
  function sendText(text) {
    log.textContent += (log.textContent ? "\n" : "") + "You: " + text;
    activity = Date.now();
    busy = true;
    comm.send({type:"text", text});
    if (/^camera off[.! ]*$/i.test(text)) stopCamera();
  }
  function startListening() {
    if (!Speech) { status.textContent = "This browser has no Web Speech recognition. Use the text prompt below."; return; }
    recognizer = new Speech();
    recognizer.lang = "en-US";
    recognizer.continuous = false;
    recognizer.interimResults = false;
    recognizer.onresult = event => { if (recognizer) recognizer.stop(); sendText(event.results[0][0].transcript); };
    recognizer.onerror = event => { if (event.error !== "no-speech") status.textContent = "Speech recognition: " + event.error; };
    recognizer.onend = () => { if (listening && !busy && !speaking) setTimeout(() => { if (recognizer && listening && !busy && !speaking) { try { recognizer.start(); } catch (_) {} } }, 250); };
    busy = false; listening = true; mic.textContent = "Stop voice conversation";
    try { recognizer.start(); status.textContent = "Listening in your browser. Say “stop listening” to end."; }
    catch (error) { listening = false; status.textContent = error.message; }
  }
  function stopListening() {
    listening = false; mic.textContent = "Start voice conversation";
    if (recognizer) { recognizer.stop(); recognizer = null; }
    if ("speechSynthesis" in window) speechSynthesis.cancel();
  }
  mic.addEventListener("click", () => listening ? stopListening() : startListening());
  function stopCamera() {
    if (frameTimer) clearInterval(frameTimer);
    frameTimer = null;
    if (stream) stream.getTracks().forEach(track => track.stop());
    stream = null; video.srcObject = null; video.style.display = "none";
    stopcam.disabled = true; camera.disabled = false;
    comm.send({type:"camera_off"});
    status.textContent = "Camera off.";
  }
  camera.addEventListener("click", async () => {
    try {
      stream = await navigator.mediaDevices.getUserMedia({video:true, audio:false});
      video.srcObject = stream; video.style.display = "block";
      await video.play();
      camera.disabled = true; stopcam.disabled = false;
      const canvas = document.createElement("canvas");
      canvas.width = 320; canvas.height = 240;
      const context = canvas.getContext("2d");
      frameTimer = setInterval(() => {
        if (!stream || video.readyState < 2) return;
        context.drawImage(video, 0, 0, 320, 240);
        comm.send({type:"frame", image:canvas.toDataURL("image/jpeg", .45)});
      }, 1200);
      status.textContent = "Camera on. Small frames are sent to the Kaggle kernel for local face, brightness and motion detection.";
    } catch (error) { status.textContent = "Camera unavailable: " + error.message; }
  });
  stopcam.addEventListener("click", stopCamera);
  const box = document.createElement("div");
  box.style.cssText = "display:flex;gap:8px;margin-top:12px";
  const input = document.createElement("input");
  input.placeholder = "Or type a message…";
  input.style.cssText = "flex:1;padding:10px;border-radius:8px";
  const send = document.createElement("button");
  send.textContent = "Send";
  send.onclick = () => { if (input.value.trim()) sendText(input.value.trim()); input.value = ""; };
  input.onkeydown = event => { if (event.key === "Enter") send.click(); };
  box.append(input, send); root.append(box);
  setInterval(() => {
    if (listening && !busy && !speaking && Date.now() - activity > 45000) { busy = true; comm.send({type:"tick"}); activity = Date.now(); }
  }, 5000);
  window.addEventListener("beforeunload", () => { stopListening(); stopCamera(); });
})();
"""


def display_companion():
    from IPython.display import HTML as DisplayHTML, Javascript, display

    display(DisplayHTML(HTML))
    display(Javascript(JS))
