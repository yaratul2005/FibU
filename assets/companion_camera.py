"""Local camera observations for FibU. Frames remain in memory."""
import sys
import threading
import time


def reply(message):
    print(message, flush=True)


def fail(message):
    reply("ERR|" + str(message).encode("utf-8").hex())


def main():
    import cv2

    stopped = threading.Event()

    def parent_lifetime():
        sys.stdin.buffer.read()
        stopped.set()

    threading.Thread(target=parent_lifetime, daemon=True).start()
    index = int(sys.argv[1])
    camera = cv2.VideoCapture(index, cv2.CAP_DSHOW) if sys.platform == "win32" else cv2.VideoCapture(index)
    if not camera.isOpened():
        camera.release()
        raise RuntimeError("Cannot open camera index " + str(index))
    try:
        detector = cv2.CascadeClassifier(cv2.data.haarcascades + "haarcascade_frontalface_default.xml")
        if detector.empty():
            raise RuntimeError("OpenCV face detector is unavailable")
        previous = None
        reply("READY")
        while not stopped.is_set():
            ok, frame = camera.read()
            if not ok:
                raise RuntimeError("Camera frame capture failed")
            frame = cv2.resize(frame, (320, 240))
            gray = cv2.cvtColor(frame, cv2.COLOR_BGR2GRAY)
            faces = detector.detectMultiScale(gray, scaleFactor=1.15, minNeighbors=5, minSize=(32, 32))
            small = cv2.resize(gray, (80, 60))
            brightness = round(float(small.mean()) * 100 / 255)
            motion = 0
            if previous is not None:
                difference = cv2.absdiff(small, previous)
                motion = round(float((difference > 25).mean()) * 100)
            previous = small
            reply(f"OBS|{len(faces)}|{brightness}|{motion}")
            stopped.wait(0.8)
    finally:
        camera.release()


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        fail(error)
