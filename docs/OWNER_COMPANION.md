# Owner Companion

The companion is a turn-taking conversation mode. It uses Windows Desktop Speech for recognition and spoken replies, with an optional local OpenCV camera observer. It can answer topic questions from the local data cloud or, when enabled, Wikipedia summaries. No language model is required.

## Kaggle browser companion

Open the [Kaggle companion notebook](../notebooks/FibU_Owner_Companion_Kaggle.ipynb) in an interactive Kaggle session, enable notebook internet, and run its cells. The notebook builds FibU in the Kaggle session and links the browser controls to FibU through a Jupyter kernel communication channel. You need a browser with Web Speech recognition and synthesis. Speech recognition support varies by browser.

Click **Start voice conversation** to enable browser recognition. Click **Start camera** to give the browser permission and send reduced-size JPEG frames to Kaggle for OpenCV face count, brightness and motion checks. The camera stops when you click **Stop camera** or say **Camera off**. Frames are handled in memory in the Kaggle session and are not saved. Browser speech services may process audio outside the notebook. The text box works when browser speech or media permissions are unavailable.

Saved owner details live in fibu-owner.txt under /kaggle/working/FibU and share FibU's existing owner-memory behavior. Kaggle session storage is temporary. Save the file or notebook output if you want to preserve those details beyond the session. Wikipedia receives topic search terms when the notebook enables internet lookup.

## Start on Windows

Install Rust 1.89 or newer and build from the repository root.

```powershell
cargo build --release
.\target\release\fibu.exe companion devices
.\target\release\fibu.exe companion start --language en-US --internet
```

Choose an installed recognizer from the devices output. Windows must have a compatible Desktop Speech recognizer, a default microphone and speakers, and permission for desktop apps to use the microphone. The command listens in short turns and speaks its replies through the default output device. Say **stop listening** or press Ctrl+C to end the session.

For camera observations, install Python 3 and OpenCV, then start with a camera index.

```powershell
python -m pip install opencv-python
.\target\release\fibu.exe companion start --language en-US --internet --camera 0
```

Use `--python "C:\\path\\to\\python.exe"` if OpenCV is installed in a different Python environment. Try another camera index if index 0 is unavailable. The camera detects faces, brightness and motion locally. It cannot identify you or understand objects and emotions. You establish your name yourself.

## Conversation

Try these phrases.

- **My name is Alex** saves the name you give.
- **Remember that I like astronomy** saves a detail explicitly.
- **What do you know about me?** reads saved details.
- **Tell me about quantum physics** requests a topic summary.
- **Tell me more** reads the next sentence when available.
- **What do you see?** reports the latest camera observations.
- **Camera off** stops the camera. **Camera on** restarts it if a camera was configured.
- **Forget everything about me**, then **confirm forget**, clears saved owner details.
- **Stop listening** ends the session.

After a period of silence, voice mode can offer a topic from its rotating list. Set `--idle-seconds 60` to adjust the interval. Listening happens in turns, so recognition and speech do not overlap. English commands are currently supported even if another recognition culture is selected.

## Data and network

`--internet` enables Wikipedia API searches. Topic search terms are sent to Wikipedia, and the console displays a source revision link. The runtime needs `curl` on PATH. If a lookup fails, FibU tries its local data cloud. Without `--internet`, topic lookups stay local. Avoid putting private information in search questions.

Audio and camera frames are processed locally by the adapters and are not saved by FibU. Explicitly saved owner details live in `fibu-owner.txt` in the working directory. The file uses hexadecimal encoding and is readable, not encrypted. Set `FIBU_OWNER` to choose another path. Stop the session before clearing details from another terminal with `fibu companion owner forget`. Use `fibu companion owner list` to inspect them.

## Text fallback

```powershell
.\target\release\fibu.exe companion chat --internet
```

Text mode works without Windows Speech. The camera is optional and requires Python and OpenCV here too. Replies use simple dialogue rules and excerpts from sources. The companion does not generate open-ended conversation or verify every claim in a source.
