import { streamStart, streamStop } from '../ipc/stream';

function waitForIceGathering(pc: RTCPeerConnection, timeoutMs = 400): Promise<void> {
  if (pc.iceGatheringState === 'complete') {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      pc.removeEventListener('icegatheringstatechange', onStateChange);
      clearTimeout(timer);
      resolve();
    };
    const onStateChange = () => {
      if (pc.iceGatheringState === 'complete') {
        finish();
      }
    };
    const timer = setTimeout(finish, timeoutMs);
    pc.addEventListener('icegatheringstatechange', onStateChange);
  });
}

interface SharedPeerEntry {
  pc: RTCPeerConnection;
  stream: MediaStream | null;
  consumers: Set<HTMLVideoElement>;
  closed: boolean;
  teardownScheduled: boolean;
}

const activePeers = new Map<string, SharedPeerEntry>();
const cameraOpQueue = new Map<string, Promise<void>>();

function enqueueCameraOp(cameraId: string, op: () => Promise<void>): Promise<void> {
  const prev = cameraOpQueue.get(cameraId) ?? Promise.resolve();
  const next = prev.catch(() => {}).then(op);
  cameraOpQueue.set(cameraId, next);
  return next;
}

function attachStream(videoEl: HTMLVideoElement, stream: MediaStream) {
  if (videoEl.srcObject !== stream) {
    videoEl.srcObject = stream;
    void videoEl.play().catch(() => {});
  }
}

function closePeerEntry(cameraId: string, entry: SharedPeerEntry) {
  if (entry.closed) return;
  entry.closed = true;
  entry.pc.ontrack = null;
  entry.pc.close();
  if (activePeers.get(cameraId) === entry) {
    activePeers.delete(cameraId);
  }
  void enqueueCameraOp(cameraId, () => streamStop(cameraId).catch(() => {}));
}

async function connectSharedPeer(
  cameraId: string,
  entry: SharedPeerEntry,
  profileToken: string | null,
  onError: (err: unknown) => void
) {
  try {
    const sharedStream = new MediaStream();
    entry.stream = sharedStream;

    entry.pc.ontrack = (ev) => {
      if (entry.closed) return;
      for (const existing of sharedStream.getTracks()) {
        if (existing.kind === ev.track.kind) {
          sharedStream.removeTrack(existing);
        }
      }
      sharedStream.addTrack(ev.track);
      for (const el of entry.consumers) {
        attachStream(el, sharedStream);
      }
    };

    entry.pc.addTransceiver('video', { direction: 'recvonly' });
    entry.pc.addTransceiver('audio', { direction: 'recvonly' });

    const offer = await entry.pc.createOffer();
    if (entry.closed) return;

    await entry.pc.setLocalDescription(offer);
    await waitForIceGathering(entry.pc, 400);
    if (entry.closed) return;

    const localSdp = entry.pc.localDescription?.sdp ?? offer.sdp;
    if (!localSdp) {
      throw new Error('Failed to generate WebRTC SDP offer');
    }

    await enqueueCameraOp(cameraId, async () => {
      if (entry.closed) return;
      const answer = await streamStart(cameraId, profileToken, localSdp);
      if (entry.closed) {
        await streamStop(cameraId).catch(() => {});
        return;
      }
      await entry.pc.setRemoteDescription({
        type: 'answer',
        sdp: answer.sdpAnswer
      });
    });
  } catch (err) {
    if (!entry.closed) {
      onError(err);
      closePeerEntry(cameraId, entry);
    }
  }
}

export function acquireWebRtcStream(
  cameraId: string,
  profileToken: string | null,
  videoEl: HTMLVideoElement,
  onError: (err: unknown) => void,
  forceRestart = false
): () => void {
  if (forceRestart) {
    const prev = activePeers.get(cameraId);
    if (prev) {
      closePeerEntry(cameraId, prev);
    }
  }

  let entry = activePeers.get(cameraId);
  if (!entry || entry.closed) {
    entry = {
      pc: new RTCPeerConnection({ iceServers: [] }),
      stream: null,
      consumers: new Set([videoEl]),
      closed: false,
      teardownScheduled: false
    };
    activePeers.set(cameraId, entry);
    void connectSharedPeer(cameraId, entry, profileToken, onError);
  } else {
    entry.teardownScheduled = false;
    entry.consumers.add(videoEl);
    if (entry.stream) {
      attachStream(videoEl, entry.stream);
    }
  }

  let released = false;
  return () => {
    if (released) return;
    released = true;
    videoEl.srcObject = null;

    const current = activePeers.get(cameraId);
    if (!current || current !== entry || current.closed) return;

    current.consumers.delete(videoEl);
    if (current.consumers.size === 0 && !current.teardownScheduled) {
      current.teardownScheduled = true;
      queueMicrotask(() => {
        if (!current.closed && current.consumers.size === 0 && activePeers.get(cameraId) === current) {
          closePeerEntry(cameraId, current);
        } else {
          current.teardownScheduled = false;
        }
      });
    }
  };
}
